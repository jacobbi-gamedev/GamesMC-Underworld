#!/usr/bin/env python3
"""Check every mods/<name> project or compare it to Horizon Nightly."""
from __future__ import annotations

import argparse
from pathlib import Path
import re
import stat
import subprocess
import sys
import tempfile

if __package__:
    from . import stage_native
else:
    import stage_native


ROOT = Path(__file__).resolve().parents[1]
MANIFEST = "horizon-mod.toml"


def copy_project(source: Path, destination: Path) -> None:
    """Copy standalone mod inputs without inheriting SDKs or build artifacts."""
    roots = {MANIFEST, "Cargo.toml"}
    trees = {"src": {".rs"}, "data": {".json"}, "assets": {".json", ".png"}}
    pending = list(source.iterdir())
    while pending:
        entry = pending.pop()
        relative = entry.relative_to(source)
        path = stage_native._checked(entry)
        info = path.stat()
        if not path.is_relative_to(source) or entry.name.startswith("."):
            raise ValueError(f"unexpected standalone mod path: {entry}")
        allowed = trees.get(relative.parts[0], set())
        if stat.S_ISDIR(info.st_mode) and allowed:
            pending.extend(path.iterdir())
        elif (
            stat.S_ISREG(info.st_mode)
            and info.st_nlink == 1
            and (relative.as_posix() in roots or entry.suffix in allowed)
        ):
            target = destination / relative
            target.parent.mkdir(parents=True, exist_ok=True)
            with target.open("xb") as output:
                output.write(path.read_bytes())
        else:
            raise ValueError(f"unexpected standalone mod input: {entry}")
    if not (destination / MANIFEST).is_file():
        raise ValueError(f"missing {source / MANIFEST}")


def run_tool(project: Path, mode: str) -> int:
    result = subprocess.run(
        ["cargo", "horizon-mod", mode], cwd=project, stdout=subprocess.PIPE,
        encoding="utf-8", errors="replace", check=False,
    )
    print(result.stdout, end="", flush=True)
    if mode == "check":
        return int(result.returncode != 0)
    # Pinned sdk_cmds.rs::fits_lines prints one build verdict for the default
    # Nightly. Cargo itself can also exit 1, so require a mismatch line too.
    if result.returncode == 0:
        return 0
    if result.returncode == 1 and re.search(r"^\S.*  does not fit: .+", result.stdout, re.M):
        return 1
    return 2  # Includes unknown builds, inapplicable checks and tool failures.


def run(root: Path, mode: str) -> int:
    """Report every mod. A confirmed mismatch takes priority over unknowns."""
    mods = stage_native._checked(root / "mods")
    projects = sorted(mods.iterdir())
    if not projects:
        raise ValueError("no mods found")
    statuses = set()
    for source in projects:
        print(f"cargo horizon-mod {mode} in mods/{source.name}", flush=True)
        try:
            with tempfile.TemporaryDirectory(prefix="uf-") as tmp:
                project = Path(tmp).resolve() / "project"
                source = stage_native._checked(source)
                if source.name == "underforge":
                    stage_native.stage(root, project)
                else:
                    copy_project(source, project)
                status = run_tool(project, mode)
        except (ValueError, OSError) as exc:
            print(f"{source.name}: {exc}", file=sys.stderr)
            status = 2
        statuses.add(status)
        if status:
            reason = "unable to verify" if status == 2 else (
                "incompatible" if mode == "fits" else "check failed"
            )
            print(f"{source.name}: {reason}", file=sys.stderr)
    return 1 if 1 in statuses else max(statuses)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=["check", "fits"])
    args = parser.parse_args()
    try:
        return run(ROOT, args.mode)
    except (ValueError, OSError) as exc:
        print(f"error: {exc}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main())
