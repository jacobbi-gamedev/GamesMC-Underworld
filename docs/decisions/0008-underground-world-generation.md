# 0008: Generate the underground as the Overworld of our own world preset

- Status: Accepted
- Date: 2026-12-24
- Task: #8, trial in #50

## Context

The game starts in a small space deep underground, surrounded by rock. We need full control of the terrain, a safe start,
the same result for the same seed, and support for dedicated servers.

[Horizon's world generation](../api/horizon-worldgen.md) allows this in several ways at revision `ee172b7`. Only native
mods can generate terrain from code. A probe mod with this design ran in the game on 2026-12-25, on a dedicated server and
in single player ([results](../api/horizon-worldgen.md#trial-in-the-game)). The trial confirmed the design and added point 7.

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
7. The mod sets the position itself in the join and respawn hooks for a player without a spawn point of their own. The
   ceiling and world spawn are enough only until somebody digs near y=64 above the room.

## What the trial decided

The first row happened, and part of the third once a hole was dug above the room, so the decision stands with point 7.
The page above lists what was not tested. The table was written before the trial.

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
- The game shows its warning about experimental settings when a player creates this world.
- Players must choose the world type, and server owners must set `level-type` before the first start.
- Worlds depend on the mod: the docs say they do not open without it. Changing the generator later leaves seams between
  old and new chunks.
- Reconsider if Horizon changes its generator API, or if the design for the start area needs vanilla structures or caves.


