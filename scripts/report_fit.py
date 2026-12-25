"""Report a failed scheduled Horizon fits check. Serialize callers in Actions."""

import json
import os
import re
import subprocess
import sys

TITLE = "Horizon compatibility check failed"
MARKER = "<!-- underforge:scheduled-fits -->"
BOT = "github-actions[bot]"


def api(method, endpoint, payload=None):
    command = ["gh", "api", "--hostname", "github.com", "--method", method, endpoint]
    if payload is None:
        command.extend(["--paginate", "--slurp"])
    else:
        command.extend(["--input", "-", "--silent"])
    result = subprocess.run(
        command,
        input=json.dumps(payload) if payload is not None else None,
        capture_output=True,
        encoding="utf-8",
        check=True,
    )
    if payload is None:
        return json.loads(result.stdout)


def find_report(pages):
    if not isinstance(pages, list) or not pages:
        raise ValueError("Missing issue list")
    matches = []
    for page in pages:
        if not isinstance(page, list):
            raise ValueError("Invalid issue list")
        for issue in page:
            author = issue.get("user") or {}
            if (
                "pull_request" not in issue
                and author.get("login") == BOT
                and author.get("type") == "Bot"
                and issue.get("title") == TITLE
                and (issue.get("body") or "").startswith(MARKER + "\n")
            ):
                number = issue["number"]
                if type(number) is not int or number <= 0:
                    raise ValueError("Invalid issue number")
                matches.append((issue["state"] != "open", number))
    return min(matches)[1] if matches else None


def report():
    repo = os.environ.get("GITHUB_REPOSITORY", "")
    run = os.environ.get("GITHUB_RUN_ID", "")
    if (
        not os.environ.get("GH_TOKEN")
        or not re.fullmatch(r"[a-zA-Z0-9][a-zA-Z0-9-]*/[a-zA-Z0-9_.-]+", repo)
        or repo.split("/")[1] in (".", "..")
        or not re.fullmatch(r"[1-9][0-9]*", run)
    ):
        raise ValueError("Invalid Actions environment")

    endpoint = f"repos/{repo}/issues"
    url = f"https://github.com/{repo}/actions/runs/{run}"
    body = (
        f"{MARKER}\nThe scheduled Horizon compatibility check failed.\n\n"
        f"Inspect the [failing run]({url}) for the affected package and diagnostics. "
        "Verify the failure with the pinned toolchain before changing the supported build."
    )
    pages = api("GET", endpoint + "?state=all&creator=github-actions%5Bbot%5D&per_page=100")
    number = find_report(pages)
    if number is None:
        api("POST", endpoint, {"title": TITLE, "body": body})
    else:
        api("PATCH", f"{endpoint}/{number}", {"state": "open", "body": body})


if __name__ == "__main__":
    try:
        report()
    except (OSError, ValueError, subprocess.CalledProcessError, KeyError, AttributeError):
        sys.exit("Cannot report Horizon compatibility failure. Check Actions context and issue access.")
