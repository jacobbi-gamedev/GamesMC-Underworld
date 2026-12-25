import json
import os
import subprocess
import unittest
from unittest.mock import patch

from scripts import report_fit


def issue(number, **fields):
    return {
        "user": {"login": "github-actions[bot]", "type": "Bot"},
        "number": number,
        "title": report_fit.TITLE,
        "body": report_fit.MARKER + "\nold body @someone",
        "state": "open",
        **fields,
    }


@patch.dict(os.environ, {
    "GITHUB_REPOSITORY": "example/project",
    "GITHUB_RUN_ID": "321",
    "GH_TOKEN": "mock-only",
    "FITS_LOG": "@someone",
}, clear=True)
@patch("scripts.report_fit.subprocess.run")
class ReportTests(unittest.TestCase):
    def check_write(self, run, pages, method, suffix):
        run.return_value.stdout = json.dumps(pages)
        report_fit.report()
        self.assertEqual(run.call_count, 2)
        read, write = run.call_args_list
        self.assertIn("--paginate", read.args[0])
        self.assertIn("--slurp", read.args[0])
        self.assertIn("state=all", " ".join(read.args[0]))
        self.assertTrue(read.kwargs["check"])
        self.assertTrue(write.kwargs["check"])
        self.assertIn(method, write.args[0])
        self.assertIn("repos/example/project/issues" + suffix, write.args[0])
        self.assertNotIn("mock-only", str(write))
        self.assertNotIn("@someone", str(write))
        data = json.loads(write.kwargs["input"])
        self.assertTrue(data["body"].startswith(report_fit.MARKER + "\n"))
        self.assertIn("https://github.com/example/project/actions/runs/321", data["body"])
        return data

    def test_create_ignores_lookalikes(self, run):
        pages = [[
            issue(1, user={"login": "other", "type": "Bot"}),
            issue(2, user={"login": report_fit.BOT, "type": "User"}),
            issue(3, pull_request={}),
            issue(4, body=None),
            issue(5, title="unrelated"),
            issue(6, body="copied " + report_fit.MARKER),
        ]]
        data = self.check_write(run, pages, "POST", "")
        self.assertEqual(data["title"], report_fit.TITLE)

    def test_update_one_open_issue_across_pages(self, run):
        pages = [[issue(1, state="closed")], [issue(7), issue(4)]]
        self.check_write(run, pages, "PATCH", "/4")

    def test_reopen_closed_issue(self, run):
        data = self.check_write(run, [[issue(2, state="closed")]], "PATCH", "/2")
        self.assertEqual(data["state"], "open")

    def test_bad_context_rejected_before_lookup(self, run):
        for key, value in [
            ("GITHUB_RUN_ID", "0"),
            ("GITHUB_RUN_ID", "1\n"),
            ("GITHUB_RUN_ID", "1) @someone"),
            ("GITHUB_REPOSITORY", "a/.."),
            ("GITHUB_REPOSITORY", "a/b/c"),
            ("GITHUB_REPOSITORY", "a/b?"),
            ("GH_TOKEN", ""),
        ]:
            with self.subTest(value=value), patch.dict(os.environ, {key: value}):
                with self.assertRaises(ValueError):
                    report_fit.report()
        run.assert_not_called()

    def test_failed_lookup_never_creates(self, run):
        run.side_effect = subprocess.CalledProcessError(1, "gh")
        with self.assertRaises(subprocess.CalledProcessError):
            report_fit.report()
        run.assert_called_once()

    def test_invalid_response_never_writes(self, run):
        for pages in [[], [{}], [[issue("../other")]], [[issue(True)]]]:
            run.reset_mock()
            run.return_value.stdout = json.dumps(pages)
            with self.assertRaises(ValueError):
                report_fit.report()
            run.assert_called_once()
