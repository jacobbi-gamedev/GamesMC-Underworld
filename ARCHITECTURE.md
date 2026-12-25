# Architecture

The [ModCore decision](docs/decisions/0009-modcore-boundaries.md) records the target layout and its trade-offs.

## Current state

The root Cargo workspace holds ModCore, the content tables, resource networks, the machine core, the quest engine and storage logic. There is no
playable mod or engine patch.

| Part | Purpose |
| --- | --- |
| `crates/modcore/` | Validated identifiers and the registry that freezes feature declarations into one catalog |
| `crates/content/` | Static tables of machines, sources, tools, power blocks and world rules, generated from [content files](docs/api/content-format.md), the list of everything they define for the registry, the recipe reader and the arithmetic of sources |
| [Resource networks](crates/networks/README.md) | Connected components and conservative distribution of one resource per graph, and the networks of blocks in a level behind the [power line](docs/design/power.md) |
| [Machine core](crates/machines/README.md) | What a [machine](docs/design/machines.md) does with its slots, power and time, and which machines are awake |
| `crates/terrain/` | The start area: a pure function from seed and position to a block |
| `crates/expansion/` | [Bays under pressure](docs/design/underground-start.md#bays-in-the-game): what each step may change, and a ledger that pays for it once even across a crash |
| `storage/` | Engine-independent stock index and recipe previews ([design](docs/design/storage.md)) |
| `scripts/` | Task tool `uf.py` and its PowerShell wrappers ([ADR 0004](docs/decisions/0004-python-orchestration.md)) |
| `scripts/content.py`, `tests/content/` | Checks content files and generates the tables ([ADR 0011](docs/decisions/0011-content-format.md)) |
| `scripts/progression.py` | Checks that everything [can be reached from the start](docs/development/progression.md) and reports the shortest path to each tier |
| `scripts/game_test.py`, `tests/game/` | Runs [scenarios against a real server with the mods](docs/development/game-tests.md), on a machine that has the game |
| `orchestration/` | Configuration and the seed backlog |
| `tests/orchestration/` | Tests of the task tool |
| `.github/` | CI, pull request checks, review gate, templates |
| `assets/` | Style samples and the [origin record](docs/design/provenance.md) of every asset |
| `docs/` | [Protocol](docs/orchestration/PROTOCOL.md), [decisions](docs/decisions/README.md), [development](docs/development/README.md), [API](docs/api/README.md) |

## Target architecture

One native `underforge` mod contains all first-party features. Arrows below mean
“depends on”. The root Cargo workspace contains the engine-independent crates.

```text
mods/underforge (native adapter, outside workspace)
    -> horizon-mod-api (pinned SDK)
    -> crates/modcore
    -> crates/content
          -> crates/modcore (same dependency)
          -> storage, crates/networks, crates/machines, crates/quests, crates/terrain, crates/expansion
```

- **ModCore** validates shared definitions and defines command and state contracts.
  Logic crates and ModCore are independent leaves. Test them without a game install.
- **Content** composes industry, magic and other features in one registration pass.
  Share immutable definitions and keep mutable state scoped to its server and owner.
- **The native adapter** alone implements Horizon hooks. Translate host handles to values,
  validate requests on the server, commit results and synchronize client views.
  Custom terrain registration requires native code at the audited revision.

For 1.0 disable parallel region ticks. On a logic error, leave the world unchanged,
stop the affected machine or network and log once.

Stage the ModCore and storage sources as modules of one native
crate with only the SDK dependency (#54). Check native loading (#16), host fixtures (#55) and compatibility
(#21) separately from workspace CI. See [ADR 0009](docs/decisions/0009-modcore-boundaries.md)
for the build and [ADR 0007](docs/decisions/0007-pack-distribution.md) for distribution.

## Horizon capabilities

See the [native API audit](docs/api/horizon-capabilities.md) at the [pinned build](docs/development/horizon-toolchain.md).

### Facts, from public documentation

| Fact | Source |
| --- | --- |
| Horizon is an unofficial Rust reimplementation of Minecraft: Java Edition 26.4.1 and needs the user's own legal copy | [playhorizon.dev](https://playhorizon.dev/), [repository](https://github.com/horizon-rust/horizon) |
| Its licence is LGPL-3.0-or-later, with older MIT parts | [repository](https://github.com/horizon-rust/horizon) |
| Mods are `.hmod` zip files with a `horizon-mod.toml` manifest | [manifest](https://playhorizon.dev/docs/mod-manifest) |
| There are three kinds: content (data only), native (Rust source) and WASM (sandboxed) | [make a mod](https://playhorizon.dev/docs/make-a-mod) |
| Native mods are compiled by the launcher on the player's machine, are not sandboxed, and are experimental | [mod code](https://playhorizon.dev/docs/mod-code) |
| Native mods are pinned to an exact Horizon build, with no compatibility promise | [stability](https://playhorizon.dev/docs/api/stability) |
| Native and WASM mods share the `horizon-mod-api` crate and implement `mod_api::Hooks` | [mod code](https://playhorizon.dev/docs/mod-code) |
| Rust 1.95 or newer is needed; the tool is `cargo horizon-mod new\|check\|build\|fits` | [make a mod](https://playhorizon.dev/docs/make-a-mod) |
| Unit tests use the `testing` feature with `FakeHost`. In-world tests have a separate registration hook. | [test a mod](https://playhorizon.dev/docs/test-a-mod), [audit](docs/api/horizon-capabilities.md) |

### Source findings

The pinned API includes native generators, structures, mod fluids and in-world test registration.
Engine-independent tests still need client and server trials. See the audit for restrictions on
entity spawning, fluid behavior, WASM callbacks and durable transfers.

### Unknown

| Question | Backlog task that answers it |
| --- | --- |
| Which licence covers original work? | Owner decision under [ADR 0005](docs/decisions/0005-licensing.md) |

## Risks

| Risk | Effect | Response |
| --- | --- | --- |
| Native API changes with any Horizon build | Mods stop compiling | Pin one build; keep bindings thin; check packages with `fits` on a schedule |
| World fluids use water-based simulation | Custom movement may require engine work | Keep reactions in machines and test placement and flow separately |
| Engine patches | Lasting maintenance and licence duties | Prefer upstream; record the cost of each patch in an ADR |
| Native mods are unsandboxed code | Players must trust us fully | Keep source public and builds traceable; compare with WASM in the ADR |
| Players compile native mods | Slow or failed installation | Test on clean machines; weigh it when choosing distribution |
| Game tests cannot run in CI, because game files are private | Regressions in the native mod found late | Keep logic tests independent, and run the [scripted scenarios](docs/development/game-tests.md) by hand after changes to the native mod |
| Many ticking machines and large networks | Poor server performance | Measure before designing; benchmark the logic crates |
