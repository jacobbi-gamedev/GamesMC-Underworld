# Development

See the [pre-release trial](pre-release.md) for a clean install from a draft and the first quest.

## Repository layout

| Path | Contents |
| --- | --- |
| `scripts/` | Task tool `uf.py` and its wrappers |
| `orchestration/` | Tool configuration and seed backlog |
| `tests/orchestration/` | Tests of the task tool |
| `.github/` | Workflows and templates |
| `crates/modcore/` | ModCore: validated identifiers and the shared definition registry |
| `crates/content/` | Content tables, with the generated file `src/generated.rs` |
| `scripts/content.py`, `tests/content/` | [Content](../api/content-format.md) check and generator, and its tests |
| `scripts/progression.py` | [Reachability check](progression.md) and the shortest path to each tier |
| `scripts/game_test.py`, `tests/game/` | [Runner for tests in the real game](game-tests.md), its scenarios and its own tests |
| `scripts/content_art.py` | Draws the textures of our blocks and items |
| `crates/terrain/` | The [start area](../design/underground-start.md) as a function from seed and position to a block |
| `crates/networks/` | [Resource graphs, balancing and conservation](../../crates/networks/README.md) |
| `crates/machines/` | [Machine core](../../crates/machines/README.md) |
| `storage/` | [Storage index and crafting previews](../../storage/README.md) |
| `crates/quests/` | [Quest definitions, validation and player saves](../../crates/quests/README.md) |
| `mods/bench-block-entities/` | [Benchmark mod for block entities](../api/block-entity-cost.md), development only |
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

## Content files

After changing anything under `mods/underforge/data/` or `mods/underforge/definitions/`:

```sh
python scripts/content.py generate
```

It checks [every rule](../api/content-format.md#validation-rules), lists all errors, and writes
`crates/content/src/generated.rs` if there are none. Commit that file. After a merge conflict in it, generate it again.
`check` only checks; `generate --check` also fails if the file is out of date, as in CI. Quests have their own tool and are
skipped here. Then run `python scripts/progression.py`: it fails if something [cannot be reached from the start](progression.md).
Test the tools with:

```sh
python -m unittest discover -s tests/content
```

Without `rustc` and `rustfmt` this skips the tests that compile generated tables, and says so.

## Taking a task

Follow [CONTRIBUTING.md](../../CONTRIBUTING.md) and the [protocol](../orchestration/PROTOCOL.md).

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

See [running a mod in the game](running-in-game.md) for the steps that work today, and
[testing the running game](game-tests.md) for the scripted check to run after a change to the native mod.

## Planned game integration

### Package CI and compatibility

Install the [pinned Horizon CLI](horizon-toolchain.md) and add the
`wasm32-unknown-unknown` target for the selected Rust toolchain.
From the repository root, run `python scripts/check_mods.py check` to check
every project in `mods/` in separate disposable directories. Run
`python scripts/check_mods.py fits` to compare each to the current Nightly.
Both commands need access to the published SDK. They do not launch the game.
Update the CLI revision in `.github/actions/horizon/action.yml` with the SDK.

The required CI result includes the Linux package job. The
[invalid benchmark id on draft PR #78](https://github.com/jacobbi-gamedev/GamesMC-Underworld/actions/runs/51706810665)
failed the package job and therefore `ci-ok`. The daily check at 06:37 UTC
reports a confirmed incompatibility by creating, updating or reopening one
bot issue with a link to the run. Only the reporting job can write issues.
Close the issue after a successful retest. Unknown results and download
failures fail the workflow without claiming a compatibility regression.
Run `python -m unittest discover -s tests/mods` for offline tests.

See [staging the native package](native-staging.md) for the source layout and offline checks.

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
| `content` | On Linux and Windows: tests of the content rules, the content check, and whether the generated tables are up to date |
| `game-runner` | On Linux and Windows: tests of the game test runner with a stand-in for the game. The real game never runs in CI, because its files are private |
| `rust` | For the whole workspace on Linux and Windows, with the pinned toolchain: lockfile and dependency check, formatting, Clippy with warnings denied, tests, a release build, and compiling generated sample content |
| `ci-ok` | Combines the results; this is the required check |
