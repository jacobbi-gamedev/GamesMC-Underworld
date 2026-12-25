# The first power line

Design for #28. The [resource loop](resources.md) left the powered tier open. This page fills in the first step: one block
that makes power, one that carries it, one that keeps it. **Names and numbers are untested starting values.** Power is
counted in whole **beats**, after the reed's beat that runs through all rock.

| Block | What it does | Number |
| --- | --- | --- |
| **Catch** | Hangs on a wall and catches the beat | 2 beats a tick, 40 a second |
| **Tie** | Joins its six neighbours. Holds nothing | |
| **Coil** | Keeps beats | 24,000, which one catch fills in ten minutes |

The numbers live in `definitions/power/`; the [content format](../api/content-format.md#power) describes the fields. No
code names these blocks.

## Rules

- **Touching is joining.** Catches, ties and coils join every neighbour on all six sides. What is joined is a *line*.
- **Coils on a line share evenly**, in proportion to what they can hold. When a line is cut, each coil keeps what it has.
- **A catch keeps nothing.** It works only while its line has a coil with room, and makes only what fits. Time that it
  spends at rest or unloaded is not made up for later, unlike a [source](resources.md#machines-may-be-idle).
- **A site carries two.** The rule for sources holds here too, with `site_radius` and `site_full` from the world rules:
  more than two catches close together share what two would make, rounded down for each. Catches without a coil on their
  line do not count.
- **A broken coil keeps its contents.** They go with the item and come back when it is placed, as placed things
  [return their contents](resources.md#recipes). This also holds for explosions. Empty coils stack; filled ones only
  with equal ones.
- **An empty hand reads a block.** A coil shows its own contents, a tie those of the line, a catch its rate or why it
  rests. There is no screen yet.
- **[Machines](machines.md) use it.** One that touches a line with its power side takes beats from the coils.

A catch needs a wall, like a screen, but the game does not check that the wall is rock.

## Fluid lines

Craft a pump, pipe and tank by hand from fibre and grit. Choose the blue drop for dew or the
amber bars for brine. Mount the pump on a wall and connect a tank directly or through matching
pipes. Use an empty hand to read the pump rate, pipe total or tank contents. The wall is a
renewable source. There is no intake from a tank or a world liquid block.

Each pump makes up to 20 drops per second. Each tank holds 1,000 drops. The same site limit as
for catches applies separately to each fluid. Full lines stop. Time offline adds nothing.
Each medium has a separate grid per dimension. Pipes and pumps hold nothing. A wrong pipe
splits a line even when full tanks touch it. Repairing the line redistributes only its own stock.

Tank data records version 1, the amount and a fluid marker matching the tank entity type
(`underforge:dew_tank` or `underforge:brine_tank`). A new empty tank needs no fields.
Filled tanks carry these fields on their dropped item. Missing or mismatched markers on
saved amounts exclude the tank from transfers. Existing power stores keep their original format.

In an offscreen single-player trial on the pinned SDK, two adjacent lines held 40 + 40 dew
and 140 + 0 brine with a dew pipe in the brine line. Replacing it with a brine pipe gave
70 + 70 brine. Both totals survived a full restart and breaking and placing a filled dew
tank in Survival. The dedicated server [scenario](../development/game-tests.md) is a separate check.

## Recipes

| Output | Tier | Inputs | Where | Hand |
| --- | --- | --- | --- | --- |
| `tie 4` | 3 | `fibre 2`, `grit 2` | in hand | 4 |
| `catch 1` | 3 | `fibre 8`, `grit 16` | in hand | 10 |
| `coil 1` | 3 | `fibre 12`, `grit 24` | in hand | 16 |

The resource design lets industry rely on `bar`, but does not demand it, and asks that a first tier needs no lull. `bar`
is not in the game yet. So the first line is made from fibre and grit. A catch, a coil and four ties take 42 grit,
which one rough screen gathers in 42 minutes. A line on its own gives no advantage. **Machines should need `bar`**, so that
power does not let players skip the second layer. Once `bar` exists, these recipes can ask for it too. The first machine
[does without it](machines.md#the-first-machine), and gives nothing that hands cannot make.

## How it works

[`networks::grid`](../../crates/networks/README.md#networks-of-blocks) finds lines and decides when they need work. It
knows nothing about the game. `mods/underforge/src/power.rs` tells it what changed and reads and writes the coils.

- **The blocks are the truth.** Only a coil saves anything: a version and its amount. Lines are worked out again from the
  blocks after every load, so a saved copy can never disagree with the world.
- **Only loaded blocks count.** The game keeps chunks in memory for a few chunks around a loaded one, and a line
  works through those too. A chunk that leaves memory takes its coils out of the line with what they hold. The rest goes
  on. When the chunk returns, the line joins and shares again.
- **Work only on change.** A line shares once when something in it changes. Only a line with a catch and with room is
  visited again, every 20 ticks. A full line, or one without a catch, costs nothing.
- **Each level by itself.** The game changes block entities only in the level it works on, so the lines of a level are
  settled at the start of that level's tick.
- **All or nothing.** The amounts of one line are saved in one transaction. If that fails, the line keeps what it had, the
  log says so once, and the line rests until one of its blocks changes.
- **Unknown data stays.** A coil whose data has another version is left out of its line and never written. Its item
  carries the data along unchanged.

`/underforge power`, for operators, shows for each level how many lines have a coil, how many run, and how much work was
done since the server started.

## In the game

[`power-line.json`](../../tests/game/scenarios/power-line.json) checks this on a real server: making, sharing, cutting,
unloading at rest and at work, a restart, moving a full coil, a coil of a newer version, a line in the Nether, and making
the three blocks. By hand, a coil kept its contents in an explosion, and three crowded catches made 26 beats each every
20 ticks. A save that fails, and random building, breaking, unloading and restarting, are only covered by the tests of
the crate.

## Known limits

- After a crash, chunks can be as old as their last save, each on its own. A line across chunks can then have gained or
  lost what moved between two saves. A normal stop saves everything. The base game's containers behave the same.
- `/setblock ... destroy` gives a coil without its contents, because the game does not ask for them there.
- Changing a coil's data by command, or replacing a coil by another with `/setblock`, does not wake a line that rests.
- The item does not show how full it is.
