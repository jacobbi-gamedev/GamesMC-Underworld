# 0004: Orchestration in Python

- Status: Accepted
- Date: 2026-12-24

## Context

The task tool must run on Windows and in Linux CI, before any Rust code or toolchain exists here. It handles JSON, git and the GitHub API, and it must be easy to test. PowerShell is the usual shell on the development machine.

## Decision

All logic lives in one file, `scripts/uf.py`, for Python 3.10 or newer, using only the standard library. It calls the `git` command and talks to GitHub over HTTPS.

The `.ps1` files in `scripts/` are thin wrappers: they find Python and pass the arguments on. `scripts/uf.sh` serves POSIX shells. Wrappers contain no protocol logic.

## Alternatives

- **PowerShell only**: Windows PowerShell and PowerShell 7 differ, and native-command errors and quoting are hard to handle reliably on two systems.
- **Rust**: matches the product, but every agent and CI job would have to compile a tool before claiming a task.
- **Python with packages**: nicer libraries, but needs an environment set up first and adds supply-chain risk to a tool with write access.

## Consequences

- It runs from a fresh clone with only Python and git. Writing to issues and pull requests also needs GitHub credentials.
- There is one implementation to test, and CI runs the tests on Linux and Windows.
- We write some HTTP code that a library would provide.
- Python is for repository tooling only. Game code is Rust.
