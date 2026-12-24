# 0009: Build one native mod around engine-independent ModCore

- Status: Accepted
- Date: 2026-12-24
- Task: #10

## Context

The [API audit](../api/horizon-capabilities.md) found registration hooks, attachments,
transactions, menus and typed payloads at [the SDK pin](../development/horizon-toolchain.md)
`ee172b7b26ebc080a62d0914363e5e3c4de68c84`. The [world generation audit](../api/horizon-worldgen.md)
found that WASM can select an existing generator but cannot register the terrain
callback proposed in [ADR 0008](0008-underground-world-generation.md). Its game trial
is still pending. The [storage planner](../../storage/src/lib.rs) already runs without
Horizon. The rest of the layout below is a target.

## Decision

Ship one both-side native source mod, `underforge`. Industry, magic, quests and other
first-party features are linked into that mod. They share one ModCore dependency,
one mod namespace and one registration pass per host. A content contributor adds a
module and data to the same build. There is no independently installed ModCore
runtime or promise of a binary interface for outside mods.

### Source layout and dependency direction

Each row names the Underforge crates it may import directly. Add each crate when its
first behavior lands. Do not create empty packages for later milestones.

| Source | Responsibility | May depend on |
| --- | --- | --- |
| `storage/` (`underforge-storage`) | Existing index, recipe planning and quotes | No other Underforge crate |
| `crates/networks/`, `crates/quests/`, `crates/terrain/` | Resource graph, quest evaluation, deterministic seed-to-block function | No other Underforge crate |
| `crates/modcore/` (`underforge-modcore`) | Validated IDs, registration, definition lookup, versioned state and command contracts | No other Underforge crate |
| `crates/content/` (`underforge-content`) | Compose feature modules, translate definitions to algorithms, coordinate server rules and produce views | ModCore and the logic crates above |
| `mods/underforge/` (native entry point) | Implement `mod_api::Hooks`, adapt host capabilities, persistence, packets and rendering | Content, ModCore and the pinned `horizon-mod-api` |

Keep the Cargo workspace at the repository root. Start #13 with `storage/` in place and
`crates/modcore/`, one committed root lockfile and a pinned Rust toolchain. Move storage's
tests and benchmark checks into workspace CI without losing Windows or Linux coverage.
Add the other pure crates as workspace members when needed. Exclude the native entry
point from workspace resolution so ordinary builds and tests require no SDK. The first
smoke mod can call ModCore directly before the content crate exists.

Only the entry point imports Horizon. Convert short-lived handles to owned values at
the callback boundary. Convert stable names to local keys there or in the content
module that owns the mapping. Persist stable names, never process-local indices.
An engine callback asks content for a result and applies it through the current host.
The pure crates cannot retain a host, call back into the adapter or depend on a game
checkout. Keep engine-specific serialization and UI drawing in the adapter.

### Sharing and state

1. At startup, gather feature declarations in deterministic order into one ModCore
   registry. Validate namespace ownership, duplicate IDs and references across features
   before installation. Reject conflicting definitions with both origins. Freeze the
   resulting catalog for matching registration on client and server.
2. Share only immutable definitions across worlds. Scope mutable state to its owning
   server, level, player or block entity. Never use a process-global active world.
   Keep the terrain callback pure even on worker threads.
3. Clients send bounded intent and display results. The server checks identity,
   permissions, reachability, request replay and current inventory before applying a
   command. A queued payload is not an acknowledgement. Commit first, then report the
   authoritative result. Keep previews free of mutations.
4. Use versioned attachment codecs. Reject unknown versions without overwriting data.
   Test migrations across save, reload and reconnect. Host transaction rollback alone
   cannot prove crash safety across holders. For [storage](../design/storage.md), require
   one durable commit boundary or idempotent transfers with durable receipts in #43.
5. A panic in a [native hook][errors] can stop the game. Pure operations that can
   fail return `Result`. Validate and plan before committing. On failure the adapter
   leaves the world unchanged, suspends the affected machine or network and logs
   the reason once per incident.
6. A network can span regions. For 1.0 require serial level ticks and document in
   server setup that [parallel region ticking][hosting] must remain disabled.
   Revisit after testing cross-region synchronization and transaction ordering.

### Packaging and verification

The [native package layout][package] requires a flat root with `horizon-mod.toml`,
`Cargo.toml` and `src/lib.rs`. In #54 build a fresh staging directory outside the workspace.
Ship one crate with only the SDK dependency from the pinned native template.
Even [local crates][local] select the launcher's [Cargo route][route] and require
the larger `engine` download instead of `api` on each cold install. Keep runtime
logic on the standard library and workspace dependencies only.

Stage reachable first-party sources once each as modules such as `src/modcore/mod.rs`.
Use thin workspace crate roots to declare and re-export the same modules for tests
and benchmarks. Inside a module use relative imports for siblings and parent items
(migrate storage's `crate::Key` to `super::Key` in its direct children). For a
cross-crate import like `crate::modcore`, the content workspace root aliases the
dependency as `modcore` and the staged root declares that module directly.
Compile both layouts in CI to catch visibility and path differences.

Check staged sources against the workspace inputs. Reject duplicates, links and
escaping paths. Omit workspace wrappers, local manifests, the workspace lockfile,
development targets, build scripts, custom features, toolchain files, compiled
output, game files and SDK copies. The launcher selects the native compiler.

Run pure tests without Horizon and check the dependency graph in CI. Exercise the
adapter with `FakeHost` in #55 and test a real load in #16. Validate the staged package
and monitor compatibility in #21. Verify matching client and server IDs and versions
and actual reconnect behavior in #35. A successful workspace build establishes none
of the native packaging or in-game results.

## Alternatives

- **WASM only** gives sandboxing but cannot provide our proposed terrain generator.
  Revisit if the generator becomes data-only or the host gains the required callbacks.
- **Several native mods sharing a library mod** would allow independent updates but
  introduce separate manifests, dependency versions and registration lifetimes.
  Reconsider when features need independent installation. Require an integration
  test for shared registration and state ownership before splitting.
- **A native generator plus WASM gameplay** narrows the privileged code but still
  needs native consent and adds a cross-package protocol. Revisit if isolating a
  feature justifies that extra compatibility and testing burden.

## Consequences

The whole pack updates together. A change to one feature rebuilds the native mod.
Players and operators must trust all linked code and use the exact SDK for the
supported build. Follow the review, signing and rollback policy in
[ADR 0007](0007-pack-distribution.md). The owner's licence decision remains separate.
A new Horizon pin requires adapter and packaging tests, even when pure logic is unchanged.

[package]: https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/docs/modding/src/how-to/native-mods/02-the-package.md
[errors]: https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/docs/modding/src/concepts/registration-and-diagnostics.md
[hosting]: https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/docs/hosting.md
[route]: https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/launcher/src/native_mods/prebuilt.rs
[local]: https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/docs/modding/src/how-to/native-mods/01-the-mods-crate.md#local-crates
