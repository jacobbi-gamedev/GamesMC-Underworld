# Architecture

This document separates what exists from what is only proposed. The binding decision on crates and boundaries belongs to the backlog task **"Decide ModCore's architecture and crate layout"**, which will record it as an [ADR](docs/decisions/README.md) and update this file.

## Current state

The storage index and planner are standalone Rust logic. There is no playable mod or engine patch.

| Part | Purpose |
| --- | --- |
| `storage/` | Engine-independent stock index and recipe previews ([design](docs/design/storage.md)). Integration into the future workspace remains open. |
| `scripts/` | Task tool `uf.py` and its PowerShell wrappers ([ADR 0004](docs/decisions/0004-python-orchestration.md)) |
| `orchestration/` | Configuration and the seed backlog |
| `tests/orchestration/` | Tests of the task tool |
| `.github/` | CI, pull request checks, review gate, templates |
| `assets/` | Style samples and the [origin record](docs/design/provenance.md) of every asset |
| `docs/` | [Protocol](docs/orchestration/PROTOCOL.md), [decisions](docs/decisions/README.md), [development](docs/development/README.md), [API](docs/api/README.md) |

## Proposed target

> **PROPOSED, not decided and not built.** The capability audit may change any of this.

```text
content data (blocks, items, machines, recipes, quests)
                      |
content mods (industry, storage, magic, creatures, ...)
                      |
ModCore (registration, content loading, saving, messages, UI helpers)
        |                               |
logic crates                    Horizon bindings
(networks, storage planner,     (horizon-mod-api, Hooks)
 quests)                                |
                                Horizon, with extensions only
                                where the audit shows a gap
```

- **Logic crates** hold energy, fluid and item networks, the storage index and crafting planner, and the quest engine. They do not depend on Horizon, so they can be tested and benchmarked without the game and are shielded from engine changes.
- **Horizon bindings** are the only code that touches Horizon's API. When a new build breaks something, the repair should stay here.
- **ModCore** joins the two and gives content mods one stable interface.
- **Content mods** add features on top of ModCore. How several mods share ModCore is an open question for the ADR.
- **Data-driven content** reuses Horizon's content-mod formats where they fit and extends them only where they do not.

Dependencies point downwards only. A logic crate never depends on ModCore or on Horizon.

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
| Do custom dimensions and terrain work in the game? Source says yes, with terrain code in native mods only ([evidence](docs/api/horizon-worldgen.md)) | "Try the underground world generator in the game and on a server" |
| What can WASM mods not do that native mods can? | "Map the native mod API to Underforge's needs", then the ModCore ADR |
| How many ticking block entities can Horizon sustain? | "Measure the cost of ticking many block entities" |
| What does the LGPL mean for our mods, engine patches and pack? | "Record licensing constraints for code, mods and distribution" |

## Risks

| Risk | Effect | Response |
| --- | --- | --- |
| Native API changes with any Horizon build | Mods stop compiling | Pin one build; keep bindings thin; check packages with `fits` on a schedule |
| Our world generator fails in the game or on a server | The underground world needs another approach | Run the trial, then use the fallback in [ADR 0008](docs/decisions/0008-underground-world-generation.md) |
| World fluids use water-based simulation | Custom movement may require engine work | Keep reactions in machines and test placement and flow separately |
| Engine patches | Lasting maintenance and licence duties | Prefer upstream; record the cost of each patch in an ADR |
| Native mods are unsandboxed code | Players must trust us fully | Keep source public and builds traceable; compare with WASM in the ADR |
| Players compile native mods | Slow or failed installation | Test on clean machines; weigh it when choosing distribution |
| Unattended game tests unverified | Regressions found late | Keep logic tests independent and verify scripted server runs in #25 |
| Many ticking machines and large networks | Poor server performance | Measure before designing; benchmark the logic crates |
