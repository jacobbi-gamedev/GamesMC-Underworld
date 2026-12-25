# The sounding room

Design for #12. The opening question is where to put the next room. Each wall has a
different rhythm when tapped. The player can listen for a useful seam, cut a narrow
path to it and decide whether to spend scarce fittings on a wider workshop. The
timings below are playtest targets. Nothing unlocks on a timer.

## What every player can reach

The room is a shared, lit cavity nine blocks across and four high. Its floor blocks
are at y=31. Air spans x and z from -4 through 4 and y from 32 through 35. The
ceiling starts at y=36. Leave the central three by three clear above a permanent
floor for arrivals and respawns, with feet at y=32. Protect the floor, headroom,
recessed lights and two work surfaces from digging, placement and area edits.
Keep a clear cross from the landing to the four wall centres. The corners are free
for building. Stairs up and down can start beside any exit.

The west half of the north wall has a ribbed **reed**. Stroke it with an empty hand
to shake loose a curl of fibre. Press fibre in the grooved **heel** beside it to
make a wedge. Both surfaces sit flush with the wall, clear of the north exit.
They need no tool, fuel or previous quest. A completed stroke hands its result to
the acting player only if it fits. The heel checks room for the result before
consuming anything. Neither fixture has a finite pool, so a late arrival can start
after others have emptied the room. Losing everything costs a walk back.

One wedge and a loose face let a player cut a foothold. Set the wedge into the
next face and lever it back out. It is reusable. An exposed cut face can hold a
fibre screen which collects fine grit as the reed vibrates. This gives the first
reason to enlarge the room. Cutting rock itself yields no crafting currency.
Weave the first screen from fibre alone, without grit or a bench. The screen
works in the starting layer, needs no power, and stops when full.
Fibre and collected grit supply replacement screens, portable lights, steps and
braces without needing a deposit. [#15](https://github.com/jacobbi-gamedev/GamesMC-Underworld/issues/15)
sets the quantities and yields in [the resource loop](resources.md). It must include light and a way to return from a
descent before asking for a second layer.

## First two hours

| Target | Player decision and visible result |
| --- | --- |
| 0–10 min | Find the ribbed strip by its raised outline. Make a wedge and tap each exit. A chalk mark repeats the beat as a count of short strokes. Pick a heading and open the first two blocks of standing room. |
| 10–25 min | Hang a screen on the new face. Use its first grit for light and steps, then choose between another screen and a pair of braces. A full screen shows a packed mesh and the word “Full”. |
| 25–45 min | Reach the first pressure seam. Read its warning, try a brace and open a side bay. Put the noisy work there or leave it clear for a stair landing. Take a rubbing of the exposed band to locate the next pocket. |
| 45–70 min | Fit a treadle to drive a square cutting shoe, or knot a curved listening cord that parts the face along its grain. Try either on a marked bay. Hand work remains available. |
| 70–95 min | Follow a slow beat down a stair or a double beat along the wall. Choose a broad screen site or a short return route. Carry a light and leave the way home open. |
| 95–120 min | Secure a second workroom in the folded layer. Run a second screen there, bring a load home and trace a safe route back. A useful endpoint is two producing sites and one expansion aid. Quests suggest the unused branch without locking further digging. |

## Reading the rock

For the prototype, measure distance from the cavity by the largest of the x, y and
z offsets outside its air bounds. Inside an axis range its offset is zero. This
gives the same early layers above, below and to all four sides. The protected
landing is the only floor that stairs must skirt. Layer distances are candidates
for tuning, independent of how fast the player moves.

| Distance | Face and warning | What the player gains |
| --- | --- | --- |
| 1–4, loose leaf | One shallow stroke. No pressure. | A safe place to learn cuts, hang the first screen and turn a stair. |
| 5–12, bowed leaf | Paired grooves on pressure seams. A raised lip marks the loaded side. | A braced opening makes room for a three-wide bench. Rubbings show the direction of the nearest folded pocket. |
| 13–24, folded leaf | Long strokes descend towards a pocket. A hollow double mark signals a wide face. Pressure seams can occur on either approach. | A seeded band gives a screen a second mounting face in the same footprint. Both screens still need collecting. Plain rock beyond remains cuttable. |

Place a pressure seam on each straight horizontal route at distance five. Give
each quadrant a folded pocket at a seeded height and offset within the outer
band, reachable by stairs. A rubbing reads the band without removing it. Show
the heading and rise or fall in text as well as sound. If the nearest band has
been cut away, let a player build two ordinary screens side by side. No required
recipe depends on a finite pocket. Keep the rock, marks and branch silhouettes
consistent with the [visual guide](visual-identity.md).

## One bay, three ways to open it

A bay is a marked three-wide, three-high, one-deep slice of intact rock. Show its
outline and the two anchor points on the approach before cutting. A player can
always cut an ordinary one-wide tunnel around a pressure seam.

- **By hand.** Seat a brace at each anchor and lever out individual blocks. The
  first unbraced attempt raises the lip and displays “Pressure — fit both braces”.
  A second attempt jams only that face. Clear the lip by hand from the approach,
  then brace it or go around. A jam cannot place rock in occupied space, damage
  a building or close an existing path. The anchors stay on the approach.
- **Industry.** Spend fibre and grit on a treadle and cutting shoe. Work the
  treadle to release one horizontal row per stroke in a braced bay. Square lamp
  segments count rows. It costs floor space but leaves both hands free between
  strokes.
- **Magic.** Weave fibre around a grit bead. Trace the two braced anchors in
  sequence to release one vertical strip per completed trace. Round beads count
  strips. This fits tight landings but requires reaching both anchors each time.

Both tools are reusable and require only the common supplies. They can finish a
partly hand-cut bay, skipping air. An obstructed cut names the obstruction and
waits. The reward is the space and accessible faces. No completion event pays
items, so repeating it cannot farm a bonus.

## World and server constraints

Follow [ADR 0008](../decisions/0008-underground-world-generation.md), confirmed
in the game by [#50](https://github.com/jacobbi-gamedev/GamesMC-Underworld/issues/50).
Use the pack preset's ceiling Overworld and native generator without vanilla
stages. Derive rock, lights, fixtures and band positions from the seed and world
coordinates in an engine-independent function. Generate the same blocks across
chunk boundaries regardless of exploration order. Keep the roof solid through
y=66 at generation. For the proposed ceiling preset the search uses height 64,
probes the block at 65 first and tests the space above it. Set the world spawn
over the central floor with `create_spawn_position` and cancel the default search
for the world spawn. Check player arrivals again after excavation near y=64–66.
Use the ADR's join and respawn remedy if the search moves
players outside. Warn on the wrong generator and leave ordinary worlds alone.
If the preset fails the trial, use the ADR's fallback and retest this layout.

Expansion changes saved blocks after generation. The server validates reach,
both anchors, the target layer and actual occupancy on every stroke. Serialize
competing actions on the same face and re-read it before changing anything.
Place a brace and spend its ingredients once in the same inventory and world
commit, or refuse the action. Derive progress from the remaining rock. On
restart, resume only on a fresh player action. An interrupted cut therefore
leaves a visible partial opening without an outstanding item charge.

Start with single-block writes, at most one three-block row or strip per server
tick across queued tools, alternating sites. Pause at unloaded chunks. If tests
justify `edit_blocks`, restrict it to inert rock, check the returned count and
reconcile partial edits before advancing. See the [API limits](../api/horizon-worldgen.md#editing-many-blocks)
on lighting, neighbour updates and paths. Keep the slower route if either client
shows stale blocks.

## In the game

[#26](https://github.com/jacobbi-gamedev/GamesMC-Underworld/issues/26) built the room, the rock and the arrivals.
[`crates/terrain`](../../crates/terrain/src/lib.rs) decides every block, and `start.rs` in the native mod connects it to
the game. The world type is `underforge:underground`: in `server.properties`, `level-type=underforge\:underground`.

Where this page was silent, the simplest choice was taken:

- Loose, bowed and folded leaf and the folded band are blocks without an item. They take 20 s by hand and drop nothing.
  Beyond distance 24 the folded leaf goes on, down to y=-64 and up to y=319.
- **Footing** cannot be broken. It is the landing, the bottom and the top of the world.
- The reed (-3, 33, -5) and the heel (-2, 33, -5) work since #27. What they do is in the
  [content format](../api/content-format.md#in-the-game).
- Four of our lights sit in the ceiling at x and z 2 or -2. The darkest block of the room has light 4.
  Unlit rock keeps a [faint rest of light](visual-identity.md#light), only in the picture.
- While a player joins, the mod keeps the chunks around their place loaded,
  [or the join could stall](../api/horizon-worldgen.md#waiting-for-an-arriving-players-chunks).
- A pocket is a diamond of 75 blocks, three high. Its middle is 16 to 21 blocks out in both x and z and up to 12 above
  the ceiling or below the floor, so one straight stair reaches it. Only the pockets depend on the seed.
- The biome is `minecraft:the_void`, which spawns no mobs. Their drops would be items from outside the resource loop.
- The Nether and the End are the normal ones, as in the trial. Nothing in the rock can build a way there.
- Pressure seams came with #53; see [bays in the game](#bays-in-the-game).

The mod places a player on the landing when they have no saved file in the world, and after a death when they have no
bed, anchor or set spawn point that works. Everyone else stays where the game puts them. Players and explosions cannot
change the landing, its headroom, the lights, the reed or the heel; operators can with commands. If the Overworld
is not ours, the log has a warning and every hook does nothing.

Tried on 2026-12-25 on a dedicated server with clients without a window:

| Tried | Result |
| --- | --- |
| Seed 42 in two new worlds, chunks loaded in a different order | Three boxes with 42,240 positions in all are identical. Seed 7 moves the pocket |
| Cutting by hand up, down and to all four sides | Each block takes 400 to 406 ticks and drops nothing |
| Respawn and a new player with a hole at y=64 to 66, then with a shaft from there to the room | At 0.5, 32, 0.5 each time. Without the two hooks a player respawned in the hole, at y=64 |
| Respawn with a set spawn point, with a bed, and after the bed was removed | At the point, at the bed, on the landing |
| Logging out at 13.5, 40, 1.5 and joining after a server restart | At 13.5, 40, 1.5 |
| TNT under a ceiling light | The rock beside it breaks, the light stays |
| A normal world, seed 42, with the mod and without it | The same start position and an identical box of 32,768 blocks |
| Single player, with a copy of a server world | A new player and a respawn are on the landing; a returning player keeps their place |

Not tried: how it looks and sounds, choosing the world type in the menu, and long play.
[`underground-start.json`](../../tests/game/scenarios/underground-start.json) repeats most of this.

## Bays in the game

[#53](https://github.com/jacobbi-gamedev/GamesMC-Underworld/issues/53) added eight bays: at distance 5 and 13 on each of
the four level ways out. They do not depend on the seed. The two anchors are at y=33 in the side walls of the last block
before the seam. [`crates/expansion`](../../crates/expansion/src/lib.rs) decides every step and `bays.rs` in the native mod
connects it to the game.

| Action | Result |
| --- | --- |
| Break the seam without both braces | The first try raises the lip and warns. The next try of the same player, at least 2 s later, jams the face. No block is added or removed |
| Break a jammed face | Clears the lip. Everything else is refused until then |
| Hold "use" on an anchor for 4 s | Builds a brace from 4 fibre and 4 grit |
| Break a brace | It becomes the anchor again and gives nothing back. When the bay is open, braces and anchors break like other blocks |
| Break the braced seam | One block at a time, without drops |
| Hold "use" on a treadle with a cutting shoe for 4 s | Makes the rock loud, and opens the top row that has rock, of the nearest bay within 6 blocks |
| Touch one brace and then the other with a listening cord | Opens the strip nearest to the first brace, for one beat |
| Hold the cord against plain rock for 4 s | 3 beats, up to 6 |

The treadle time and the 2 s are starting values without a playtest. A treadle needs somebody to hold "use". Each
full stroke makes the rock [loud](resources.md#in-the-game), also without a bay to cut. The cord has only its first ability, Part. The four seconds of holding and the warnings are not saved, so after a
restart every player is warned again.

**One step a tick.** Steps wait in one queue with one place for each player. Each is checked again when its turn comes: the
player's reach, the tool in hand, both anchors, every block of the bay. A step changes at most nine blocks, and only a
warning, a jam or clearing changes more than three. If any part of the bay is not loaded, nothing happens and nothing is
loaded.

**Players' builds.** A row or strip waits if one of its blocks is not rock, or if a block beside it faces away from it, as
things that hang on it do. That can also be a chest or a furnace that only stands there. Explosions leave an unfinished bay
alone.

**Paid once.** The blocks are the whole state of a bay. A price and its block change in the same tick, but the game saves
players and chunks in different files. Each payment therefore has a number that is saved in both. When a player and a bay
are next loaded together, the server compares them: a price without its block comes back, and a brace without its price
becomes an anchor again. A strip without its price stays open and its beat is collected if the player carries a cord;
if not, it was free, with a line in the log. Data of a newer version is refused and stays as it is.

**Older worlds.** Chunks that were generated before #53 keep their plain rock, so their bays are missing. Nothing needs them:
the rock there can be cut as before. A bay that is only partly in new chunks lacks an anchor, counts as plain rock and
asks for no braces.

Tried on 2026-12-25 on a dedicated server with clients without a window, at the east bay at distance 5:

| Tried | Result |
| --- | --- |
| Hand, treadle and cord, each alone | Each opens all nine blocks. The tools were made in the pack; the braces for treadle and cord came from the console |
| Two clients cut, build one brace and trace at the same time | One brace for 4 fibre and 4 grit in all; two different strips, one beat from each cord |
| A server stop, and a kill after a save, with a raised, a jammed, a half cleared and a cleared face | The face is as before. The first try afterwards warns again |
| A kill or a stop while a brace or a row is half done, and after each | Half done: nothing changed, nothing paid. Done: the block stands and is paid once |
| The player's file older than the chunk's, and the other way round, for a brace and for a strip | The unpaid brace is an anchor again; the unpaid strip costs its beat; the lost price comes back once |
| A lost price while the player is 600 blocks away | Nothing happens and the bay stays unloaded. It comes back when the player returns |
| A block in a row, a torch on a strip, TNT at a bay | The cut waits and names it; the torch stays; the bay stays whole |
| A player's ledger and a cord of a newer version | Refused, nothing taken, unchanged |

Not tried: how it looks and sounds, more than two players, the other seven bays beyond their blocks being there, and a bay with
only some of its chunks loaded. The `bay-*.json`
[scenarios](../development/game-tests.md#committed-scenarios) repeat the parts without a restart.

## Implementation and playtests

- [#26](https://github.com/jacobbi-gamedev/GamesMC-Underworld/issues/26) covers
  the room and seeded rock. Test chunk order, all six directions, light, a second
  arrival and respawn after excavation.
- [#27](https://github.com/jacobbi-gamedev/GamesMC-Underworld/issues/27) implements
  the renewable start from #15. Start empty, lose every carried item and repeat.
  Test a full inventory and a second player using the same fixtures.
- [#53](https://github.com/jacobbi-gamedev/GamesMC-Underworld/issues/53) covers
  pressure seams and braced expansion. Test separate hand, industry and magic runs. Race two clients
  for the same anchors, interrupt each cut with a restart, and check that both
  clients see the same space and only the accepted brace costs were spent.
  Record time to first light, first secure bay and second productive site.
