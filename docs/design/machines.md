# Machines

Design for #31. One framework runs every machine that has slots and uses power. A new machine is a set of files, and at
most one function in Rust. **Names and numbers are untested starting values.**

## The first machine

The **beater** is a treadle that the beat works. It makes [lights](resources.md#recipes) from fibre and grit while the
player does something else.

| | By hand | At the beater |
| --- | --- | --- |
| Price of a light | `fibre 1`, `grit 1` | the same |
| Time | 2 s, with the window open | 10 s, alone |
| Beats | none | 400, all that one [catch](power.md) makes in that time |

It is made in hand from `treadle 1`, `shoe 1`, `tie 2`, `fibre 8` and `grit 8`, in tier 3. It needs a line with a coil,
because a catch works only for a coil.

**Decision: it does not ask for `bar`.** The [power design](power.md#recipes) wants machines to need `bar`, so that power
does not skip the second layer. Nothing in the game gives tang yet, so such a machine could not be built. The beater
costs the whole set of industry tools of tier 1 instead, and it gives nothing that hands cannot make, at the same
price. It saves attention, not material, so nobody gets ahead with it. Machines that make something new must wait for
`bar`, and once `bar` exists, the beater should ask for one too. Forging `bar` at the beater then takes one recipe file.
The [second machines](second-machines.md) plan both.

## Rules

- **Ingredients stay in their slots until the piece is done.** Then they go and the product appears, together. So a machine
  that stops, unloads or breaks holds nothing that could be lost.
- **Each tick of work costs exactly `per_tick`.** A machine fetches power only while it can work, up to `capacity`.
- **A recipe is chosen by what lies in the input slots**: all of its kinds and no other. Counts above the need are fine.
  Items with data of their own, such as a name, are never used.
- **Missing power or a full output is a pause.** The piece waits as it is.
- **Taking an ingredient out ends the piece**, and so does a recipe that changed or went away after a restart or `/reload`.
  That loses time and beats, never an item.
- **Breaking** drops what is in the slots. The item keeps the beats, as a coil does. The unfinished piece ends.
- **Data of a newer version stays as it is.** The machine rests, and its item carries the data along.

## Sides

The definition gives each side one job. The front is the side towards the player who places it, and left and right are
as that player sees them.

| Side | What happens there |
| --- | --- |
| `input` | Hoppers and other automation put in. Only what a recipe takes together with what is there, and one kind never fills two slots, so a mixed supply cannot block a machine |
| `output` | They take out products, never ingredients |
| `energy` | A tie, catch or coil there gives power from its line |
| `none` | Nothing. The window still opens |

The beater takes in at the top, gives out below, and gets power behind and at both sides. A machine is not part of a line
and does not connect two. Players turn a machine by how they place it. Sides that a player changes on a placed machine are
not planned: in Horizon the faces of a container belong to the block, not to the single machine.

## Window

The window is laid out from the numbers of slots. It shows the slots, progress, beats, pictures of what can be made, and a
strip that says what the machine does and why. Pointing at a picture lists what it takes. All players at one machine
see the same slots, and the game decides who gets an item.

## How it works

[`crates/machines`](../../crates/machines/README.md) decides everything and knows nothing about the game.
`mods/underforge/src/machinery.rs` moves items, saves, and fetches power. `machine_ui.rs` draws.

- **A machine at rest costs nothing in a tick.** No block entity ticks. A machine is looked at once when it loads, when
  something changes in its slots, and when recipes are read again. Only one that works, or waits for power, is looked
  at again, every 20 ticks. One that waits for power only asks whether its line has any.
- **All or nothing.** Beats, items and progress of one look are saved in one transaction. If that fails, nothing happened, the
  log says so once, and the machine rests until something changes.
- **Time in unloaded chunks does not count.** Progress is saved with every look, so a machine goes on where it was.
- **Order.** On a line that gives too little, machines are served by position, not in turn.

`/underforge machines`, for operators, shows for each level how many machines are loaded, how many are awake, and how
many of those wait for power.

## Add a machine

1. Write `definitions/machine/<name>.json` with slots, energy and sides. The [content format](../api/content-format.md#machine)
   describes the fields.
2. Add the block with a horizontal `facing`, its menu, look, name and loot table. Copy those of `beater`.
3. Add recipes: one for the machine, and one for each product with the machine as `station`.
4. Run `python scripts/content.py generate`.

If it needs a rule of its own, write one function, add it to `BEHAVIOURS` in `machinery.rs` and in `scripts/content.py`,
and name it in the definition. It gets the place and the ticks that passed, and returns how many count as work. No
shipped machine needs one.

[`tests/content/second_machine/`](../../tests/content/second_machine) is a machine made this way, with other slots and
sides. It never ships. A test shows that only the generated table changes in Rust, and
[`second-machine.json`](../../tests/game/scenarios/second-machine.json) works it in the game.

## In the game

Two scenarios run on a real server. [`machine-at-work.json`](../../tests/game/scenarios/machine-at-work.json) checks running
dry, an unload and a restart in the middle of the work, a full output, hoppers, sides and a newer version.
[`machine-and-players.json`](../../tests/game/scenarios/machine-and-players.json) checks making and placing a beater, two
players who take the same product, and breaking a machine at work.

## Known limits

- Machines with `slots` but without `energy`, which a player would work, are not built yet.
- After a crash, chunks can be as old as their last save, each on its own. What moved between a machine and a coil or
  hopper in another chunk can then be there twice or not at all. A normal stop saves everything.
- A change made by `/data` does not wake a machine that rests.
- Making something at a machine does not advance a quest that counts what a player makes.
- A machine reacts within a second, not at once.
