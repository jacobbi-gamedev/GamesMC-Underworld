# Progression check

[`scripts/progression.py`](../../scripts/progression.py) (#32) proves from the content files that a player who starts with
nothing can get everything, and prints the shortest path to each tier.

```sh
python scripts/progression.py
```

It reads the content through `scripts/content.py` and the quests through `scripts/generate_quests.py`, so both have to be
valid first. The CI job `content` runs it on Windows and Linux and fails when something is out of reach.

## What a player can reach

The player starts with an empty pack in a world made of the blocks in the `world` list of
[`scripts/progression.json`](../../scripts/progression.json). Those blocks can be used where they stand, but not carried. The
check then adds whatever has become possible, until nothing new appears:

| To get | A player needs |
| --- | --- |
| A block in place | The block in the `world` list, or its item to place, or a recipe at the `anchor` that builds it |
| What a recipe gives | All inputs, and the station: a machine in place, or a tool in the pack. `hand` and `anchor` are always there |
| What a source gives | All of its `needs`, and its mount: in place for `"place": "room"`, else hung on a cut face |
| A cut face | A block of the tag `underforge:rock` in the `world` list. An empty hand can cut it (`cut_bare`), a tool with `cut_ticks` too |
| Power, for recipes at a machine with `energy` | A [power block](../api/content-format.md#power) that makes it and one that holds it, both in place. How long the energy takes to make is not counted |

Two things that need each other are therefore both out of reach, unless one of them has another way.

## What is required

- every item, including the items of blocks
- every block without an item: it has to be in the world or be built at the anchor
- everything that a recipe or source uses, so also a cut face and power
- the item of every quest's `event`, as listed in `EVENTS` in `scripts/generate_quests.py`

A recipe or source may be impossible only because of something that is reported or listed as an exception. One line is
printed for each thing out of reach, with its file, the files that use it, and what is missing:

```text
data/underforge/horizon/item/tang.json: underforge:tang cannot be reached from the start (used by data/underforge/recipe/bar.json): definitions/source/mesh.json needs underforge:hammer
```

**Exceptions.** Something that is meant to be out of reach for now goes into `exceptions` with a reason. It still counts as
missing: whatever needs it is reported too, unless it has its own line. A quest that needs it stays valid, and the report
lists the quest as one that cannot be completed. An exception is an error as soon as the thing can be reached, or
when nothing defines or uses it any more.

## Adding content

| New | What to do here |
| --- | --- |
| Item, recipe, source, tool, machine | Nothing, if it can be reached |
| Block that the world generator places | One line in `world`. A test checks that `mods/underforge/src/start.rs` asks for it |
| Something whose way to get it comes later | One line in `exceptions` |
| Quest event | The event and its item in `EVENTS` |

## Tiers and the shortest path

The [tier](../api/content-format.md#tiers) of a thing follows from recipes and sources. A tier is reached with the first
thing of that tier, so its shortest path is the shortest path to any of them. Blocks of the world do not count.

The cost is **game time**, because the [resource design](../design/resources.md#numbers) states every cost as time. It is the
sum for one player who starts with nothing and does one thing after another: strokes, work, cutting and waiting for
sources. Inputs are paid for each time. A station, tool or hung source is paid once. Each mount costs one cut, or one for
each block of `min_distance`.

The numbers compare paths; they do not predict playing time. The check leaves out walking, work done while a
source fills, several sources at once, `holds`, a full site and loud rock. Each plan gets a thing in one way only, for
example all grit from the same kind of screen. Among such plans the result is exact.

The report is printed and not committed: CI adds it to the summary of each run. A committed copy would change with almost
every content change, and branches that add content side by side would conflict in it.

## What it cannot see

It reads data and does not run the game. Something can be reachable here although the native mod does not support it yet;
[the content format](../api/content-format.md#in-the-game) lists what is missing. It also does not check that each branch
can be finished without the other.
