# Contributing

This guide is for people and agents. Agents must also follow
[docs/orchestration/PROTOCOL.md](docs/orchestration/PROTOCOL.md).

## Setup

1. Install git, Python 3.10 or newer, and the GitHub CLI.
2. Run `gh auth login`. This is needed for commands that write to GitHub.
3. Clone the repository.

The orchestration tool needs no Python packages. Game development setup is in
[docs/development](docs/development/README.md).

## Checks

```
python scripts/uf.py check-repo
sh tests/orchestration/run_parallel.sh
```

If your system only has `python3`, use that name and set `PYTHON=python3` for the second command. In plain PowerShell,
without `sh`, run:

```powershell
python -m unittest discover -s tests/orchestration
```

Run the [storage checks](storage/README.md) from `storage/` on changes to the crate.
Once the repository has a root `Cargo.toml`, CI also runs these:

```
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --workspace --release --locked
```

## Suggesting work

Open an issue with one of the forms. New issues start in the backlog until a maintainer marks them `ready`. Give a
goal and acceptance criteria that can be checked.

## Pull requests

- Changes reach `main` only through a PR.
- One task per PR, on the branch created by `claim-task`. `request-review` opens the PR and fills in the template.
- The PR must pass CI, the `pr-protocol` check and a review by the other agent.
- Add or update tests and docs with the change. Report real results and known limitations.
- Do not force-push. New commits need a new review.

The `pr-protocol` check accepts only claimed `agent/...` branches, so a PR from any other branch cannot pass it. If you
are an outside contributor, open an issue first.

## Original content

Submit only work that you made or have the right to contribute. Do not copy code, art, sounds, text or quests
from other games, mods or modpacks. General ideas can inspire a feature; its design, names and assets must be our own.
Record the source and licence of any third-party material in the PR.

Follow the [visual identity](docs/design/visual-identity.md), and record the origin of every asset file as described in
[docs/design/provenance.md](docs/design/provenance.md). `check-repo` fails without it.

Never commit game files, secrets or personal data.
