# Dimensions, terrain and structures in Horizon

What Horizon mods can do for world generation, examined on 2026-12-24 at the
[pinned revision](../development/horizon-toolchain.md) `ee172b7b26ebc080a62d0914363e5e3c4de68c84`.
[ADR 0008](../decisions/0008-underground-world-generation.md) says what we do with it.

> **Nothing here has been run in the game.** The answers come from reading Horizon's source. See
> [How sure we are](#how-sure-we-are).

## Answers

| Can it add... | Native mod | WASM mod | Content mod |
| --- | --- | --- | --- |
| Custom dimensions | **Yes** ([API][dim-api], [host][dim-host]) | **Yes** ([API][dim-wasm], [binding check][coverage]) | **Yes**, as files in its own namespace ([loader][content-dim]) |
| Terrain from code | **Yes**, a chunk generator ([API][gen-api], [host][pick]) | **No**, registering one panics ([refusal][gen-wasm]) | **No** |
| Terrain from data (noise settings, world presets) | **Yes**, through its content files | **Yes**, through its content files | **Yes**, except its own material rules ([list][content-gen], [docs][content-docs]) |
| Structures from code | **Yes** ([API][struct-api], [host][struct-host]) | **Partly**: types and pieces ([list][workers]), but no placement types ([refusal][place-wasm]) | **No** |
| Structures from data | **Yes**, through its content files | **Yes**, through its content files | **Yes** ([list][content-gen]) |
| Biome feature types from code | **Yes** | **No** ([refusal][feature-wasm]) | **No**; it can add features as data |

A WASM or content mod can still use a generator that an installed native mod registered, by naming it.

## Limits that matter to us

### Generators

- A generator [gets no access to the game][no-host]. It runs on worker threads, keeps no mutable state and must always
  return the same blocks for the same level, seed and chunk. Space that depends on player progress has to come from block
  edits instead.
- Vanilla surface, caves, structures and features are [off by default][stages]. Turning any on
  [requires noise settings][no-noise]. Structures then start at the height of those noise settings, not of our terrain.
- A level's height range must be [a multiple of 16 between -2032 and 2031][height].
- The docs say that a world saved with a mod's terrain [does not open without the mod][not-open].
- [`replace_level_generator`][replace] puts our generator on the normal Overworld. It affects new chunks of **every** world
  opened with the mod and keeps that level's other settings.

### World presets

- A content file can add a preset. The docs say it is listed under "World Type" only if the `world_preset/normal` tag
  names it.
- A new dedicated world takes its preset from [`level-type`][level-type]. An unknown name only [logs a warning][fallback]
  and creates a normal world.

### Player spawn under a roof

Setting the world spawn does not by itself decide where a new player stands. The game
[searches the columns around it][search]:

- **Without a ceiling** in the dimension type, each column is searched [from its top][column]. In a solid world this
  should put players on the roof.
- **With a ceiling**, the search [starts at y=64][ceiling]. Solid rock there gives a position inside rock, which is
  refused. When every column is refused, the game uses the suggested position, [moved up to free space if blocked and then
  down to the floor][fixup].

So a start room below y=64, under solid rock, should work with a ceiling and a position set in the
[`create_spawn_position`][spawn-hook] hook. That hook runs before any chunk is tested, so the position must follow from
the generator's rules. Once players dig near y=64 close to the spawn, the search may choose those spaces instead.
Separate hooks can change the position of each [join][join] and [respawn][respawn].

### Editing many blocks

[`edit_blocks`][edit-api] writes vertical runs of blocks:

- only in [the level being ticked][edit-level], on the server;
- unloaded chunks are skipped without an error, so load them first and check the returned count;
- [no neighbour updates, and mobs' paths are not recalculated][edit-runs]; each changed chunk is lit again and sent
  whole;
- it limits [filters to 65,536, but not runs or blocks][edit-cap], so we need our own budget per tick.

### Levels opened while the server runs

A code mod can open and close levels at run time, up to 64 at once by default. They may be flat, empty or use a mod's
generator, [but not noise][runtime].

### Dedicated servers

The code that installs dimensions, generators and structures is shared with the server. Native mods need a
[server export][export] made on the same operating system and architecture. Horizon's own end-to-end script tests a native
mod's dimensions [only in single player][e2e], so a native generator on a dedicated server is a gap we must test.

## How sure we are

| Evidence | What it covers |
| --- | --- |
| Read in source | Everything above, except where it says "the docs say". The native and WASM server installation steps, and that native and WASM packages can carry content files, also come from the docs |
| Compiled | A small native mod, `uf_probe`, with its own chunk generator, a world preset with a ceiling dimension type, spawn hooks, an `edit_blocks` command and a ticking block entity. It built into a DLL on Windows against the published SDK for this revision, with Rust 1.99.1 GNU. Its 7 tests passed; they cover only its geometry functions |
| Not tested | Any behaviour in a game or on a server. This includes loading the mod, its preset and dimension type, spawning, lighting, saving, the speed of large edits, how a ceiling world looks, and every WASM and content-mod answer |

The trial needs the owner's own Minecraft 26.4.1 files. [#50](https://github.com/jacobbi-gamedev/gamesmc-underworld/issues/50) tracks it.

[dim-api]: https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/crates/horizon-mod-vocab/src/parts/dimensions.rs#L62
[gen-api]: https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/crates/horizon-mod-vocab/src/parts/dimensions.rs#L73
[replace]: https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/crates/horizon-mod-vocab/src/parts/dimensions.rs#L84
[dim-wasm]: https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/crates/horizon-mod-vocab/src/parts/dimensions.rs#L146
[gen-wasm]: https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/crates/horizon-mod-vocab/src/parts/dimensions.rs#L161
[dim-host]: https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/crates/horizon-client/src/game.rs#L12784
[coverage]: https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/crates/horizon-mod-api-gen/src/wire/mod.rs#L586
[workers]: https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/crates/horizon-mod-api-gen/src/wire/mod.rs#L219
[content-dim]: https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/crates/horizon-client/src/mod_content.rs#L3085
[content-gen]: https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/crates/horizon-client/src/mod_content.rs#L3020
[content-docs]: https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/docs/modding/src/how-to/content-mods.md#L1472
[not-open]: https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/docs/modding/src/how-to/content-mods.md#L1487
[no-host]: https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/crates/horizon-mod-vocab/src/world/chunk_generator.rs#L8
[stages]: https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/crates/horizon-mod-vocab/src/world/chunk_generator.rs#L97
[no-noise]: https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/crates/horizon-world/src/worldgen/generator/mod_terrain.rs#L357
[pick]: https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/crates/horizon-client/src/game/world/world_loading.rs#L1208
[struct-api]: https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/crates/horizon-mod-vocab/src/parts/structures.rs#L31
[struct-host]: https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/crates/horizon-client/src/game/modding/native_structure_types.rs#L236
[place-wasm]: https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/crates/horizon-mod-vocab/src/parts/structures.rs#L91
[feature-wasm]: https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/crates/horizon-mod-vocab/src/parts/features.rs#L58
[level-type]: https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/crates/horizon-client/src/game/interface/dedicated/mod.rs#L2065
[fallback]: https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/crates/horizon-client/src/game/interface/dedicated/mod.rs#L2109
[height]: https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/crates/horizon-world/src/worldgen/overrides.rs#L208
[spawn-hook]: https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/crates/horizon-client/src/game/world/initial_spawn.rs#L206
[column]: https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/crates/horizon-client/src/world_spawn.rs#L30
[ceiling]: https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/crates/horizon-client/src/game/world/initial_spawn.rs#L145
[search]: https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/crates/horizon-client/src/game/world/initial_spawn.rs#L400
[fixup]: https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/crates/horizon-gameplay/src/initial_spawn.rs#L15
[edit-api]: https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/crates/horizon-mod-vocab/src/host/world_edit.rs#L35
[edit-level]: https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/crates/horizon-client/src/game/modding/native_world_edit.rs#L104
[edit-runs]: https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/crates/horizon-client-render/src/block_edit.rs#L51
[edit-cap]: https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/crates/horizon-client/src/game/blocks/block_edits.rs#L412
[runtime]: https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/crates/horizon-client/src/game/world/runtime_levels.rs#L672
[export]: https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/docs/modding/src/how-to/native-mods/12-standalone-server-export.md
[e2e]: https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/tools/mod_dimensions_e2e.py#L12
[join]: https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/crates/horizon-mod-vocab/src/hooks/player_spawn_location.rs#L17
[respawn]: https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/crates/horizon-mod-vocab/src/hooks/player_respawned.rs#L22
