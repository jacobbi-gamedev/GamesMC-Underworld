# Development

## Repository layout

| Path | Contents |
| --- | --- |
| `scripts/` | Task tool `uf.py` and its wrappers |
| `orchestration/` | Tool configuration and seed backlog |
| `tests/orchestration/` | Tests of the task tool |
| `.github/` | Workflows and templates |
| `crates/modcore/` | ModCore: validated identifiers and the shared definition registry |
| `crates/networks/` | [Resource graphs, balancing and conservation](../../crates/networks/README.md) |
| `storage/` | [Storage index and crafting previews](../../storage/README.md) |
| `crates/quests/` | [Quest definitions, validation and player saves](../../crates/quests/README.md) |
| `docs/orchestration/` | [Protocol](../orchestration/PROTOCOL.md), [recovery](../orchestration/RECOVERY.md), [automation](../orchestration/AUTOMATION.md) |
| `assets/` | Art and sound, with their [recorded origin](../design/provenance.md) |
| `docs/design/` | [Visual identity](../design/visual-identity.md), asset records |
| `docs/decisions/` | [Decision records](../decisions/README.md) |
| `docs/api/` | [API documentation](../api/README.md) |

See [ARCHITECTURE.md](../../ARCHITECTURE.md) for how the parts fit together.

## What you need today

Git and Python 3.10 or newer. From the repository root:

```sh
python scripts/uf.py check-repo
sh tests/orchestration/run_parallel.sh
```

The first command checks required files, Markdown links, the backlog, asset records and accidental credentials. The second runs the orchestration tests; on Windows, run it from Git Bash.

To take a task, follow [CONTRIBUTING.md](../../CONTRIBUTING.md) and the [protocol](../orchestration/PROTOCOL.md).

## Rust workspace

The root `Cargo.toml` holds the engine-independent crates. They need no Horizon checkout or game files. Install
[rustup](https://rustup.rs/); it picks the version in `rust-toolchain.toml` and may download it on first use. From the
repository root:

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --workspace --release --locked
```

Rules, from [ADR 0009](../decisions/0009-modcore-boundaries.md):

- Use the standard library and workspace crates only. The one `Cargo.lock` is in the root.
- Inside a crate, import with `super::` or `self::`, never `crate::`. The same files are also compiled as modules of the
  native mod, where `crate` is a different root. Attributes in `lib.rs` must work on a module too.
- Inherit the edition from the workspace, because the native mod is a single crate.
- ModCore returns `Result` instead of panicking. Its `lib.rs` denies `unwrap`, indexing and similar outside tests.

## Planned game integration

- `cargo horizon-mod new|check|build|fits` for mod packages
- Unit tests with the `testing` feature and `FakeHost` ([testing guide](https://playhorizon.dev/docs/test-a-mod))
- A Horizon checkout **outside** this repository, and your own legal copy of the game for running it

[horizon-toolchain.md](horizon-toolchain.md) has the pinned Horizon revision, the exact versions and the build commands. Never commit Minecraft or Horizon game files.

## Continuous integration

`.github/workflows/ci.yml` runs on pull requests and on pushes to `main`.

| Job | What it does |
| --- | --- |
| `consistency` | Runs `check-repo` |
| `orchestration` | Runs the task tool tests on Linux and Windows, and starts every wrapper in Windows PowerShell |
| `rust` | For the whole workspace on Linux and Windows, with the pinned toolchain: lockfile and dependency check, formatting, Clippy with warnings denied, tests and a release build |
| `ci-ok` | Combines the results; this is the required check |
