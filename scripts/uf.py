#!/usr/bin/env python3
"""Underforge task orchestration. Python 3.10+, standard library only.

The exclusive lock is a git ref, refs/underforge/claims/issue-N, that is only
ever changed by a compare-and-swap push. Labels and comments are a readable
mirror of that ref and are never consulted to decide who owns a task.
Protocol: docs/orchestration/PROTOCOL.md
"""
from __future__ import annotations

import argparse
import datetime as dt
import difflib
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
import time
import urllib.error
import urllib.parse
import urllib.request
import uuid
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
CLAIMS = "refs/underforge/claims/issue-"
BACKLOG_LOCK = "refs/underforge/locks/backlog"
STATUSES = ["backlog", "ready", "claimed", "in-progress", "blocked", "review", "testing", "completed"]
TYPES = ["bug", "feature", "infrastructure", "technical-debt"]
PRIORITIES = ["P0", "P1", "P2", "P3"]
TRUSTED = {"OWNER", "MEMBER", "COLLABORATOR"}
BRANCH_RE = re.compile(r"^agent/([a-z]+)/issue-(\d+)-([a-z0-9][a-z0-9-]*)$")
KEY_RE = re.compile(r"<!-- underforge-key: ([a-z0-9-]+) -->")
REVIEW_RE = re.compile(r"<!-- underforge-review: (\{.*?\}) -->")
PR_SECTIONS = ["Linked issue", "Agent identity", "Implementation summary", "Acceptance criteria",
               "Test results", "Compatibility considerations", "Known limitations"]

PROVENANCE = "assets/provenance.json"
ASSET_FIELDS = {"path", "author", "method", "source", "licence", "date", "sha256"}
ASSET_METHODS = ("script", "drawn", "recorded", "third-party")
ASSET_TYPES = {".png", ".jpg", ".jpeg", ".gif", ".webp", ".bmp", ".tga", ".svg", ".ico", ".psd", ".aseprite", ".ogg", ".wav",
               ".mp3", ".flac", ".mid", ".ttf", ".otf", ".woff", ".woff2", ".obj", ".gltf", ".glb", ".bbmodel"}


class UfError(Exception):
    """An expected refusal; the message says what to do."""


class LostRace(UfError):
    """Another writer changed the ref first."""


def iso(t: dt.datetime) -> str:
    return t.astimezone(dt.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


def parse_time(s: str) -> dt.datetime:
    return dt.datetime.fromisoformat(s.replace("Z", "+00:00"))


def slugify(title: str) -> str:
    return re.sub(r"[^a-z0-9]+", "-", title.lower()).strip("-")[:40].strip("-") or "task"


def section(body: str | None, name: str) -> str:
    m = re.search(rf"^#{{2,3}} {re.escape(name)}[ \t]*\r?\n(.*?)(?=^#{{2,3}} |\Z)", body or "", re.S | re.M)
    return re.sub(r"<!--.*?-->", "", m.group(1), flags=re.S).strip() if m else ""


def set_section(body: str | None, name: str, text: str) -> str:
    pat = rf"(^#{{2,3}} {re.escape(name)}[ \t]*\r?\n)(.*?)(?=^#{{2,3}} |\Z)"
    body = body or ""
    if re.search(pat, body, re.S | re.M):
        return re.sub(pat, lambda m: f"{m.group(1)}\n{text}\n\n", body, count=1, flags=re.S | re.M)
    return f"{body.rstrip()}\n\n## {name}\n\n{text}\n"


def dependencies(issue: dict) -> list[int]:
    found = re.findall(r"(?<![\w/])#(\d+)\b", section(issue.get("body"), "Dependencies"))
    return sorted({int(n) for n in found})


def labels(issue: dict) -> set[str]:
    return {x["name"] if isinstance(x, dict) else x for x in issue.get("labels", [])}


def trusted(item: dict) -> bool:
    """The repository is public: only act on content written by people who can push to it."""
    user = item.get("user") or {}
    return item.get("author_association") in TRUSTED or (
        user.get("login") == "github-actions[bot]" and user.get("type") == "Bot")


def dependency_graph(issues: list[dict]) -> dict[int, list[int]]:
    """Untriaged issues by outsiders are left out, so they cannot break anyone's graph."""
    return {i["number"]: dependencies(i) for i in issues if trusted(i) or "ready" in labels(i)}


def find_cycle(graph: dict) -> list | None:
    state: dict = {}

    def visit(node, path):
        state[node] = 1
        for nxt in graph.get(node, []):
            if state.get(nxt) == 1:
                return path[path.index(nxt):] + [nxt]
            if nxt not in state:
                hit = visit(nxt, path + [nxt])
                if hit:
                    return hit
        state[node] = 2
        return None

    for start in graph:
        if start not in state:
            hit = visit(start, [start])
            if hit:
                return hit
    return None


# --------------------------------------------------------------------- git

class Git:
    def __init__(self, cwd: Path):
        self.cwd = Path(cwd)
        self.env = dict(os.environ, GIT_TERMINAL_PROMPT="0", LC_ALL="C")
        if not self.run("config", "user.email", check=False).stdout.strip():
            for role in ("AUTHOR", "COMMITTER"):
                self.env.setdefault(f"GIT_{role}_NAME", "underforge-bot")
                self.env.setdefault(f"GIT_{role}_EMAIL", "underforge-bot@users.noreply.github.com")

    def run(self, *args: str, stdin: str | None = None, check=True, cwd=None):
        # Bytes, not text mode: on Windows text mode would turn "\n" into "\r\n" on git's stdin.
        p = subprocess.run(["git", *args], cwd=cwd or self.cwd, env=self.env, input=(stdin or "").encode(),
                           capture_output=True)
        p.stdout, p.stderr = (x.decode("utf-8", "replace").replace("\r\n", "\n") for x in (p.stdout, p.stderr))
        if check and p.returncode:
            raise UfError(f"git {args[0]} failed: {p.stderr.strip()}")
        return p

    def out(self, *args: str, **kw) -> str:
        return self.run(*args, **kw).stdout.strip()

    def common_dir(self) -> Path:
        return Path(self.out("rev-parse", "--path-format=absolute", "--git-common-dir"))

    def remote_refs(self, pattern: str) -> dict[str, str]:
        lines = self.out("ls-remote", "origin", pattern).splitlines()
        return {ref: oid for oid, ref in (line.split("\t") for line in lines)}


class RefStore:
    """JSON records in remote refs. Every write is a compare-and-swap on the server."""

    def __init__(self, git: Git):
        self.git = git

    def _load(self, ref: str, oid: str) -> dict:
        if self.git.run("cat-file", "-e", f"{oid}^{{commit}}", check=False).returncode:
            self.git.run("fetch", "--quiet", "--no-write-fetch-head", "origin", ref)
        return json.loads(self.git.out("cat-file", "blob", f"{oid}:record.json"))

    def read(self, ref: str) -> tuple[str | None, dict | None]:
        for attempt in range(5):
            oid = self.git.remote_refs(ref).get(ref)
            if not oid:
                return None, None
            try:
                return oid, self._load(ref, oid)
            except UfError as e:  # the ref moved between listing and fetching
                error = e
                time.sleep(0.2 * (attempt + 1))
        raise UfError(f"could not read {ref}: {error}")

    def read_all(self, prefix: str) -> dict[str, dict]:
        return {ref: rec for ref in self.git.remote_refs(prefix + "*")
                if (rec := self.read(ref)[1]) is not None}

    def swap(self, ref: str, old: str | None, record: dict, message: str) -> str:
        # The nonce makes every commit unique. Without it two racers could build the
        # same object, and git would report "up to date" (success) to both.
        record = dict(record, nonce=uuid.uuid4().hex)
        blob = self.git.out("hash-object", "-w", "--stdin", stdin=json.dumps(record, indent=2, sort_keys=True))
        tree = self.git.out("mktree", stdin=f"100644 blob {blob}\trecord.json\n")
        parent = ["-p", old] if old else []
        new = self.git.out("commit-tree", tree, *parent, "-m", message)
        # An empty expected value means "the ref must not exist".
        p = self.git.run("push", "--porcelain", f"--force-with-lease={ref}:{old or ''}", "origin",
                         f"{new}:{ref}", check=False)
        if p.returncode == 0:
            return new
        now = self.git.remote_refs(ref).get(ref)
        if now == new:  # the push landed but the connection dropped
            return new
        if now != old:
            raise LostRace(f"{ref} was changed by another writer")
        raise UfError(f"push to {ref} failed: {(p.stderr or p.stdout).strip()}")


# ------------------------------------------------------------------ GitHub

class GitHub:
    def __init__(self, slug: str, token: str | None = None):
        self.slug, self.token = slug, token or self._token()

    @staticmethod
    def _token() -> str | None:
        for var in ("GH_TOKEN", "GITHUB_TOKEN"):
            if os.environ.get(var):
                return os.environ[var]
        gh = shutil.which("gh") or r"C:\Program Files\GitHub CLI\gh.exe"
        if Path(gh).exists():
            p = subprocess.run([gh, "auth", "token"], text=True, capture_output=True)
            if p.returncode == 0:
                return p.stdout.strip()
        return None

    @property
    def can_write(self) -> bool:
        return bool(self.token)

    def call(self, method: str, path: str, data=None, ok_missing=False):
        if method != "GET" and not self.token:
            raise UfError("this step writes to GitHub: run 'gh auth login' (or set GH_TOKEN) first")
        url = "https://api.github.com" + (path if path.startswith("/graphql") else f"/repos/{self.slug}{path}")
        headers = {"Accept": "application/vnd.github+json", "User-Agent": "underforge-orchestration",
                   "X-GitHub-Api-Version": "2022-11-28"}
        if self.token:
            headers["Authorization"] = f"Bearer {self.token}"
        payload = json.dumps(data).encode() if data is not None else None
        for attempt in range(4):
            req = urllib.request.Request(url, payload, headers, method=method)
            try:
                with urllib.request.urlopen(req, timeout=30) as r:
                    text = r.read()
                    return json.loads(text) if text else None
            except urllib.error.HTTPError as e:
                detail = e.read().decode(errors="replace")[:400]
                if e.code == 404 and ok_missing:
                    return None
                wait = int(e.headers.get("Retry-After") or 0)
                if e.code in (403, 429) and wait and wait <= 90 and attempt < 3:
                    time.sleep(wait)
                    continue
                # Only reads are repeated after a server error: a write may have landed.
                if e.code >= 500 and method == "GET" and attempt < 3:
                    time.sleep(2 ** attempt)
                    continue
                raise UfError(f"GitHub {method} {path}: HTTP {e.code} {detail}") from None
            except urllib.error.URLError as e:
                if method == "GET" and attempt < 3:
                    time.sleep(2 ** attempt)
                    continue
                raise UfError(f"GitHub {method} {path}: {e.reason}") from None

    def pages(self, path: str) -> list:
        out, page = [], 1
        while True:
            part = self.call("GET", f"{path}{'&' if '?' in path else '?'}per_page=100&page={page}")
            out += part
            if len(part) < 100:
                return out
            page += 1

    def issues(self) -> list[dict]:
        return [i for i in self.pages("/issues?state=all") if "pull_request" not in i]

    def issue(self, n: int) -> dict:
        found = self.call("GET", f"/issues/{n}", ok_missing=True)
        if not found or "pull_request" in found:
            raise UfError(f"#{n} is not an issue")
        return found

    def create_issue(self, title, body, label_list, milestone=None) -> dict:
        data = {"title": title, "body": body, "labels": label_list}
        if milestone:
            data["milestone"] = milestone
        return self.call("POST", "/issues", data)

    def edit_issue(self, n: int, **fields) -> dict:
        return self.call("PATCH", f"/issues/{n}", fields)

    def set_labels(self, n: int, names: set[str]):
        self.call("PUT", f"/issues/{n}/labels", {"labels": sorted(names)})

    def comment(self, n: int, body: str):
        return self.call("POST", f"/issues/{n}/comments", {"body": body})

    def comments(self, n: int) -> list[dict]:
        return self.pages(f"/issues/{n}/comments")

    def pull(self, n: int) -> dict:
        return self.call("GET", f"/pulls/{n}")

    def pull_for(self, branch: str) -> dict | None:
        head = urllib.parse.quote(f"{self.slug.split('/')[0]}:{branch}")
        found = self.call("GET", f"/pulls?state=all&head={head}")
        return next((p for p in found if p["state"] == "open"), found[0] if found else None)


# --------------------------------------------------------------------- app

class App:
    def __init__(self, cwd: Path, agent: str | None = None, gh=None, now=None):
        self.git = Git(cwd)
        self.store = RefStore(self.git)
        self.config = json.loads((ROOT / "orchestration/config.json").read_text(encoding="utf-8"))
        self._agent = agent
        self._gh = gh
        self.now = now or (lambda: dt.datetime.now(dt.timezone.utc))

    @property
    def gh(self):
        if self._gh is None:
            url = self.git.out("remote", "get-url", "origin")
            m = re.search(r"github\.com[:/]([^/]+/[^/]+?)(?:\.git)?/?$", url)
            if not m:
                raise UfError("origin is not a github.com repository")
            self._gh = GitHub(m.group(1))
        return self._gh

    @property
    def agent(self) -> str:
        name = self._agent or os.environ.get("UNDERFORGE_AGENT")
        if not name:
            m = BRANCH_RE.match(self.git.out("branch", "--show-current"))
            name = m.group(1) if m else None
        if name not in self.config["agents"]:
            raise UfError(f"say who you are with --agent or UNDERFORGE_AGENT: {', '.join(self.config['agents'])}")
        return name

    # -- claims

    def ref(self, n: int) -> str:
        return f"{CLAIMS}{n}"

    def token_file(self, n: int) -> Path:
        return self.git.common_dir() / "underforge" / self.agent / f"issue-{n}.json"

    def token(self, n: int) -> dict:
        try:
            return json.loads(self.token_file(n).read_text(encoding="utf-8"))
        except FileNotFoundError:
            return {}

    def save_token(self, n: int, rec: dict, worktree: str | None):
        f = self.token_file(n)
        f.parent.mkdir(parents=True, exist_ok=True)
        f.write_text(json.dumps({"claim_id": rec["claim_id"], "worktree": worktree}), encoding="utf-8")

    def lease(self) -> dict:
        now = self.now()
        return {"renewed_at": iso(now), "expires_at": iso(now + dt.timedelta(minutes=self.config["lease_minutes"]))}

    def expired(self, rec: dict, grace: int = 0) -> bool:
        return self.now() > parse_time(rec["expires_at"]) + dt.timedelta(minutes=grace)

    def owned(self, n: int) -> tuple[str, dict]:
        """Return the claim only if this agent's session holds it."""
        oid, rec = self.store.read(self.ref(n))
        if not rec or rec["state"] != "active":
            raise UfError(f"#{n} has no active claim")
        if rec["agent"] != self.agent:
            raise UfError(f"#{n} is owned by {rec['agent']}, not {self.agent}")
        if rec["claim_id"] != self.token(n).get("claim_id"):
            raise UfError(f"#{n} is claimed by {self.agent} in another session or clone; "
                          f"if that session is gone run: resume-task --issue {n} --adopt")
        return oid, rec

    def claims(self) -> dict[int, dict]:
        return {int(ref[len(CLAIMS):]): rec for ref, rec in self.store.read_all(CLAIMS).items()}

    def why_not(self, issue: dict, claim: dict | None, by_number: dict[int, dict]) -> str | None:
        if issue["state"] != "open":
            return "closed"
        if not trusted(issue) and "ready" not in labels(issue):
            return "written by an outside contributor and not triaged"
        if claim and claim["state"] == "active":
            return f"claimed by {claim['agent']} until {claim['expires_at']}"
        if "ready" not in labels(issue):
            return "not labelled ready"
        for d in dependencies(issue):
            dep = by_number.get(d)
            if not dep or dep["state"] != "closed" or dep.get("state_reason") == "not_planned":
                return f"waiting for #{d}"
        return None

    def available(self) -> list[dict]:
        issues = {i["number"]: i for i in self.gh.issues()}
        claims = self.claims()
        free = [i for n, i in issues.items() if self.why_not(i, claims.get(n), issues) is None]
        return sorted(free, key=lambda i: (priority(i), i["number"]))

    def claim(self, n: int | None = None, allow_multiple=False) -> tuple[dict, dict]:
        if not allow_multiple:
            # A task waiting for the other agent's review does not stop new work.
            mine = [k for k, r in self.claims().items()
                    if r["state"] == "active" and r["agent"] == self.agent and not r["pr"]]
            if mine:
                raise UfError(f"{self.agent} already holds #{mine[0]}; use resume-task, or --allow-multiple")
        candidates = self.available()
        if n is not None:
            chosen = [i for i in candidates if i["number"] == n]
            if not chosen:
                issues = {i["number"]: i for i in self.gh.issues()}
                if n not in issues:
                    raise UfError(f"#{n} is not an issue")
                reason = self.why_not(issues[n], self.store.read(self.ref(n))[1], issues)
                if reason:
                    raise UfError(f"#{n} cannot be claimed: {reason}")
                chosen = [issues[n]]  # GitHub's list was behind on the first read
            candidates = chosen
        for issue in candidates:
            try:
                return issue, self.reserve(issue)
            except LostRace:
                if n is not None:
                    raise
        raise UfError("no task is available")

    def reserve(self, issue: dict) -> dict:
        """The atomic step. Exactly one concurrent caller can succeed."""
        n = issue["number"]
        old, prev = self.store.read(self.ref(n))
        if prev and prev["state"] == "active":
            raise LostRace(f"#{n} was just claimed by {prev['agent']}")
        branch = f"agent/{self.agent}/issue-{n}-{slugify(issue['title'])}"
        if prev and prev["state"] == "completed":  # reopened: start afresh, not on the merged branch
            branch, prev = f"{branch}-r{prev['generation'] + 1}", {"generation": prev["generation"]}
        rec = {"schema": 1, "issue": n, "agent": self.agent, "state": "active", "claim_id": uuid.uuid4().hex,
               "generation": (prev or {}).get("generation", 0) + 1, "claimed_at": iso(self.now()),
               "branch": branch,
               # Work left by an earlier owner stays findable.
               "previous_branch": (prev or {}).get("branch"), "pr": None,
               "progress": (prev or {}).get("progress", ""), "tests": (prev or {}).get("tests", ""),
               "blockers": [], "next_action": (prev or {}).get("next_action", ""), **self.lease()}
        self.store.swap(self.ref(n), old, rec, f"claim #{n} for {self.agent}")
        self.save_token(n, rec, None)
        return rec

    def update(self, n: int, message: str, **fields) -> dict:
        oid, rec = self.owned(n)
        rec = {**rec, **fields}
        self.store.swap(self.ref(n), oid, rec, message)
        return rec

    def renew(self, n: int, **fields) -> dict:
        return self.update(n, f"renew #{n}", **self.lease(), **{k: v for k, v in fields.items() if v is not None})

    def pull_of(self, rec: dict) -> dict | None:
        """The pull request of this claim; one merged before the claim belongs to earlier work."""
        pull = self.gh.pull_for(rec["branch"])
        if pull and pull.get("merged_at") and parse_time(pull["merged_at"]) < parse_time(rec["claimed_at"]):
            return None
        return pull

    def refuse_if_pull(self, rec: dict, advice: str):
        """Ownership must not change while auto-merge could still land the owner's work."""
        pull = self.pull_of(rec)
        if pull and pull.get("merged_at"):
            raise UfError(f"#{rec['issue']}: PR #{pull['number']} was merged, so the work is done")
        if pull and pull["state"] == "open":
            raise UfError(f"#{rec['issue']}: PR #{pull['number']} is open. {advice}")

    def release(self, n: int, reason: str, blockers: list[str]) -> dict:
        self.refuse_if_pull(self.owned(n)[1], "Close it first if you are giving the task up")
        rec = self.update(n, f"release #{n}: {reason}", state="released", reason=reason, blockers=blockers)
        self.token_file(n).unlink(missing_ok=True)
        return rec

    def adopt(self, n: int) -> dict:
        """Same agent, new session: rotate the claim id so the old session is fenced off."""
        oid, rec = self.store.read(self.ref(n))
        if not rec or rec["state"] != "active" or rec["agent"] != self.agent:
            raise UfError(f"#{n} is not an active claim of {self.agent}")
        rec = {**rec, "claim_id": uuid.uuid4().hex, "generation": rec["generation"] + 1, **self.lease()}
        self.store.swap(self.ref(n), oid, rec, f"{self.agent} resumes #{n} in a new session")
        self.save_token(n, rec, self.token(n).get("worktree"))
        return rec

    def recover(self, n: int) -> dict:
        """Take over a claim whose lease ran out and whose branch has gone quiet."""
        oid, rec = self.store.read(self.ref(n))
        if not rec or rec["state"] != "active":
            raise UfError(f"#{n} has no active claim to recover; use claim-task")
        grace = self.config["grace_minutes"]
        if not self.expired(rec, grace):
            raise UfError(f"#{n} is held by {rec['agent']} until {rec['expires_at']} plus {grace} min grace")
        ref = f"refs/heads/{rec['branch']}"
        if self.git.remote_refs(ref):
            self.git.run("fetch", "--quiet", "origin", f"+{ref}:refs/remotes/origin/{rec['branch']}")
            tip = parse_time(self.git.out("log", "-1", "--format=%cI", f"refs/remotes/origin/{rec['branch']}"))
            if self.now() - tip < dt.timedelta(minutes=self.config["lease_minutes"]):
                raise UfError(f"#{n}: {rec['branch']} has recent commits; ask {rec['agent']} on the issue first")
        self.refuse_if_pull(rec, "Review it, or close it first if it is abandoned")
        slug = BRANCH_RE.match(rec["branch"]).group(3)
        new = {**rec, "agent": self.agent, "claim_id": uuid.uuid4().hex, "generation": rec["generation"] + 1,
               "claimed_at": iso(self.now()), "previous_agent": rec["agent"], "previous_branch": rec["branch"],
               "branch": f"agent/{self.agent}/issue-{n}-{slug}", "pr": None, **self.lease()}
        self.store.swap(self.ref(n), oid, new, f"{self.agent} recovers stale #{n} from {rec['agent']}")
        self.save_token(n, new, None)
        return new

    # -- worktrees

    def worktree(self, rec: dict) -> Path:
        """Create, or find again, the isolated worktree for a claim. Never resets anything."""
        n, branch = rec["issue"], rec["branch"]
        listing = self.git.out("worktree", "list", "--porcelain")
        force = []
        for block in listing.split("\n\n"):
            if f"branch refs/heads/{branch}" in block.splitlines():
                path = Path(block.splitlines()[0][len("worktree "):])
                if path.exists():
                    self.save_token(n, rec, str(path))
                    return path
                force = ["--force"]  # still registered, but its directory is gone
        main = Path(listing.splitlines()[0][len("worktree "):])
        path = main.parent / self.config["worktree_dir"] / f"{self.agent}-issue-{n}"
        if path.exists() and any(path.iterdir()):
            raise UfError(f"{path} already exists and is not the worktree of {branch}; move it away first")
        remote = self.git.remote_refs("refs/heads/*")
        self.git.run("fetch", "--quiet", "origin")
        if self.git.run("show-ref", "--verify", "--quiet", f"refs/heads/{branch}", check=False).returncode == 0:
            self.git.run("worktree", "add", *force, str(path), branch)
        else:
            previous = rec.get("previous_branch")
            start = next((b for b in (branch, previous) if b and f"refs/heads/{b}" in remote),
                         self.config["default_branch"])
            self.git.run("worktree", "add", "--no-track", "-b", branch, str(path), f"origin/{start}")
        self.save_token(n, rec, str(path))
        return path

    # -- backlog

    def lock_backlog(self):
        return BacklogLock(self)

    def desired_status(self, issue: dict, claim: dict | None, by_number: dict, open_prs: set[str]) -> str:
        have = labels(issue)
        if issue["state"] == "closed":
            return "completed" if issue.get("state_reason") != "not_planned" else ""
        if claim and claim["state"] == "active":
            if claim["branch"] in open_prs:
                return "testing" if "testing" in have else "review"
            if claim["blockers"]:
                return "blocked"
            return "in-progress" if claim["progress"] else "claimed"
        if "backlog" in have or not have & set(STATUSES):
            return "backlog"
        if not trusted(issue) and "ready" not in have:
            return "backlog"  # an outsider can close and reopen an issue; that is not triage
        for d in dependencies(issue):
            dep = by_number.get(d)
            if not dep or dep["state"] != "closed" or dep.get("state_reason") == "not_planned":
                return "blocked"
        if claim and claim["state"] == "released" and claim["blockers"] and "ready" not in have:
            return "blocked"
        return "ready"

    def mirror(self, issue: dict, status: str) -> bool:
        if labels(issue) & set(STATUSES) == ({status} if status else set()):
            return False
        have = labels(self.gh.issue(issue["number"]))  # fresh, to keep label changes made meanwhile
        want = (have - set(STATUSES)) | ({status} if status else set())
        if want == have:
            return False
        self.gh.set_labels(issue["number"], want)
        return True

    def reconcile(self) -> int:
        issues = {i["number"]: i for i in self.gh.issues()}
        claims = self.claims()
        prs = {p["head"]["ref"] for p in self.gh.pages("/pulls?state=open") if not self.is_fork(p)}
        return sum(self.mirror(i, self.desired_status(i, claims.get(n), issues, prs)) for n, i in issues.items())

    def mirror_one(self, n: int, status: str, note: str | None = None):
        """Best effort: the claim ref is already the truth, and the sync workflow repairs labels."""
        try:
            self.mirror(self.gh.issue(n), status)
            if note:
                self.gh.comment(n, note)
        except UfError as e:
            print(f"note: GitHub labels/comments not updated ({e})", file=sys.stderr)

    def seed(self) -> list[int]:
        data = load_backlog()
        have = {x["name"] for x in self.gh.pages("/labels")}
        for name, (color, text) in label_catalogue(self.config).items():
            if name not in have:
                self.gh.call("POST", "/labels", {"name": name, "color": color, "description": text})
        stones = {m["title"]: m["number"] for m in self.gh.pages("/milestones?state=all")}
        for m in data["milestones"]:
            if m["title"] not in stones:
                made = self.gh.call("POST", "/milestones", {"title": m["title"], "description": m["description"]})
                stones[m["title"]] = made["number"]
        titles = {m["key"]: m["title"] for m in data["milestones"]}
        known, by_title = {}, {t["title"]: t["key"] for t in data["tasks"]}
        for i in filter(trusted, self.gh.issues()):
            m = KEY_RE.search(i.get("body") or "")
            key = m.group(1) if m else by_title.get(i["title"])
            if key:
                known.setdefault(key, i["number"])
        created, pending = [], [t for t in data["tasks"] if t["key"] not in known]
        while pending:  # load_backlog has already rejected cycles, so this always advances
            for t in [t for t in pending if all(d in known for d in t["depends"])]:
                deps = [known[d] for d in t["depends"]]
                # At the top, so that rewriting a section can never remove it.
                body = f"<!-- underforge-key: {t['key']} -->\n" + issue_body(t["goal"], t["acceptance"], deps)
                made = self.gh.create_issue(t["title"], body, ["ready", t["type"], f"priority:{t['priority']}",
                                            f"component:{t['component']}"], stones[titles[t["milestone"]]])
                known[t["key"]] = made["number"]
                created.append(made["number"])
                pending.remove(t)
                time.sleep(getattr(self.gh, "write_pause", 1))  # GitHub's content-creation limit
        return created

    def check_graph(self, issues: list[dict], n: int, deps: list[int]):
        numbers = {i["number"] for i in issues}
        missing = [d for d in deps if d not in numbers]
        if missing:
            raise UfError(f"dependency #{missing[0]} is not an issue")
        graph = dependency_graph(issues) | {n: deps}
        cycle = find_cycle({n: deps, **graph})
        if cycle and n not in cycle:
            cycle = None  # an older problem elsewhere must not stop this change; sync reports it
        if cycle:
            raise UfError("circular dependency: " + " -> ".join(f"#{c}" for c in cycle))

    def create_task(self, title, goal, acceptance, deps, kind, prio, component, milestone=None, parent=None,
                    status="ready", allow_similar=False) -> dict:
        with self.lock_backlog():  # two agents noticing the same gap must not both file it
            issues = self.gh.issues()
            for i in issues:
                same = slugify(i["title"]) == slugify(title)
                close = difflib.SequenceMatcher(None, i["title"].lower(), title.lower()).ratio() >= 0.88
                if i["state"] == "open" and (same or (close and not allow_similar)):
                    raise UfError(f"duplicate of #{i['number']}: {i['title']}"
                                  + ("" if same else " (use --allow-similar if it is really different)"))
            self.check_graph(issues, -1, deps)
            body = issue_body(goal, acceptance, deps, parent)
            stone = None
            if milestone:
                stones = {m["title"]: m["number"] for m in self.gh.pages("/milestones?state=all")}
                hits = [v for k, v in stones.items() if k.lower().startswith(milestone.lower())]
                if len(hits) != 1:
                    raise UfError(f"milestone '{milestone}' matches {len(hits)} milestones")
                stone = hits[0]
            return self.gh.create_issue(title, body, [status, kind, f"priority:{prio}", f"component:{component}"],
                                        stone)

    def update_task(self, n: int, deps=None, prio=None, status=None) -> dict:
        with self.lock_backlog():
            issues = self.gh.issues()
            issue = next((i for i in issues if i["number"] == n), None)
            if not issue:
                raise UfError(f"#{n} is not an issue")
            claim = self.store.read(self.ref(n))[1]
            if claim and claim["state"] == "active" and claim["agent"] != self.agent:
                raise UfError(f"#{n} is owned by {claim['agent']}; leave a comment instead")
            have = labels(issue)
            if deps is not None:
                self.check_graph(issues, n, deps)
                text = "\n".join(f"- #{d}" for d in deps) or "None"
                self.gh.edit_issue(n, body=set_section(issue["body"], "Dependencies", text))
            if prio:
                have = {x for x in have if not x.startswith("priority:")} | {f"priority:{prio}"}
            if status:
                have = (have - set(STATUSES)) | {status}
            self.gh.set_labels(n, have)
            return self.gh.issue(n)

    # -- reviews

    @staticmethod
    def is_fork(pull: dict) -> bool:
        """A fork can reuse a claimed branch name, so the name alone proves nothing."""
        repo = pull["head"].get("repo")  # null when the fork was deleted
        return not repo or repo["full_name"] != pull["base"]["repo"]["full_name"]

    def review_state(self, pull: dict) -> tuple[str, str]:
        if self.is_fork(pull):
            return "failure", "pull requests from forks need a maintainer"
        m = BRANCH_RE.match(pull["head"]["ref"])
        author, head = m.group(1) if m else None, pull["head"]["sha"]
        latest = {}
        for c in self.gh.comments(pull["number"]):
            m = REVIEW_RE.search(c["body"] or "")
            if not m or not trusted(c):
                continue
            try:
                v = json.loads(m.group(1))
            except ValueError:
                continue
            if v.get("agent") in self.config["agents"] and v["agent"] != author and v.get("head") == head:
                latest[v["agent"]] = v.get("verdict")
        if "request-changes" in latest.values():
            who = next(a for a, v in latest.items() if v == "request-changes")
            return "failure", f"{who} requested changes"
        if "approve" in latest.values():
            return "success", f"approved by agent {next(a for a, v in latest.items() if v == 'approve')}"
        return "pending", "waiting for the other agent to review this commit"

    def validate_pr(self, pull: dict) -> list[str]:
        problems, body = [], pull.get("body") or ""
        if self.is_fork(pull):
            return ["pull requests from forks are not part of the agent workflow; a maintainer must take it over"]
        m = BRANCH_RE.match(pull["head"]["ref"])
        if not m or m.group(1) not in self.config["agents"]:
            return ["the branch must be named agent/<claude|astra>/issue-N-short-name"]
        agent, n = m.group(1), int(m.group(2))
        for name in PR_SECTIONS:
            if not section(body, name):
                problems.append(f"section '{name}' is missing or empty")
        if not re.search(rf"\b(?:closes|fixes|resolves) #{n}\b", section(body, "Linked issue"), re.I):
            problems.append(f"'Linked issue' must contain 'Closes #{n}'")
        if agent not in section(body, "Agent identity").lower():
            problems.append(f"'Agent identity' must name {agent}")
        if "- [ ]" in section(body, "Acceptance criteria"):
            problems.append("some acceptance criteria are not ticked")
        claim = self.store.read(self.ref(n))[1]
        if not claim or claim["state"] != "active":
            problems.append(f"#{n} has no active claim")
        elif (claim["agent"], claim["branch"]) != (agent, pull["head"]["ref"]):
            problems.append(f"#{n} is claimed by {claim['agent']} on {claim['branch']}")
        return problems


class BacklogLock:
    """Short mutex around check-then-create, using the same compare-and-swap refs."""

    def __init__(self, app: App):
        self.app = app

    def __enter__(self):
        for _ in range(60):
            old, rec = self.app.store.read(BACKLOG_LOCK)
            if not rec or rec["state"] != "active" or self.app.expired(rec):
                self.rec = {"state": "active", "holder": uuid.uuid4().hex,
                            "expires_at": iso(self.app.now() + dt.timedelta(minutes=10))}
                try:
                    self.oid = self.app.store.swap(BACKLOG_LOCK, old, self.rec, "lock backlog")
                    return self
                except LostRace:
                    pass
            time.sleep(1)
        raise UfError("the backlog is being changed by someone else; try again in a few minutes")

    def __exit__(self, *exc):
        try:
            self.app.store.swap(BACKLOG_LOCK, self.oid, {**self.rec, "state": "released"}, "unlock backlog")
        except LostRace:
            pass  # it expired and someone else holds it now


# ----------------------------------------------------------------- content

def priority(issue: dict) -> int:
    return min((PRIORITIES.index(x[9:]) for x in labels(issue) if x[9:] in PRIORITIES), default=len(PRIORITIES))


def label_catalogue(config: dict) -> dict:
    out = {s: ("BFD4F2", f"Workflow state: {s} (mirror of the claim ref)") for s in STATUSES}
    out |= {"bug": ("D73A4A", "Something is broken"), "feature": ("0E8A16", "New player-facing or API capability"),
            "infrastructure": ("5319E7", "Tooling, CI, orchestration"),
            "technical-debt": ("FBCA04", "Cleanup without behaviour change")}
    out |= {f"priority:{p}": (c, f"Priority {p}") for p, c in zip(PRIORITIES, ("B60205", "D93F0B", "FBCA04", "C2E0C6"))}
    out |= {f"component:{c}": ("1D76DB", f"Component: {c}") for c in config["components"]}
    return out


def issue_body(goal: str, acceptance: list[str], deps: list[int], parent: int | None = None) -> str:
    text = f"## Goal\n\n{goal}\n\n## Acceptance criteria\n\n" + "\n".join(f"- [ ] {a}" for a in acceptance)
    text += "\n\n## Dependencies\n\n" + ("\n".join(f"- #{d}" for d in deps) or "None") + "\n"
    return text + (f"\n## Parent\n\n#{parent}\n" if parent else "")


def load_backlog() -> dict:
    data = json.loads((ROOT / "orchestration/backlog.json").read_text(encoding="utf-8"))
    config = json.loads((ROOT / "orchestration/config.json").read_text(encoding="utf-8"))
    stones = [m["key"] for m in data["milestones"]]
    keys = [t["key"] for t in data["tasks"]]
    for what, names in (("milestone key", stones), ("task key", keys), ("title", [t["title"] for t in data["tasks"]])):
        if len(set(names)) != len(names):
            raise UfError(f"backlog.json: duplicate {what}")
    for t in data["tasks"]:
        if (t["milestone"] not in stones or t["type"] not in TYPES or t["priority"] not in PRIORITIES
                or t["component"] not in config["components"] or not t["acceptance"] or not t["goal"]):
            raise UfError(f"backlog.json: task {t['key']} has an unknown or empty field")
        if set(t["depends"]) - set(keys):
            raise UfError(f"backlog.json: task {t['key']} depends on an unknown key")
    cycle = find_cycle({t["key"]: t["depends"] for t in data["tasks"]})
    if cycle:
        raise UfError("backlog.json: circular dependency " + " -> ".join(cycle))
    return data


def asset_hash(path: Path) -> str:
    """SHA-256; text is hashed with LF line endings, so git's conversion does not change it."""
    data = path.read_bytes()
    return hashlib.sha256(data if b"\0" in data else data.replace(b"\r\n", b"\n")).hexdigest()


def check_assets(root: Path, files: list[str]) -> list[str]:
    """Every asset in `files` has one correct entry in the provenance file. Format: docs/design/provenance.md"""
    assets = {f for f in files if (root / f).is_file() and f != PROVENANCE
              and (f.startswith("assets/") or Path(f).suffix.lower() in ASSET_TYPES)}
    try:
        entries = json.loads((root / PROVENANCE).read_text(encoding="utf-8"))["assets"]
        paths = [e["path"] for e in entries]
        in_order = sorted(set(paths))
    except (OSError, ValueError, KeyError, TypeError) as e:
        return [f"{PROVENANCE} is missing or malformed ({type(e).__name__}: {e})"]
    problems = [f"{name} has no entry in {PROVENANCE}" for name in sorted(assets - set(paths))]
    if paths != in_order:
        problems.append(f"{PROVENANCE}: entries must be sorted by path, without duplicates")
    for e in entries:
        where = f"{PROVENANCE}: {e['path']}"
        if set(e) != ASSET_FIELDS or not all(isinstance(v, str) and v.strip() for v in e.values()):
            problems.append(f"{where}: needs exactly these fields, none empty: {', '.join(sorted(ASSET_FIELDS))}")
            continue
        if e["path"] not in assets:
            problems.append(f"{where}: no such asset in the repository")
        elif e["sha256"] != asset_hash(root / e["path"]):
            problems.append(f"{where}: the file changed; check its origin and record sha256 {asset_hash(root / e['path'])}")
        if e["method"] not in ASSET_METHODS:
            problems.append(f"{where}: method must be one of {', '.join(ASSET_METHODS)}")
        if e["method"] == "script" and e["source"] not in files:
            problems.append(f"{where}: source must be the script in this repository that made it")
        if e["method"] == "third-party" and ("://" not in e["source"] or e["licence"] == "pending"):
            problems.append(f"{where}: third-party work needs a source URL and its actual licence")
        try:
            dt.datetime.strptime(e["date"], "%Y-%m-%d")
        except ValueError:
            problems.append(f"{where}: date must be YYYY-MM-DD")
    return problems


def check_repo(root: Path = ROOT) -> list[str]:
    problems = []
    for name in ("README.md", "AGENTS.md", "CLAUDE.md", "PROJECT_GOAL.md", "ARCHITECTURE.md", "ROADMAP.md",
                 "CONTRIBUTING.md", "docs/orchestration/PROTOCOL.md", "docs/decisions", "docs/development",
                 "docs/api", ".github/pull_request_template.md"):
        if not (root / name).exists():
            problems.append(f"{name} is missing")
    for name in ("AGENTS.md", "CLAUDE.md"):
        if (root / name).exists() and "docs/orchestration/PROTOCOL.md" not in (root / name).read_text(encoding="utf-8"):
            problems.append(f"{name} does not reference the shared protocol")
    for cmd in PS_COMMANDS:
        if not (root / "scripts" / f"{cmd}.ps1").exists():
            problems.append(f"scripts/{cmd}.ps1 is missing")
    tracked = subprocess.run(["git", "ls-files", "-z", "--cached", "--others", "--exclude-standard"], cwd=root,
                             capture_output=True, text=True, encoding="utf-8").stdout.split("\0")
    secret = re.compile(r"gh[pousr]_[A-Za-z0-9]{30,}|github_pat_\w{30,}|sk-[A-Za-z0-9_-]{30,}|"
                        r"-----BEGIN [A-Z ]*PRIVATE KEY-----")
    for name in filter(None, tracked):
        path = root / name
        if not path.is_file() or path.stat().st_size > 2_000_000:
            continue
        text = path.read_text(encoding="utf-8", errors="ignore")
        if secret.search(text):
            problems.append(f"{name} looks like it contains a credential")
        if name.endswith(".md"):
            for link in re.findall(r"\]\(([^)\s]+)\)", text):
                target = link.split("#")[0]
                if target and "://" not in target and not (path.parent / urllib.parse.unquote(target)).exists():
                    problems.append(f"{name}: broken link {link}")
    problems += check_assets(root, list(filter(None, tracked)))
    try:
        load_backlog()
    except UfError as e:
        problems.append(str(e))
    return problems


# --------------------------------------------------------------------- CLI

PS_COMMANDS = ["next-task", "claim-task", "task-status", "renew-claim", "release-task", "complete-task",
               "sync-backlog", "create-task", "update-task", "request-review", "review-pr", "resume-task"]


def show(rec: dict, app: App | None = None):
    keys = ("issue", "agent", "state", "generation", "claimed_at", "renewed_at", "expires_at", "branch",
            "previous_branch", "pr", "progress", "tests", "blockers", "next_action", "reason")
    for k in keys:
        if rec.get(k):
            print(f"  {k + ':':17}{rec[k]}")
    if app and rec["state"] == "active" and app.expired(rec):
        print("  lease:           EXPIRED")


def text_arg(value: str | None, file: str | None) -> str | None:
    if not file:
        return value
    raw = Path(file).read_bytes()
    # Windows PowerShell 5.1 writes UTF-16 with ">".
    return raw.decode("utf-16" if raw[:2] in (b"\xff\xfe", b"\xfe\xff") else "utf-8-sig").strip()


def cmd_next(app, a):
    tasks = app.available()
    if not tasks:
        raise UfError("no task is available; see sync-backlog, or create-task")
    for i in tasks[:a.limit]:
        p = priority(i)
        print(f"#{i['number']} [{PRIORITIES[p] if p < 4 else '--'}] {i['title']}\n  {i['html_url']}")


def cmd_claim(app, a):
    issue, rec = app.claim(a.issue, a.allow_multiple)
    print(f"claimed #{rec['issue']}: {issue['title']}")
    show(rec)
    app.mirror_one(rec["issue"], "claimed", f"**{app.agent}** claimed this task (generation {rec['generation']}, "
                   f"lease until {rec['expires_at']}). Branch: `{rec['branch']}`")
    if not a.no_worktree:
        print(f"  worktree:        {app.worktree(rec)}")


def cmd_status(app, a):
    if a.verify:
        if not a.issue:
            raise UfError("--verify needs --issue")
        app.owned(a.issue)
        print(f"{app.agent} owns #{a.issue}")
        return
    claims = {a.issue: app.store.read(app.ref(a.issue))[1]} if a.issue else app.claims()
    shown = [r for r in claims.values() if r and (a.issue or a.all or r["state"] == "active")]
    if a.json:
        print(json.dumps(shown, indent=2))
        return
    for rec in shown:
        print(f"#{rec['issue']}")
        show(rec, app)
    if not shown:
        print("no claim record" if a.issue else "no active claims")


def cmd_renew(app, a):
    rec = app.renew(a.issue, progress=text_arg(a.progress, a.progress_file), tests=a.tests, next_action=a.next,
                    blockers=[] if a.clear_blockers else a.blocker)
    show(rec)
    if not rec["pr"]:
        app.mirror_one(a.issue, "blocked" if rec["blockers"] else "in-progress" if rec["progress"] else "claimed",
                       f"**{app.agent}** is blocked: {'; '.join(a.blocker)}" if a.blocker else None)


def cmd_release(app, a):
    app.release(a.issue, a.reason, a.blocker or [])
    app.mirror_one(a.issue, "blocked" if a.blocker else "ready",
                   f"**{app.agent}** released this task: {a.reason}"
                   + (f"\n\nBlocked by: {'; '.join(a.blocker)}" if a.blocker else ""))
    print(f"released #{a.issue}; the branch and worktree were left in place")


def cmd_complete(app, a):
    _, rec = app.owned(a.issue)
    pull = app.pull_of(rec)
    if not pull or not pull.get("merged_at"):
        raise UfError(f"no merged pull request for {rec['branch']}; a task is complete only after its merge")
    worktree = app.token(a.issue).get("worktree")
    app.update(a.issue, f"complete #{a.issue}", state="completed", pr=pull["number"], blockers=[], next_action="")
    app.token_file(a.issue).unlink(missing_ok=True)
    if app.gh.issue(a.issue)["state"] == "open":
        app.gh.edit_issue(a.issue, state="closed", state_reason="completed")
    app.mirror_one(a.issue, "completed")
    print(f"completed #{a.issue} with PR #{pull['number']}")
    if worktree and Path(worktree).exists():
        # No --force: git itself refuses if there is uncommitted work.
        main = app.git.common_dir()
        p = app.git.run("worktree", "remove", worktree, check=False, cwd=main)
        print(f"removed {worktree}" if p.returncode == 0 else f"kept {worktree}: {p.stderr.strip()}")


def cmd_sync(app, a):
    load_backlog()
    if a.seed:
        with app.lock_backlog():
            print(f"created {len(app.seed())} issues")
    print(f"updated labels on {app.reconcile()} issues")
    issues = app.gh.issues()
    cycle = find_cycle(dependency_graph(issues))
    if cycle:
        raise UfError("circular dependency: " + " -> ".join(f"#{c}" for c in cycle))
    for n, rec in app.claims().items():
        if rec["state"] == "active" and app.expired(rec, app.config["grace_minutes"]):
            print(f"stale: #{n} held by {rec['agent']} since {rec['renewed_at']}")


def cmd_create(app, a):
    made = app.create_task(a.title, text_arg(a.goal, a.goal_file) or a.title, a.accept, a.depends or [], a.type,
                           a.priority, a.component, a.milestone, a.parent, a.status, a.allow_similar)
    print(f"created #{made['number']} {made['html_url']}")


def cmd_update(app, a):
    app.update_task(a.issue, [] if a.no_depends else a.depends, a.priority, a.status)
    print(f"updated #{a.issue}")


def cmd_request_review(app, a):
    _, rec = app.owned(a.issue)
    cwd = Path(app.token(a.issue).get("worktree") or app.git.cwd)
    if app.git.out("branch", "--show-current", cwd=cwd) != rec["branch"]:
        raise UfError(f"{cwd} is not on {rec['branch']}")
    if app.git.out("status", "--porcelain", cwd=cwd):
        raise UfError(f"commit or remove the changes in {cwd} first")
    issue = app.gh.issue(a.issue)
    other = next(x for x in app.config["agents"] if x != app.agent)
    criteria = section(issue["body"], "Acceptance criteria")
    if a.criteria_met:
        criteria = criteria.replace("- [ ]", "- [x]")
    parts = [f"Closes #{a.issue}", f"{app.agent} (claim generation {rec['generation']})",
             text_arg(a.summary, a.summary_file), criteria, text_arg(a.tests, a.tests_file), a.compat, a.limitations]
    body = "\n".join(f"## {name}\n\n{text}\n" for name, text in zip(PR_SECTIONS, parts))
    app.git.run("push", "origin", f"HEAD:refs/heads/{rec['branch']}", cwd=cwd)
    if not app.gh.can_write:
        out = app.git.common_dir() / "underforge" / f"pr-{a.issue}.md"
        out.write_text(body, encoding="utf-8")
        raise UfError(f"branch pushed, but opening the PR needs 'gh auth login'. Body saved to {out}")
    pull = app.gh.pull_for(rec["branch"])
    if pull and pull["state"] == "open":
        pull = app.gh.call("PATCH", f"/pulls/{pull['number']}", {"body": body})
    else:
        pull = app.gh.call("POST", "/pulls", {"title": f"{issue['title']} (#{a.issue})", "head": rec["branch"],
                                              "base": app.config["default_branch"], "body": body})
    app.renew(a.issue, pr=pull["number"], tests=text_arg(a.tests, a.tests_file), next_action=f"complete the task after PR #{pull['number']} merges")
    app.mirror_one(a.issue, "review")
    app.gh.comment(pull["number"], f"**{app.agent}** requests a review from **{other}** of `{pull['head']['sha']}`.\n\n"
                   f"`python scripts/uf.py --agent {other} review-pr --pr {pull['number']} --verdict ...`")
    print(f"review requested from {other}: {pull['html_url']}")
    if not a.no_auto_merge:
        q = "mutation($id:ID!){enablePullRequestAutoMerge(input:{pullRequestId:$id,mergeMethod:SQUASH}){clientMutationId}}"
        r = app.gh.call("POST", "/graphql", {"query": q, "variables": {"id": pull["node_id"]}})
        err = r.get("errors")
        print(f"auto-merge not enabled: {err[0]['message']}" if err else "auto-merge enabled; GitHub merges when all "
              "required checks pass")


def cmd_review(app, a):
    pull = app.gh.pull(a.pr)
    m = BRANCH_RE.match(pull["head"]["ref"])
    if m and m.group(1) == app.agent:
        raise UfError(f"PR #{a.pr} was written by {app.agent}; the other agent must review it")
    findings = text_arg(a.findings, a.findings_file)
    if not findings or len(findings) < 40:
        raise UfError("describe what you checked and what you found (at least 40 characters)")
    marker = json.dumps({"agent": app.agent, "head": pull["head"]["sha"], "verdict": a.verdict})
    app.gh.comment(a.pr, f"### Cross-agent review by {app.agent}: {a.verdict}\n\nCommit `{pull['head']['sha']}`\n\n"
                   f"{findings}\n\n_The agents share one GitHub account, so this is a declared agent review, not a "
                   f"GitHub approval._\n\n<!-- underforge-review: {marker} -->")
    print(f"recorded {a.verdict} for PR #{a.pr}")


def cmd_resume(app, a):
    if a.recover:
        if not a.issue:
            raise UfError("--recover needs --issue")
        rec = app.recover(a.issue)
        app.mirror_one(a.issue, "in-progress" if rec["progress"] else "claimed",
                       f"**{app.agent}** recovered this task from **{rec['previous_agent']}** after its lease "
                       f"expired. Earlier work: `{rec['previous_branch']}`")
    elif a.issue:
        rec = app.adopt(a.issue) if a.adopt else app.renew(a.issue)
    else:
        mine = [r for r in app.claims().values() if r["state"] == "active" and r["agent"] == app.agent]
        if not mine:
            print("nothing to resume; use claim-task")
            return
        if len(mine) > 1:
            raise UfError("several active claims, choose one with --issue: " + ", ".join(f"#{r['issue']}" for r in mine))
        rec = app.adopt(mine[0]["issue"]) if a.adopt else app.renew(mine[0]["issue"])
    print(f"resuming #{rec['issue']}")
    show(rec)
    if not a.no_worktree:
        print(f"  worktree:        {app.worktree(rec)}")


def cmd_gate(app, a):
    pull = app.gh.pull(a.pr)
    if app.is_fork(pull):
        # Statuses belong to commits. A fork PR of an approved commit must not overwrite its status.
        print("fork: no status set, so the required check stays missing")
        return
    state, text = app.review_state(pull)
    app.gh.call("POST", f"/statuses/{pull['head']['sha']}",
                {"state": state, "context": "cross-agent-review", "description": text})
    print(f"{state}: {text}")


def cmd_validate(app, a):
    # The live PR, not the event payload, so that a re-run sees an edited body.
    problems = app.validate_pr(app.gh.pull(a.pr))
    for p in problems:
        print(f"- {p}")
    if problems:
        raise UfError("the pull request does not follow the protocol")
    print("pull request follows the protocol")


def cmd_check(app, a):
    problems = check_repo()
    for p in problems:
        print(f"- {p}")
    if problems:
        raise UfError("repository check failed")
    print("repository is consistent")


def cmd_configure(app, a):
    """Protect main and allow auto-merge. Only tightens protection; never changes visibility."""
    branch = app.config["default_branch"]
    # Not "strict": bringing a branch up to date makes a new commit, which voids its review, so
    # two active agents would keep invalidating each other. CI on main catches bad combinations.
    rules = {"required_status_checks": {"strict": False, "contexts": app.config["required_checks"]},
             "enforce_admins": True, "required_pull_request_reviews": None, "restrictions": None,
             "allow_force_pushes": False, "allow_deletions": False, "required_conversation_resolution": True}
    if not a.apply:
        print(json.dumps({"repository": {"allow_auto_merge": True, "delete_branch_on_merge": True},
                          f"protection of {branch}": rules}, indent=2))
        print("dry run; add --apply")
        return
    if app.gh.call("GET", f"/branches/{branch}")["protected"]:
        raise UfError(f"{branch} is already protected; change it by hand so that no existing rule is lost")
    app.gh.call("PATCH", "", {"allow_auto_merge": True, "delete_branch_on_merge": True})
    app.gh.call("PUT", f"/branches/{branch}/protection", rules)
    print(f"{branch} is protected; required checks: {', '.join(app.config['required_checks'])}")


def parser(config: dict) -> argparse.ArgumentParser:
    p = argparse.ArgumentParser(prog="uf", description="Underforge task orchestration")
    p.add_argument("--agent", choices=config["agents"], help="agent identity (or set UNDERFORGE_AGENT)")
    sub = p.add_subparsers(dest="cmd", required=True)

    def add(name, fn, *args, issue=None):
        s = sub.add_parser(name)
        # Accepted after the command too, so the PowerShell wrappers can take it.
        s.add_argument("--agent", choices=config["agents"], default=argparse.SUPPRESS)
        if issue is not None:
            s.add_argument("--issue", type=int, required=issue)
        for flags, kw in args:
            s.add_argument(*flags.split(), **kw)
        s.set_defaults(fn=fn)

    flag = {"action": "store_true"}
    many = {"action": "append"}
    nums = {"type": int, "nargs": "+"}
    add("next-task", cmd_next, ("--limit", {"type": int, "default": 5}))
    add("claim-task", cmd_claim, ("--allow-multiple", flag), ("--no-worktree", flag), issue=False)
    add("task-status", cmd_status, ("--verify", flag), ("--all", flag), ("--json", flag), issue=False)
    add("renew-claim", cmd_renew, ("--progress", {}), ("--progress-file", {}), ("--tests", {}), ("--next", {}),
        ("--blocker", many), ("--clear-blockers", flag), issue=True)
    add("release-task", cmd_release, ("--reason", {"required": True}), ("--blocker", many), issue=True)
    add("complete-task", cmd_complete, issue=True)
    add("sync-backlog", cmd_sync, ("--seed", flag))
    add("create-task", cmd_create, ("--title", {"required": True}), ("--goal", {}), ("--goal-file", {}),
        ("--accept", {"action": "append", "required": True}), ("--depends", nums),
        ("--type", {"choices": TYPES, "default": "feature"}), ("--priority", {"choices": PRIORITIES, "default": "P2"}),
        ("--component", {"choices": config["components"], "required": True}), ("--milestone", {}),
        ("--parent", {"type": int}), ("--status", {"choices": ["ready", "backlog"], "default": "ready"}),
        ("--allow-similar", flag))
    add("update-task", cmd_update, ("--depends", nums), ("--no-depends", flag), ("--priority", {"choices": PRIORITIES}),
        ("--status", {"choices": ["ready", "backlog"]}), issue=True)
    add("request-review", cmd_request_review, ("--summary", {}), ("--summary-file", {}), ("--tests", {}),
        ("--tests-file", {}), ("--compat", {"required": True}), ("--limitations", {"required": True}),
        ("--criteria-met", flag), ("--no-auto-merge", flag), issue=True)
    add("review-pr", cmd_review, ("--pr", {"type": int, "required": True}),
        ("--verdict", {"choices": ["approve", "request-changes"], "required": True}), ("--findings", {}),
        ("--findings-file", {}))
    add("resume-task", cmd_resume, ("--adopt", flag), ("--recover", flag), ("--no-worktree", flag), issue=False)
    add("review-gate", cmd_gate, ("--pr", {"type": int, "required": True}))
    add("validate-pr", cmd_validate, ("--pr", {"type": int, "required": True}))
    add("check-repo", cmd_check)
    add("configure-repo", cmd_configure, ("--apply", flag))
    return p


def main(argv=None) -> int:
    for stream in (sys.stdout, sys.stderr):
        stream.reconfigure(encoding="utf-8", errors="replace")
    config = json.loads((ROOT / "orchestration/config.json").read_text(encoding="utf-8"))
    a = parser(config).parse_args(argv)
    try:
        if a.cmd == "request-review" and not ((a.summary or a.summary_file) and (a.tests or a.tests_file)):
            raise UfError("request-review needs --summary[-file] and --tests[-file]")
        a.fn(App(Path.cwd(), a.agent), a)
        return 0
    except UfError as e:
        print(f"error: {e}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main())
