"""Real git against a bare repository; only the GitHub HTTP API is replaced."""
import copy
import datetime as dt
import json
import os
import shutil
import subprocess
import sys
import tempfile
import threading
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "scripts"))
import art_samples  # noqa: E402
import uf  # noqa: E402

OWNER = {"author_association": "OWNER", "user": {"login": "owner", "type": "User"}}


def git(cwd, *args):
    return subprocess.run(["git", *args], cwd=cwd, check=True, capture_output=True, text=True).stdout.strip()


class FakeGitHub:
    can_write = True
    write_pause = 0

    def __init__(self):
        self.items, self.pulls, self.notes, self.label_list, self.stones = {}, [], {}, [], []

    def issues(self):
        return copy.deepcopy(list(self.items.values()))

    def issue(self, n):
        return copy.deepcopy(self.items[n])

    def create_issue(self, title, body, label_list, milestone=None):
        n = len(self.items) + 1
        self.items[n] = {"number": n, "title": title, "body": body, "labels": list(label_list), "state": "open",
                         "html_url": f"https://example.test/{n}", "milestone": milestone, **OWNER}
        return self.issue(n)

    def edit_issue(self, n, **fields):
        self.items[n].update(fields)

    def set_labels(self, n, names):
        self.items[n]["labels"] = sorted(names)

    def comment(self, n, body, **who):
        self.notes.setdefault(n, []).append({"body": body, **OWNER, **who})

    def comments(self, n):
        return self.notes.get(n, [])

    def pull_for(self, branch):
        return next((p for p in self.pulls if p["head"]["ref"] == branch), None)

    def pages(self, path):
        if path.startswith("/pulls"):
            return [p for p in self.pulls if p["state"] == "open"]
        return self.label_list if path == "/labels" else self.stones

    def call(self, method, path, data=None):
        target = self.label_list if path == "/labels" else self.stones
        target.append({**data, "number": len(target) + 1})
        return target[-1]


class Base(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory(ignore_cleanup_errors=True)
        self.addCleanup(tmp.cleanup)
        self.tmp = Path(tmp.name).resolve()
        git(self.tmp, "init", "-q", "--bare", "-b", "main", "origin.git")
        self.clock = dt.datetime.now(dt.timezone.utc)
        self.gh = FakeGitHub()
        self.claude, self.astra = self.clone("claude"), self.clone("astra")

    def clone(self, agent, name=None):
        path = self.tmp / (name or agent) / "repo"
        path.parent.mkdir()
        git(self.tmp, "clone", "-q", "origin.git", str(path))
        git(path, "config", "user.name", "t")
        git(path, "config", "user.email", "t@example.test")
        if not git(path, "ls-remote", "origin", "refs/heads/main"):
            git(path, "checkout", "-q", "-B", "main")
            git(path, "commit", "-q", "--allow-empty", "-m", "init")
            git(path, "push", "-q", "origin", "main")
        return uf.App(path, agent, self.gh, now=lambda: self.clock)

    def task(self, title="Task", prio="P2", deps=(), status="ready"):
        return self.gh.create_issue(title, uf.issue_body("g", ["works"], list(deps)), [status, f"priority:{prio}"])

    def later(self, minutes):
        self.clock += dt.timedelta(minutes=minutes)


class Claims(Base):
    def test_simultaneous_claims_have_one_winner(self):
        """Racers have all seen 'no claim' before any of them pushes."""
        for round_ in range(3):
            issue = self.task(f"Race {round_}")
            racers = [self.claude, self.astra] * 4
            barrier, wins, losses, errors = threading.Barrier(len(racers)), [], [], []

            def race(app):
                try:
                    old, prev = app.store.read(app.ref(issue["number"]))
                    rec = {"state": "active", "agent": app.agent, "issue": issue["number"]}
                    barrier.wait()
                    app.store.swap(app.ref(issue["number"]), old, rec, "race")
                    wins.append(app.agent)
                except uf.LostRace:
                    losses.append(app.agent)
                except Exception as e:  # reported below
                    errors.append(e)

            threads = [threading.Thread(target=race, args=(app,)) for app in racers]
            [t.start() for t in threads]
            [t.join() for t in threads]
            self.assertEqual(errors, [])
            self.assertEqual((len(wins), len(losses)), (1, 7))
            self.assertEqual(self.claude.store.read(self.claude.ref(issue["number"]))[1]["agent"], wins[0])

    def test_a_stale_view_can_never_overwrite_a_claim(self):
        """Deterministic form of the race: the second writer acts on what it read earlier."""
        ref = self.claude.ref(7)
        first = self.claude.store.swap(ref, None, {"agent": "claude"}, "create")
        with self.assertRaises(uf.LostRace):
            self.astra.store.swap(ref, None, {"agent": "astra"}, "create")
        second = self.claude.store.swap(ref, first, {"agent": "claude"}, "update")
        self.astra.store.read(ref)
        with self.assertRaises(uf.LostRace):
            self.astra.store.swap(ref, first, {"agent": "astra"}, "update")
        self.assertEqual(self.astra.store.read(ref)[0], second)

    def test_loser_of_a_race_moves_to_the_next_task(self):
        self.task("One", "P0")
        self.task("Two", "P1")
        stale_view = self.astra.available()
        self.claude.claim()
        self.astra.available = lambda: stale_view
        self.assertEqual(self.astra.claim()[0]["number"], 2)

    def test_a_claimed_task_cannot_be_claimed_or_changed_by_the_other_agent(self):
        self.task()
        self.claude.claim(1)
        with self.assertRaises(uf.UfError):
            self.astra.claim(1)
        for action in (lambda: self.astra.renew(1), lambda: self.astra.release(1, "x", []),
                       lambda: self.astra.recover(1), lambda: self.astra.adopt(1),
                       lambda: self.astra.update_task(1, prio="P0")):
            with self.assertRaises(uf.UfError):
                action()
        self.claude.owned(1)

    def test_new_issue_missing_from_the_first_listing_can_be_claimed(self):
        self.task()
        real, calls = self.gh.issues, []
        self.gh.issues = lambda: calls.append(1) or ([] if len(calls) == 1 else real())
        self.assertEqual(self.claude.claim(1)[0]["number"], 1)

    def test_one_task_per_agent_by_default(self):
        self.task("One")
        self.task("Two")
        self.claude.claim()
        with self.assertRaisesRegex(uf.UfError, "already holds"):
            self.claude.claim()
        self.claude.claim(2, allow_multiple=True)
        self.task("Three")
        self.claude.renew(1, pr=50)
        self.claude.renew(2, pr=51)
        self.claude.claim(3)

    def test_labels_do_not_decide_ownership(self):
        self.task()
        self.claude.claim(1)
        self.gh.set_labels(1, {"ready"})
        self.assertEqual(self.astra.available(), [])

    def test_release_keeps_history_and_allows_a_new_claim(self):
        self.task()
        self.claude.claim(1)
        self.claude.renew(1, progress="half", next_action="finish")
        self.claude.release(1, "handing over", [])
        rec = self.astra.claim(1)[1]
        self.assertEqual((rec["generation"], rec["progress"], rec["next_action"]), (2, "half", "finish"))
        ref = self.astra.ref(1)
        oid = self.astra.store.read(ref)[0]
        self.assertEqual(self.astra.git.out("rev-list", "--count", oid), "4")


class Leases(Base):
    def setUp(self):
        super().setUp()
        self.task("Some long Task: name!")
        self.claude.claim(1)

    def test_recovery_needs_expiry_and_grace(self):
        self.later(241)
        with self.assertRaisesRegex(uf.UfError, "grace"):
            self.astra.recover(1)
        self.later(60)
        self.assertEqual(self.astra.recover(1)["previous_agent"], "claude")
        with self.assertRaisesRegex(uf.UfError, "owned by astra"):
            self.claude.renew(1)

    def test_renewal_prevents_recovery(self):
        self.later(239)
        self.claude.renew(1)
        self.later(239)
        with self.assertRaises(uf.UfError):
            self.astra.recover(1)

    def test_recent_commits_prevent_recovery_and_old_work_is_kept(self):
        path = self.claude.worktree(self.claude.owned(1)[1])
        (path / "work.txt").write_text("x")
        git(path, "add", ".")
        self.later(280)
        stamp = uf.iso(self.clock)
        subprocess.run(["git", "commit", "-qm", "wip"], cwd=path, check=True,
                       env={**self.claude.git.env, "GIT_COMMITTER_DATE": stamp})
        git(path, "push", "-q", "origin", "HEAD")
        self.later(30)
        with self.assertRaisesRegex(uf.UfError, "recent commits"):
            self.astra.recover(1)
        self.later(240)
        rec = self.astra.recover(1)
        self.assertEqual(rec["branch"], "agent/astra/issue-1-some-long-task-name")
        self.assertTrue((self.astra.worktree(rec) / "work.txt").exists())

    def test_new_session_must_adopt_and_fences_off_the_old_one(self):
        fresh = self.clone("claude", "claude-new-machine")
        with self.assertRaisesRegex(uf.UfError, "adopt"):
            fresh.renew(1)
        fresh.adopt(1)
        fresh.renew(1)
        with self.assertRaises(uf.UfError):
            self.claude.renew(1)

    def test_deleted_worktree_folder_is_recreated(self):
        path = self.claude.worktree(self.claude.owned(1)[1])
        shutil.rmtree(path, onerror=lambda f, p, e: (os.chmod(p, 0o700), f(p)))
        self.assertTrue(self.claude.worktree(self.claude.owned(1)[1]).exists())

    def test_worktree_is_found_again_with_uncommitted_work(self):
        path = self.claude.worktree(self.claude.owned(1)[1])
        (path / "draft.txt").write_text("unsaved")
        again = uf.App(self.claude.git.cwd, "claude", self.gh).worktree(self.claude.owned(1)[1])
        self.assertEqual(again.resolve(), path.resolve())
        self.assertTrue((again / "draft.txt").exists())


class Backlog(Base):
    def test_order_and_dependencies(self):
        self.task("Low", "P3")
        self.task("High", "P0", deps=[1])
        self.task("Mid", "P1")
        self.task("Untriaged", "P0", status="backlog")
        self.assertEqual([i["number"] for i in self.claude.available()], [3, 1])
        self.gh.edit_issue(1, state="closed", state_reason="not_planned")
        self.assertEqual([i["number"] for i in self.claude.available()], [3])
        self.gh.edit_issue(1, state_reason="completed")
        self.assertEqual([i["number"] for i in self.claude.available()], [2, 3])

    def test_create_refuses_duplicates_and_unknown_dependencies(self):
        make = lambda title, deps=(): self.claude.create_task(title, "g", ["a"], list(deps), "feature", "P2", "qa")
        make("Add copper ore")
        with self.assertRaisesRegex(uf.UfError, "duplicate"):
            make("add  Copper ore!")
        with self.assertRaisesRegex(uf.UfError, "not an issue"):
            make("Something else entirely", [99])

    def test_two_agents_filing_the_same_task_create_one_issue(self):
        results = []

        def file(app):
            try:
                app.create_task("Same gap", "g", ["a"], [], "bug", "P1", "qa")
                results.append("ok")
            except uf.UfError:
                results.append("refused")
        threads = [threading.Thread(target=file, args=(a,)) for a in (self.claude, self.astra)]
        [t.start() for t in threads]
        [t.join() for t in threads]
        self.assertEqual(sorted(results), ["ok", "refused"])
        self.assertEqual(len(self.gh.items), 1)

    def test_cycles_are_refused(self):
        self.task("A")
        self.task("B", deps=[1])
        with self.assertRaisesRegex(uf.UfError, "circular"):
            self.claude.update_task(1, deps=[2])
        self.assertEqual(uf.dependencies(self.gh.issue(1)), [])
        self.task("C")
        self.claude.update_task(3, deps=[1, 2])
        self.assertEqual(uf.dependencies(self.gh.issue(3)), [1, 2])

    def test_seed_is_idempotent(self):
        created = self.claude.seed()
        self.assertEqual(len(created), len(uf.load_backlog()["tasks"]))
        self.assertEqual(self.astra.seed(), [])

    def test_reconcile_follows_claims_and_dependencies(self):
        self.task("A")
        self.task("B", deps=[1])
        self.claude.claim(1)
        self.claude.reconcile()
        status = lambda n: uf.labels(self.gh.issue(n)) & set(uf.STATUSES)
        self.assertEqual((status(1), status(2)), ({"claimed"}, {"blocked"}))
        self.claude.release(1, "stuck", ["needs upstream fix"])
        self.claude.reconcile()
        self.assertEqual(status(1), {"blocked"})
        self.gh.edit_issue(1, state="closed", state_reason="completed")
        self.claude.reconcile()
        self.assertEqual((status(1), status(2)), ({"completed"}, {"ready"}))

    def test_outsider_cannot_triage_by_closing_and_reopening(self):
        self.gh.items[1] = {**self.task(status="backlog"), "author_association": "NONE"}
        self.gh.edit_issue(1, state="closed", state_reason="completed")
        self.claude.reconcile()
        self.gh.edit_issue(1, state="open")
        self.claude.reconcile()
        self.assertEqual(self.claude.available(), [])

    def test_outsider_cycle_does_not_stop_task_creation(self):
        self.gh.items[1] = {**self.task(deps=[1], status="backlog"), "author_association": "NONE"}
        self.claude.create_task("Real work", "g", ["a"], [], "bug", "P1", "qa")

    def test_seed_survives_a_dependency_edit(self):
        self.claude.seed()
        self.claude.update_task(2, deps=[])
        self.assertEqual(self.claude.seed(), [])

    def test_outsider_issue_is_ignored_until_triaged(self):
        self.gh.items[1] = {**self.task(status="backlog"), "author_association": "NONE"}
        self.assertEqual(self.claude.available(), [])
        self.claude.reconcile()
        self.assertEqual(self.claude.available(), [])


class Reviews(Base):
    def pull(self, sha="abc"):
        rec = self.claude.claim(self.task()["number"])[1]
        body = "\n".join(f"## {s}\n\nCloses #1 claude\n" for s in uf.PR_SECTIONS)
        return {"number": 50, "state": "open", "body": body, "base": {"repo": {"full_name": "o/r"}},
                "head": {"ref": rec["branch"], "sha": sha, "repo": {"full_name": "o/r"}}}

    def verdict(self, agent, verdict, head="abc", **who):
        self.gh.comment(50, f'<!-- underforge-review: {{"agent": "{agent}", "head": "{head}", '
                            f'"verdict": "{verdict}"}} -->', **who)

    def test_gate(self):
        pull = self.pull()
        state = lambda: self.claude.review_state(pull)[0]
        self.verdict("claude", "approve")
        self.verdict("astra", "approve", head="older")
        self.verdict("astra", "approve", author_association="NONE")
        self.assertEqual(state(), "pending")
        self.verdict("astra", "request-changes")
        self.assertEqual(state(), "failure")
        self.verdict("astra", "approve")
        self.assertEqual(state(), "success")

    def test_fork_cannot_pass_with_a_claimed_branch_name(self):
        pull = self.pull()
        self.verdict("astra", "approve")
        for repo in ({"full_name": "outsider/r"}, None):
            fork = {**pull, "head": {**pull["head"], "repo": repo}}
            self.assertEqual(self.claude.review_state(fork)[0], "failure")
            self.assertTrue(self.claude.validate_pr(fork))

    def test_recovery_refuses_when_a_pull_request_exists(self):
        self.gh.pulls = [pull := self.pull()]
        self.later(400)
        with self.assertRaisesRegex(uf.UfError, "is open"):
            self.astra.recover(1)
        pull.update(state="closed", merged_at=uf.iso(self.clock))
        with self.assertRaisesRegex(uf.UfError, "was merged"):
            self.astra.recover(1)

    def test_release_refuses_while_a_pull_request_is_open(self):
        self.gh.pulls = [self.pull()]
        with self.assertRaisesRegex(uf.UfError, "is open"):
            self.claude.release(1, "x", [])

    def test_reopened_task_needs_a_new_pull_request(self):
        pull = self.pull()
        pull.update(state="closed", merged_at=uf.iso(self.clock))
        self.gh.pulls = [pull]
        args = uf.parser(self.claude.config).parse_args(["complete-task", "--issue", "1"])
        uf.cmd_complete(self.claude, args)
        self.gh.edit_issue(1, state="open")
        self.gh.set_labels(1, {"ready"})
        self.later(5)
        self.assertTrue(self.claude.claim(1)[1]["branch"].endswith("-r2"))
        with self.assertRaisesRegex(uf.UfError, "no merged"):
            uf.cmd_complete(self.claude, args)

    def test_pr_protocol(self):
        pull = self.pull()
        self.assertEqual(self.claude.validate_pr(pull), [])
        self.assertTrue(self.claude.validate_pr({**pull, "body": "hi"}))
        self.assertTrue(self.claude.validate_pr({**pull, "head": {**pull["head"], "ref": "feature/x"}}))
        self.claude.release(1, "x", [])
        self.assertEqual(self.claude.validate_pr(pull), ["#1 has no active claim"])

    def test_complete_requires_a_merged_pull_request(self):
        pull = self.pull()
        args = uf.parser(self.claude.config).parse_args(["complete-task", "--issue", "1"])
        self.gh.pulls = [pull]
        with self.assertRaisesRegex(uf.UfError, "merged"):
            uf.cmd_complete(self.claude, args)
        pull.update(state="closed", merged_at=uf.iso(self.clock))
        uf.cmd_complete(self.claude, args)
        self.assertEqual(self.gh.issue(1)["state"], "closed")
        self.assertEqual(self.claude.store.read(self.claude.ref(1))[1]["state"], "completed")


class Assets(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.files = ["assets/a.png", "assets/notes.txt", "make.py", uf.PROVENANCE]
        (self.root / "assets").mkdir()
        (self.root / "assets/a.png").write_bytes(b"\0\r\n")
        (self.root / "assets/notes.txt").write_bytes(b"one\ntwo\n")
        (self.root / "make.py").write_bytes(b"")
        self.entries = [{"path": p, "author": "claude", "method": "script", "source": "make.py", "licence": "pending",
                         "date": "2026-12-24", "sha256": uf.asset_hash(self.root / p)} for p in self.files[:2]]

    def problems(self, *entries):
        (self.root / uf.PROVENANCE).write_text(json.dumps({"assets": entries or self.entries}), encoding="utf-8")
        return uf.check_assets(self.root, self.files)

    def test_complete_records_pass_and_missing_extra_or_stale_ones_fail(self):
        a, notes = self.entries
        self.assertEqual(self.problems(), [])
        self.assertIn("assets/notes.txt has no entry", self.problems(a)[0])
        self.assertIn("no such asset", self.problems(a, {**notes, "path": "assets/b.png"}, notes)[0])
        self.assertIn("without duplicates", self.problems(a, a, notes)[0])
        (self.root / "assets/a.png").write_bytes(b"\0\n")
        self.assertIn("the file changed", self.problems()[0])

    def test_media_outside_the_assets_folder_needs_an_entry(self):
        (self.root / "mods").mkdir()
        (self.root / "mods/Hum.OGG").write_bytes(b"\0")
        self.files.append("mods/Hum.OGG")
        self.assertEqual(self.problems(), [f"mods/Hum.OGG has no entry in {uf.PROVENANCE}"])

    def test_wrong_fields_fail(self):
        a, notes = self.entries
        for change, message in (({"author": ""}, "fields"), ({"extra": "x"}, "fields"), ({"method": "found"}, "method"),
                                ({"source": "gone.py"}, "source"), ({"date": "yesterday"}, "date"),
                                ({"method": "third-party", "source": "https://example.test/a"}, "actual licence"),
                                ({"method": "third-party", "licence": "CC0-1.0"}, "source URL")):
            with self.subTest(change):
                found = self.problems({**a, **change}, notes)
                self.assertEqual(len(found), 1)
                self.assertIn(message, found[0])

    def test_missing_or_malformed_file_fails(self):
        self.assertIn("missing or malformed", uf.check_assets(self.root, self.files)[0])
        (self.root / uf.PROVENANCE).write_text("[]", encoding="utf-8")
        self.assertIn("missing or malformed", uf.check_assets(self.root, self.files)[0])

    def test_line_endings_do_not_change_a_text_hash(self):
        (self.root / "assets/notes.txt").write_bytes(b"one\r\ntwo\r\n")
        self.assertEqual(self.problems(), [])

    def test_check_repo_includes_the_asset_check(self):
        repo = self.root / "repo"
        shutil.copytree(uf.ROOT / "assets", repo / "assets")
        git(self.root, "init", "-q", "repo")
        self.assertFalse([p for p in uf.check_repo(repo) if "has no entry" in p])
        (repo / "assets/new.png").write_bytes(b"\0")
        self.assertIn(f"assets/new.png has no entry in {uf.PROVENANCE}", uf.check_repo(repo))

    def test_samples_come_from_their_script(self):
        for name, data in art_samples.render().items():
            self.assertEqual((uf.ROOT / "assets/samples" / name).read_bytes(), data, name)

    def test_text_colours_are_readable(self):
        def luminance(key):
            channels = [v / 255 for v in bytes.fromhex(art_samples.PALETTE[key])]
            linear = [v / 12.92 if v <= 0.04045 else ((v + 0.055) / 1.055) ** 2.4 for v in channels]
            return sum(k * v for k, v in zip((0.2126, 0.7152, 0.0722), linear))

        for text in "bt":
            for background in "kds":
                self.assertGreater((luminance(text) + 0.05) / (luminance(background) + 0.05), 4.5, text + background)


if __name__ == "__main__":
    unittest.main()
