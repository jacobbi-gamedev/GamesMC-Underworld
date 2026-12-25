# Dimensions, terrain and structures in Horizon

What Horizon mods can do for world generation, examined on 2026-12-24 at the
[pinned revision](../development/horizon-toolchain.md) `ee172b7b26ebc080a62d0914363e5e3c4de68c84`.
[ADR 0008](../decisions/0008-underground-world-generation.md) says what we do with it.

> Most answers come from reading Horizon's source. Our own case, an underground Overworld from a native generator, also
> [ran in the game](#trial-in-the-game) on 2026-12-25. See [How sure we are](#how-sure-we-are).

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
the generator's rules. Once players dig near y=64 close to the spawn, the search does choose those spaces instead
([seen in the trial](#trial-in-the-game)).
Separate hooks can change the position of each [join][join] and [respawn][respawn].

### Waiting for an arriving player's chunks

A server places a joining player in the Overworld only when [the 7 x 7 chunks around their place][area] are all loaded
at the same moment. Each tick it asks only for [the chunks still missing][pump], and [unloads][unloaded] what is more
than three chunks from all of those. So finished chunks on one side are dropped while the other side is made, then asked
for again. The join ends when the last ones happen to arrive together.

With quick chunks this is hardly noticed. Ours take about 16 ms each, and joins could take minutes or never end
([#88](https://github.com/jacobbi-gamedev/GamesMC-Underworld/issues/88)). A returning player waits in the same way. Our
mod therefore holds the 7 x 7 chunks with a ticket from [`player_load_from_file`][load-hook], which runs just before the
wait, for five minutes. See [Slow joins](../development/game-tests.md#slow-joins) for the measurements.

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
| Run in the game | The mod above, on a dedicated server and in single player: see below |
| Not tested | Every WASM and content-mod answer, run-time levels, structures, how a ceiling world looks, Linux, and what is listed at the end of the trial |

## Trial in the game

[#50](https://github.com/jacobbi-gamedev/gamesmc-underworld/issues/50), on 2026-12-25: `uf_probe` with the SDK's prebuilt
game for the pinned revision, Minecraft 26.4.1, Windows 11, Core i7-10750H. The server ran in offline mode on the same
machine. The clients had no window, except that the menu test used a hidden one.

| Check | Dedicated server | Single player |
| --- | --- | --- |
| Choosing the preset | `level-type=uf_probe\:deep` works | Listed under World Type. After "Create New World" the game asks a Yes/No question first, because the settings count as experimental |
| First player, second new player, respawn after `kill` | All at 7.5, 1, 7.5, in the start room. The rescue hooks never had to act | The same. The second new player opened the same save under another name |
| Room and edits after a restart | Kept | Kept |
| A second client sees an edit without reconnecting | Yes, for `edit_blocks` on four chunks, both ways, and for a single block write | Not tested; developer single player refuses guests |
| Far chunks | Solid stone at 1000, -30 and 70, 1000 | Solid stone where checked |
| Same seed, second world | Three boxes of 4,096 blocks were identical (floor, middle, roof) | Not compared |
| Mobs in the lit room | None in 12,295 ticks with the player inside, and none there after 12,206 more with the player about 40 blocks away | Not tested |
| Mobs in dark rooms | 88 within 424 ticks of opening 64 dark rooms, among them zombies, skeletons and creepers | Not tested |
| Normal world with the mod installed | Grass and normal spawn; `/uf_probe room` refuses | Default world type starts on the surface |

`edit_blocks` changed exactly the expected number of blocks each time; repeating an edit reported 0. Times on the server:

| Chunks | Blocks | `edit_blocks`, two edits | Loading the chunks first |
| ---: | ---: | --- | --- |
| 1 | 2,048 | 0.61 ms, 0.06 ms | 56 ms, 0.4 ms |
| 4 | 8,192 | 0.12 ms, 0.14 ms | 47 ms, 83 ms |
| 16 | 32,768 | 0.43 ms, 0.61 ms | 169 ms, 334 ms |
| 64 | 131,072 | 1.88 ms, 1.85 ms | 51 ms, 49 ms |

These times exclude lighting, sending and saving. **Loading or generating chunks is the expensive part**, not the edit.

**One failure.** The ceiling alone does not keep respawns in the room once players dig above it:

- With a 5 x 3 x 5 hole at y=64 to 66 above the room, respawn went to 7.5, 64, 7.5: into the hole.
- With the shaft opened down to the room's roof, respawn went to 8.5, 7, 5.5: on top of the room.

So our mod must set the position itself in the join and respawn hooks when a player has no spawn point of their own.
It does so since #26, and [the same holes no longer matter](../design/underground-start.md#in-the-game).

**Not tested:** more than two players, a mistyped `level-type`, long play,
a windowed game and Linux. Ten minutes were simulated with `tick sprint`.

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
[area]: https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/crates/horizon-client/src/game/world/initial_spawn.rs#L505
[pump]: https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/crates/horizon-client/src/game/administration/commands/pregen.rs#L242
[unloaded]: https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/crates/horizon-client-render/src/streaming.rs#L5427
[load-hook]: https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/crates/horizon-mod-vocab/src/hooks/player_load_from_file.rs#L21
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
