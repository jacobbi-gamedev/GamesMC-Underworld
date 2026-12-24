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

The [storage crate](../../storage/README.md) can be tested independently. The ModCore task will decide the root workspace layout. See [ARCHITECTURE.md](../../ARCHITECTURE.md) for the proposal.

## What you need today

Git and Python 3.10 or newer. From the repository root:

```sh
python scripts/uf.py check-repo
sh tests/orchestration/run_parallel.sh
```

The first command checks required files, Markdown links, the backlog, asset records and accidental credentials. The second runs the orchestration tests; on Windows, run it from Git Bash.

To take a task, follow [CONTRIBUTING.md](../../CONTRIBUTING.md) and the [protocol](../orchestration/PROTOCOL.md).

## Planned Rust setup

For ModCore and game integration:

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

The orchestration matrix also runs the standalone storage checks on both platforms. The workspace
`rust` job starts when a root `Cargo.toml` exists. Commit the workspace lockfile and move the
storage checks into that job when integrating the crate.
