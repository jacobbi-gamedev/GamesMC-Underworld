# 0008: Generate the underground as the Overworld of our own world preset

- Status: Proposed
- Date: 2026-12-24
- Task: #8

## Context

The game starts in a small space deep underground, surrounded by rock. We need full control of the terrain, a safe start,
the same result for the same seed, and support for dedicated servers.

[Horizon's world generation](../api/horizon-worldgen.md) allows this in several ways at revision `ee172b7`. Only native
mods can generate terrain from code. That page is based on reading source; a probe mod with this design compiles but
**has not been run in the game**. This record stays Proposed until the trial in [#50](https://github.com/jacobbi-gamedev/gamesmc-underworld/issues/50) is done.

## Decision

1. A native mod registers a small chunk generator that makes solid rock, a sealed start room and seeded deposits, with no
   vanilla stages.
2. The generator is a thin adapter over an engine-independent function from seed and chunk position to blocks. That
   function has its own tests.
3. The mod ships a world preset. Its `minecraft:overworld` level uses the generator and our own dimension type, which has
   a ceiling.
4. The start room lies below y=64 with solid rock above it. `create_spawn_position` sets the world spawn to its floor.
5. Space gained later comes from block changes: digging, single block writes, and `edit_blocks` with a budget per tick.
   The generator never depends on progress.
6. ModCore warns clearly when a world's Overworld does not use our generator, because a mistyped `level-type` silently
   gives a normal world.

## What the trial decides

Each check runs in single player and on a dedicated server.

| Result | Consequence |
| --- | --- |
| The preset can be chosen, players start and respawn in the room, the room and edits survive a restart, far chunks are solid and repeatable, and normal worlds are unchanged | Confirmed: set this record to Accepted |
| The preset cannot be chosen, or does not work on a server | Overturned: use the fallback |
| Players land on the roof or in rock | Try the join and respawn hooks. If they fix it, keep the decision and record the change; if not, use the fallback |
| The generator does not run on a dedicated server | Overturned, and the fallback fails too: use the data-only option |
| `edit_blocks` is too slow or shows wrong light or blocks to clients | The decision stands; expansion uses smaller edits or single block writes |

**Fallback:** a separate underground dimension made with `register_dimension` and the same generator. The join and respawn
hooks send players there. Point 2 keeps this change small.

## Alternatives

- **Separate dimension first**: works without choosing a preset. But the world spawn stays in the Overworld, so every join
  and respawn must be redirected, and a reachable normal Overworld would end scarcity.
- **Replace the generator of the normal Overworld**: needs no choice by the player, but changes new chunks of every world
  opened with the mod, and that level normally has no ceiling.
- **Data only** (noise settings or flat rock layers in a preset): needs no native code, so it is the choice if
  [ModCore](../../ARCHITECTURE.md) becomes WASM-only. It gives less control, and the start room needs a structure or block
  edits.
- **One runtime level per team**: the default limit is 64 open levels. Reconsider it only if the design needs private
  worlds.

## Consequences

- Normal worlds are not affected, and spawn and respawn stay in one main level.
- World generation depends on native code pinned to one Horizon build.
- Players must choose the world type, and server owners must set `level-type` before the first start.
- Worlds depend on the mod: the docs say they do not open without it. Changing the generator later leaves seams between
  old and new chunks.
- Reconsider if Horizon changes its generator API, or if the design for the start area needs vanilla structures or caves.


