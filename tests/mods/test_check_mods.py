"""Exercise real staging with an offline substitute for cargo-horizon-mod."""
from contextlib import redirect_stderr, redirect_stdout
from io import StringIO
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch

from scripts import check_mods


class ModChecks(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name).resolve()
        self.mods = self.root / "mods"
        self.mods.mkdir()
        self.log = StringIO()
        for redirect in (redirect_stdout, redirect_stderr):
            context = redirect(self.log)
            context.__enter__()
            self.addCleanup(context.__exit__, None, None, None)
        mock = patch("scripts.check_mods.subprocess.run")
        self.cargo = mock.start()
        self.addCleanup(mock.stop)

    def add_mod(self, name):
        folder = self.mods / name
        folder.mkdir()
        (folder / "horizon-mod.toml").write_text(f'id = "{name}"')
        return folder

    def test_real_projects_are_checked_in_clean_temporary_directories(self):
        snapshots = []

        def capture(command, cwd, **kwargs):
            self.assertEqual(command, ["cargo", "horizon-mod", "check"])
            self.assertFalse(cwd.is_relative_to(check_mods.ROOT))
            snapshots.append({
                path.relative_to(cwd).as_posix(): path.read_bytes()
                for path in cwd.rglob("*") if path.is_file()
            })
            return subprocess.CompletedProcess(command, 0, "")

        self.cargo.side_effect = capture
        self.assertEqual(check_mods.run(check_mods.ROOT, "check"), 0)
        bench = check_mods.ROOT / "mods/bench-block-entities"
        self.assertIn({
            path.relative_to(bench).as_posix(): path.read_bytes()
            for path in bench.rglob("*") if path.is_file()
        }, snapshots)
        self.assertTrue(any("src/content/mod.rs" in files for files in snapshots))
        for call in self.cargo.call_args_list:
            self.assertFalse(call.kwargs["cwd"].exists())

    def test_check_runs_all_projects_even_after_a_failure(self):
        self.add_mod("one")
        self.add_mod("two")
        self.cargo.side_effect = [
            subprocess.CompletedProcess([], 1, "invalid manifest"),
            subprocess.CompletedProcess([], 0, ""),
        ]
        self.assertEqual(check_mods.run(self.root, "check"), 1)
        self.assertEqual(self.cargo.call_count, 2)
        self.assertIn("invalid manifest", self.log.getvalue())

    def test_fits_requires_both_upstream_verdict_and_matching_exit_code(self):
        self.add_mod("sample")
        mismatch = "Sample:\nNightly  does not fit: 1 item changed\n    hook"
        for code, message, expected in [
            (0, "Nightly  fits", 0),
            (0, "Nightly  made for", 0),
            (1, mismatch, 1),
            (1, "cargo failed", 2),
            (2, mismatch, 2),
            (2, "Nightly  unknown: unavailable", 2),
            (2, "fits doesn't apply", 2),
            (101, "", 2),
        ]:
            with self.subTest(code=code, message=message):
                self.cargo.return_value = subprocess.CompletedProcess([], code, message)
                self.assertEqual(check_mods.run(self.root, "fits"), expected)
                self.assertEqual(self.cargo.call_args.args[0], ["cargo", "horizon-mod", "fits"])

    def test_known_mismatch_survives_another_mod_being_unverifiable(self):
        self.add_mod("sample")
        self.add_mod("second")
        self.cargo.side_effect = [
            subprocess.CompletedProcess([], 1, "Nightly  does not fit: 2 items changed"),
            FileNotFoundError("missing tool"),
        ]
        self.assertEqual(check_mods.run(self.root, "fits"), 1)
        self.assertIn("second: unable to verify", self.log.getvalue())

    def test_empty_tree_and_missing_manifest_cannot_pass(self):
        with self.assertRaises(ValueError):
            check_mods.run(self.root, "check")
        (self.mods / "empty").mkdir()
        self.assertEqual(check_mods.run(self.root, "fits"), 2)
        self.cargo.assert_not_called()

    def test_linked_source_and_unexpected_files_never_reach_cargo(self):
        source = self.add_mod("sample") / "src"
        source.mkdir()
        outside = self.root / "other.rs"
        outside.write_text("external")
        (source / "lib.rs").hardlink_to(outside)
        (self.add_mod("extra") / "build.rs").write_text("")
        self.assertEqual(check_mods.run(self.root, "fits"), 2)
        self.cargo.assert_not_called()

    def test_symlinked_tree_never_reaches_cargo(self):
        folder = self.add_mod("linked")
        try:
            (folder / "src").symlink_to(self.root, target_is_directory=True)
        except OSError as exc:
            self.skipTest(str(exc))
        self.assertEqual(check_mods.run(self.root, "check"), 2)
        self.cargo.assert_not_called()
