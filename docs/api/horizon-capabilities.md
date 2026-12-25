# Native mod capabilities

Audit of [Horizon ee172b7b26ebc080a62d0914363e5e3c4de68c84](https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/crates/horizon-mod-api/src/lib.rs)
for the [Windows toolchain](../development/horizon-toolchain.md). The mod API
generates and exposes hooks from the vocabulary crate. Links below point to the
declarations, implementations or tests at this exact revision.

**Supported** means the named primitive exists. **Partial** means a specific constraint
requires a workaround or further verification. **Missing** would mean no implementation
was found. This is a source audit, not a claim that a complete pack works.

| Capability | Status | Evidence | Use and limits |
| --- | --- | --- | --- |
| Block and item registration | Supported | [blocks](https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/crates/horizon-mod-vocab/src/hooks/blocks.rs#L4), [items](https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/crates/horizon-mod-vocab/src/hooks/items.rs#L4) | Declare template-backed IDs owned by the mod on both sides. A block can supply its item automatically. |
| Recipes | Supported | [RecipeSerializersRegistrar](https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/crates/horizon-mod-api/src/parts/crafting_recipes.rs#L3) | Register types and serializers. Keep Underforge schema validation separate. |
| Block entities | Supported | [BlockEntitiesRegistrar](https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/crates/horizon-mod-vocab/src/parts/block_entities.rs#L469) | Bind a type and part state to blocks. |
| Server ticks | Supported | [block_entity_tick](https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/crates/horizon-mod-vocab/src/hooks/block_entity_tick.rs#L4) | Mutate block entity data in the callback. Unchanged discards local part edits only. Measure the tick budget in #9. |
| Item access | Supported | [container_slot_backing](https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/crates/horizon-mod-vocab/src/host/items.rs#L412) | Use physical backing identity to deduplicate slots. Exclude ambiguous sources. |
| Power | Supported | [EnergyHandler](https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/crates/horizon-mod-vocab/src/item/energy_capability.rs#L10), [LongEnergyHandler](https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/crates/horizon-mod-vocab/src/item/long_energy_capability.rs#L15) | Use the long handler for large capacities. Respect narrower transfer limits on 32-bit backing. |
| Tank transfers | Supported | [FLUIDS](https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/crates/horizon-mod-vocab/src/block/fluid_capability.rs#L241), [tanks](https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/docs/modding/src/concepts/capabilities/block-fluids.md#L3) | Sided handlers transfer resources in transactions. Use plain fluids with default saved tanks. |
| New fluids | Supported | [FluidsRegistrar](https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/crates/horizon-mod-vocab/src/parts/fluids.rs#L28) | Declare tank-only fluids or world fluids with a block and optional bucket. |
| Independent fluid physics | Partial | [world fluids](https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/docs/modding/src/how-to/content-mods.md#L187) | World fluids use water-based behavior. Keep custom reactions in machines and tanks. Evaluate world simulation changes in #11. |
| Menus | Supported | [player_open_mod_menu](https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/crates/horizon-mod-vocab/src/host/players.rs#L1562), [menu](https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/crates/horizon-mod-vocab/src/host/menus.rs#L53) | Use a declared menu, negotiated client and bounded opening data. Synchronize slots through the host. |
| Screens and controls | Supported | [screen](https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/crates/horizon-mod-vocab/src/hooks/screen.rs#L5), [widgets](https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/crates/horizon-mod-vocab/src/hooks/screen_widgets.rs#L4) | Provide common layout, draw on the client and route widget actions to the server. Prototype the precise layout separately. |
| Client/server messages | Supported | [PayloadsRegistrar](https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/crates/horizon-mod-vocab/src/parts/payloads.rs#L265), [send and queue](https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/crates/horizon-mod-vocab/src/host/payloads.rs#L76) | Register typed payloads. Validate permission, range and request IDs server-side. Queueing alone does not confirm delivery. |
| Saving | Supported | [attachments](https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/crates/horizon-mod-vocab/src/host/mod_state.rs#L18), [codec rules](https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/docs/modding/src/concepts/attachments.md#L3) | Use codecs for persistent player, entity, block entity, chunk or level state. A level is dimension-scoped. |
| Cross-inventory crash recovery | Partial | [abort test](https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/crates/horizon-mod-api/src/parts/registration_fake_host_tests.rs#L21) | An in-memory abort does not prove atomic disk persistence across holders. For #43 use a single managed commit boundary or durable receipts. Refuse unsafe transfers. |
| Custom entities | Partial | [declarations](https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/crates/horizon-mod-vocab/src/parts/entity_types.rs#L162), [level_spawn_entity](https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/crates/horizon-mod-vocab/src/host/levels.rs#L1201) | Spawn supported general or living types explicitly in loaded chunks. The spawn helper excludes thrown entities. Use a living template or managed spawn logic for #18. |
| Dimensions and terrain | Supported | [DimensionsRegistrar](https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/crates/horizon-mod-vocab/src/parts/dimensions.rs#L144), [implementation](https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/crates/horizon-mod-api/src/parts/dimensions.rs#L140) | Native code can register dimensions and chunk generators and replace level generators. #8 covers the generation strategy. |
| Biome features and structures | Supported | [feature types](https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/crates/horizon-mod-vocab/src/parts/features.rs#L60), [structure types](https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/crates/horizon-mod-vocab/src/parts/structures.rs#L57) | Register feature, structure and placement callbacks. Test real placement separately. |
| WASM parity | Partial | [generator boundary](https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/crates/horizon-mod-vocab/src/parts/dimensions.rs#L158), [WASM guide](https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/docs/modding/src/how-to/wasm-mods.md#L126) | WASM can name a supplied generator but cannot register a native chunk generator. Keep custom generator code native. Reassess isolation and build costs in #10. |
| Host unit tests | Supported | [with_mods](https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/crates/horizon-mod-api/src/testing.rs#L6), [FakeHost](https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/crates/horizon-mod-vocab/src/testing.rs#L211) | Enable testing and use FakeHost for host logic. The fake has no real rendering backend. |
| In-world tests | Supported | [register_game_tests](https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/crates/horizon-mod-vocab/src/hooks/register_game_tests.rs#L3), [GameTests](https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/crates/horizon-mod-vocab/src/game_tests.rs#L48) | Register server tests. A pending attempt is not a scripted sequence runner. |
| Unattended end-to-end testing | Partial | [test content flags](https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/docs/modding/src/reference/process-environment.md#L34) | Our own [runner](../development/game-tests.md) covers headless launch, exit status and joining clients on a machine with the game, but not in CI. Use host fixtures for logic. |

## Implications for Underforge

Build machines around server ticks and handler transactions. Keep the network graph,
storage planner and recipe validation engine-independent. Expose read-only previews via
menus and messages, and revalidate every action on the server. Use persistent attachments
for quest progress and magic state with explicit codecs and migration tests. Verify
reconnection and two-player consistency in #35. A running generator, a working quest
screen and item conservation across crashes each need their own integration evidence.

## Reproducing the API checks

In a full Horizon checkout at the pinned revision on Windows, with dependencies cached:

```powershell
cargo +1.99.1-x86_64-pc-windows-msvc test --offline --locked -p horizon-mod-api --lib -j 2
cargo +1.99.1-x86_64-pc-windows-msvc test --offline --locked -p horizon-mod-api --lib -- an_energy_key a_fluid_moves duplicate_and_foreign_structure client_menu_click_refuses
```

On 2026-12-24 the upstream library suite passed 300 tests, with 8 ignored.
All four focused tests passed again. These are upstream fixtures at the pin:

- [Fake tanks](https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/crates/horizon-mod-api/src/parts/registration_fake_host_tests.rs#L21) rolled back a 300-unit transfer, refused mixing and then committed 300 units.
- [Energy registration](https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/crates/horizon-mod-api/src/parts/registration_capability_tests.rs#L325) exposed paired narrow and wide capability keys.
- [Structure registration](https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/crates/horizon-mod-api/src/parts/structures.rs#L15) accepted a valid type and rejected duplicate, foreign and empty names.
- [Menu clicks](https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/crates/horizon-mod-api/src/parts/registration_value_tests.rs#L91) failed as expected without a client backend.

The default local Rust 1.100.1 installation could not find its MSVC standard library.
A sparse checkout also omitted generator input under `tools/layering`. The results above
use the installed 1.99.1 MSVC toolchain and a full checkout. No game, SDK packaging,
dedicated server, WASM execution, persistence fault injection or performance test was run here.
