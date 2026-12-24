# Development

## Repository layout

| Path | Contents |
| --- | --- |
| `scripts/` | Task tool `uf.py` and its wrappers |
| `orchestration/` | Tool configuration and seed backlog |
| `tests/orchestration/` | Tests of the task tool |
| `.github/` | Workflows and templates |
| `docs/orchestration/` | [Protocol](../orchestration/PROTOCOL.md), [recovery](../orchestration/RECOVERY.md), [automation](../orchestration/AUTOMATION.md) |
| `assets/` | Art and sound, with their [recorded origin](../design/provenance.md) |
| `docs/design/` | [Visual identity](../design/visual-identity.md), asset records |
| `docs/decisions/` | [Decision records](../decisions/README.md) |
| `docs/api/` | [API documentation](../api/README.md) |

There are no Rust crates yet. Their layout is decided by the backlog task "Decide ModCore's architecture and crate layout"; see [ARCHITECTURE.md](../../ARCHITECTURE.md) for the proposal.

## What you need today

Git and Python 3.10 or newer. From the repository root:

```sh
python scripts/uf.py check-repo
sh tests/orchestration/run_parallel.sh
```

The first command checks required files, Markdown links, the backlog, asset records and accidental credentials. The second runs the orchestration tests; on Windows, run it from Git Bash.

To take a task, follow [CONTRIBUTING.md](../../CONTRIBUTING.md) and the [protocol](../orchestration/PROTOCOL.md).

## Planned Rust setup

Not needed yet, and not yet tried in this project.

- Rust 1.95 or newer, as [Horizon's documentation](https://playhorizon.dev/docs/make-a-mod) requires, pinned in the repository
- `cargo horizon-mod new|check|build|fits` for mod packages
- Unit tests with the `testing` feature and `FakeHost` ([testing guide](https://playhorizon.dev/docs/test-a-mod))
- A Horizon checkout **outside** this repository, and your own legal copy of the game for running it

The task "Build Horizon and record a reproducible toolchain" will add exact versions and commands in `docs/development/horizon-toolchain.md`. Never commit Minecraft or Horizon game files.

## Continuous integration

`.github/workflows/ci.yml` runs on pull requests and on pushes to `main`.

| Job | What it does |
| --- | --- |
| `detect` | Looks for `Cargo.toml` in the repository root |
| `consistency` | Runs `check-repo` |
| `orchestration` | Runs the task tool tests on Linux and Windows, and starts every wrapper in Windows PowerShell |
| `rust` | Formatting, Clippy with warnings denied, tests and a release build on Linux and Windows |
| `ci-ok` | Combines the results; this is the required check |

**While there is no `Cargo.toml`, the `rust` job is skipped** and the run shows a notice that no Rust code was checked. `ci-ok` accepts the skip only in that case, so a green result today says nothing about Rust. The job starts running as soon as a root `Cargo.toml` exists, with no workflow change. `Cargo.lock` must be committed with it, because the build uses `--locked`.
