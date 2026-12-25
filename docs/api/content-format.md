# Content data format

Format 1, for #14. How blocks, items, machines, recipes, sources and tools are written as data. The reasons are in
[ADR 0011](../decisions/0011-content-format.md). Values come from [the resource loop](../design/resources.md); if the
two disagree, that page wins.

**Status.** [`scripts/content.py`](../../scripts/content.py) checks V1 to V17 and generates the Rust tables, but not for
quests, which have their own tool. It cannot check what only the game knows: whether a vanilla id, component, model or
texture exists, or, for V7, what the adapter registers. For a Horizon file it checks all field names, but only the values
described here.

At startup the mod puts the ids of all blocks, items, machines, sources and tools into one registry, and names and leaves
out what it cannot use. [In the game](#in-the-game) says what the files do so far. Rock blocks without an item make
up the [start area](../design/underground-start.md#in-the-game). Other Horizon behaviour below was read
from source at [the pinned revision](../development/horizon-toolchain.md) and has not been run in the game.

## Where files live

Paths are relative to `mods/underforge/`. The file name is the id: `item/nap.json` defines `underforge:nap`.

| Path | Content | Whose format | In the package |
| --- | --- | --- | --- |
| `data/underforge/horizon/block/`, `item/`, `menu/` | [Blocks](#block), [items](#item), slot layouts | Horizon | Yes, unchanged |
| `data/underforge/recipe/` | [Recipes](#recipe) | Horizon's folder, our recipe type | Yes, unchanged |
| `data/underforge/loot_table/blocks/`, `data/*/tags/`, `assets/underforge/` | Drops, tags, models, textures, names | Horizon | Yes, unchanged |
| `definitions/machine/`, `source/`, `tool/`, `power/` | [Machines](#machine), [sources](#source), [tools](#tool), [power blocks](#power) | Ours | As generated Rust |
| `definitions/rules.json` | [World rules](#world-rules) | Ours | As generated Rust |
| `definitions/quest/` | [Quest conditions, prerequisites and rewards](../../crates/quests/README.md) | Ours | As generated Rust |

Our folders are outside `data/` because Horizon [refuses the mod's content][folders] when `data/<id>/horizon/` holds a
folder it does not know, and because machines must be known [before any file can be read][phases].

## Common rules

These apply to our formats: recipes and everything in `definitions/`.

- UTF-8 JSON, one object per file. No comments, repeated keys, `null` or unknown fields.
- `format` is required and is `1`.
- **Ids** match `underforge:[a-z][a-z0-9_]*`, at most 64 characters after the colon. This is stricter than
  [Horizon's rule][ids]. References are always written in full. A shipped id is never renamed or reused.
- **Reserved names.** The part after the colon must not be a Windows device name: `con`, `prn`, `aux`, `nul`, `com0` to
  `com9` or `lpt0` to `lpt9`. Windows can refuse such a file even with an ending, as in `con.json`. The check compares
  against this list, so it gives the same answer on every system. `console` and `com10` are fine.
- **Generated Rust holds ids only as string literals**, never as names of constants, variants, functions or modules. So a
  Rust keyword such as `type` is a valid id. The same goes for `site` and `behaviour`.
- **Numbers are integers.** `2.0` is an error. Fractions are written as `{ "num": 1, "den": 2 }`.
- **Time is in ticks**, 20 to a second of game time. The resource tables use seconds, so multiply by 20.
- **Stacks** are `{ "id": "...", "count": 3 }`, as in Horizon's results. `count` is 1–99, default 1, and never more than
  the item's stack size. A recipe made at the [`anchor`](#recipe) gives a block without an item, so it has no stack size:
  its `count` must be 1.
- Fields without a default are required.

## Block

Horizon's own format. A block copies a vanilla template and changes what differs. It gets an item of the same id unless
`item` is `false`.

`data/underforge/horizon/block/light.json`:

```json
{
  "template": "minecraft:stone",
  "properties": {
    "hardness": 0.5,
    "light": 12,
    "requires_tool": false,
    "occludes": false
  },
  "shapes": { "default": [[0.375, 0, 0.375, 0.625, 0.5, 0.625]] }
}
```

These are the fields we expect to use. The [guide][blocks] lists them all.

| Field | Type | Limits | Default | Meaning |
| --- | --- | --- | --- | --- |
| `template` | id | vanilla block | required | Behaviour and anything not set here |
| `properties.hardness` | number | 0 or more, or -1 | template | Time to break; -1 is unbreakable |
| `properties.light` | integer | 0–15 | template | Light given off (`light_level`) |
| `properties.requires_tool` | boolean | | template | Drops only with the right tool |
| `properties.occludes` | boolean | | template | `false` for anything that is not a full cube |
| `shapes` | table of boxes | finite, min ≤ max | template | Outline, and collision unless `collision_shapes` is set |
| `item` | boolean | | `true` | `false` for room fixtures and braces, which nobody carries |
| `menu` | id | a file in `menu/` | none | Screen opened by a click; it also gives the block its slots |
| `components` | object | known components | template | Changes to the block's item, such as its stack size |

A block also needs `assets/underforge/blockstates/<name>.json` and its models and textures, a name in `lang/en_us.json`,
and, if it has an item, `items/<name>.json` and a loot table that returns the block. In a loot table, 26.4 calls a condition
`"condition": { "type": ... }`. With the older `conditions` list the block dropped nothing and the log said nothing, so the
check refuses it. We add no fields: Horizon
[refuses unknown ones][deny], and one bad block or item file stops [all of the mod's content][refused] from loading.

## Item

Horizon's own format.

`data/underforge/horizon/item/nap.json`:

```json
{
  "template": "minecraft:stick",
  "max_stack_size": 64,
  "components": {
    "minecraft:food": { "nutrition": 4, "saturation": 2.0 },
    "minecraft:consumable": {}
  }
}
```

| Field | Type | Limits | Default | Meaning |
| --- | --- | --- | --- | --- |
| `template` | id | vanilla item | required | Components to start from. Use `minecraft:stick` for a plain item |
| `max_stack_size` | integer | 1–99 | template | Stack size. **We require it**, so that counts can be checked without the game |
| `rarity` | word | `common` to `epic` | template | Name colour |
| `components` | object | known components | none | Sets a component; `"!<id>": {}` removes one |
| `crafting_remainder` | id | vanilla or ours | none | Left in a vanilla crafting grid. Our recipes ignore it |
| `block` | id | vanilla or ours | none | Block this item places |

An item needs `assets/underforge/items/<name>.json`, its model and texture, and a name. `nutrition` and `saturation` are
the two parts of `nap_food`.

## Recipe

A Horizon recipe file with our own type. All Underforge recipes use it, including those made in hand: a vanilla
shapeless recipe holds [1 to 9 single items][nine], and a rough screen takes 16 fibre. They are made in
[our own window](#in-the-game).

`data/underforge/recipe/close_mesh.json`:

```json
{
  "type": "underforge:work",
  "format": 1,
  "station": "underforge:bench",
  "tier": 2,
  "inputs": [
    { "id": "underforge:fibre", "count": 6 },
    { "id": "underforge:grit", "count": 6 },
    { "id": "underforge:nap", "count": 2 }
  ],
  "result": { "id": "underforge:close_mesh", "count": 1 },
  "time": 200
}
```

| Field | Type | Limits | Default | Meaning |
| --- | --- | --- | --- | --- |
| `type` | id | `underforge:work` | required | Horizon's field: the serializer that reads the file |
| `format` | integer | 1 | required | Version of this layout |
| `station` | `"hand"`, `"anchor"` or id | a machine or tool | required | Where it is made. `anchor` builds the result in place |
| `tier` | integer | 0–3 | required | Tier in the resource design |
| `inputs` | list of stacks | 1–9, each id once | required | Taken together, or not at all |
| `result` | stack | `count` 1 for `anchor` | required | The only product. No chances or by-products |
| `time` | integer | 1–72000 | required | Ticks of work ("Hand" in the design) |

Inputs are exact ids of our own items. Tags and vanilla items are left out because the
[storage planner](../design/storage.md#patterns-and-planning) needs exact items, and because the loop check then sees every
way to make something. The recipe type has the same id as its serializer. They are [separate registries][kinds], and the
adapter registers both.

## Machine

Ours. A machine is a block where recipes are worked; its id is the block's id. Recipes name the machine, not the other
way round, so adding a recipe never changes this file.

`definitions/machine/bench.json`:

```json
{ "format": 1 }
```

`data/underforge/horizon/block/bench.json`, Horizon's format:

```json
{
  "template": "minecraft:stone",
  "properties": { "hardness": 1, "requires_tool": false, "occludes": false }
}
```

With `"slots": { "input": 3, "output": 1 }` the block also needs a `menu`, a file of Horizon's in
`data/underforge/horizon/menu/`. Input slots come first:

```json
{ "slots": 4, "inputs": [0, 1, 2], "results": [3] }
```

| Field | Type | Limits | Default | Meaning |
| --- | --- | --- | --- | --- |
| `format` | integer | 1 | required | |
| `place` | word | `"room"` | none | A fixture of the start room, such as the heel. Always there |
| `slots.input`, `slots.output` | integer | 1–9, 1–9 | no slots | Without `slots`, work takes from and gives to the acting player, as at the heel and the bench |
| `energy.capacity` | integer | 20–2147483647 | none | Buffer. Without `energy` a player does the work |
| `energy.per_tick` | integer | 1–`capacity` / 20 | with `energy` | Used in each tick of work. Power comes every 20 ticks, so the buffer must last that long |
| `sides` | object | see below | all `"none"` | What pipes, hoppers and power lines reach |
| `behaviour` | name | registered in Rust | none | The one function a machine may add. There are [none yet](../design/machines.md#add-a-machine) |

`sides` maps `front`, `back`, `left`, `right`, `top` and `bottom` to `"input"`, `"output"`, `"energy"` or `"none"`. Left
and right are as seen by somebody who looks at the front, and the block's `facing` turns them all. `energy` and `sides` need
`slots`, and `energy` needs a side for it.

A machine with energy looks like this, the [beater](../design/machines.md):

```json
{
  "format": 1,
  "slots": { "input": 2, "output": 1 },
  "energy": { "capacity": 400, "per_tick": 2 },
  "sides": { "back": "energy", "left": "energy", "right": "energy", "top": "input", "bottom": "output" }
}
```

Its block needs a template with a horizontal `facing`, such as `minecraft:white_glazed_terracotta`. Its menu has the
id of the machine and `"data_slots": 4`, for the numbers in the window.

## Source

Ours, for #27. A source makes items over time, or on a stroke.

`definitions/source/screen.json`:

```json
{
  "format": 1,
  "mount": "underforge:screen",
  "gives": { "id": "underforge:grit", "count": 1 },
  "work": "timed",
  "period": 600,
  "holds": 16,
  "site": "screen",
  "loud_period": { "num": 1, "den": 2 }
}
```

`definitions/source/mesh_loud.json`, one of two sources on the same block:

```json
{
  "format": 1,
  "mount": "underforge:close_mesh",
  "gives": { "id": "underforge:tang", "count": 1 },
  "work": "timed",
  "period": 1200,
  "holds": 8,
  "site": "screen",
  "hum": "loud",
  "min_distance": 5,
  "needs": ["underforge:treadle"]
}
```

`definitions/source/reed.json`:

```json
{
  "format": 1,
  "mount": "underforge:reed",
  "place": "room",
  "gives": { "id": "underforge:fibre", "count": 1 },
  "work": "stroke",
  "period": 60
}
```

| Field | Type | Limits | Default | Meaning |
| --- | --- | --- | --- | --- |
| `format` | integer | 1 | required | |
| `mount` | id | a block | required | The block that works as this source |
| `place` | word | `"face"`, `"room"` | `"face"` | On any cut face, or fixed in the start room |
| `gives` | stack | | required | Product of one period |
| `work` | word | `"timed"`, `"stroke"` | required | By itself, or by a player with an empty hand |
| `period` | integer | 1–1728000 | required | Ticks for one product |
| `holds` | integer | 1–1024 | with `timed` | Items kept before it stops. Not allowed with `stroke` |
| `site` | name | `[a-z][a-z0-9_]*` | with `timed` | Sources with the same name share a site. Not allowed with `stroke` |
| `hum` | word | `"any"`, `"loud"`, `"still"` | `"any"` | Rock in which it works. `"any"` means both loud and still |
| `loud_period` | fraction | parts 1–100 | 1/1 | Multiplies `period` in loud rock |
| `min_distance` | integer | 0–1024 | 0 | Least distance from the start room |
| `needs` | list of ids | our items, each once | `[]` | What a player must also have to use it. Only the reachability check reads this |

## Tool

Ours. A tool is an item with a use in the world; its id is the item's id. Tools do not wear out, so there is no field for
it.

`definitions/tool/wedge.json`:

```json
{ "format": 1, "cut_ticks": 80 }
```

`definitions/tool/shoe.json`, driven by a block:

```json
{ "format": 1, "bay": { "line": "row", "block": "underforge:treadle", "ticks": 80 } }
```

`definitions/tool/cord.json`, which gathers beats and spends them:

```json
{
  "format": 1,
  "bay": { "line": "strip", "beats": 1 },
  "charge": { "ticks": 80, "gain": 3, "holds": 6 }
}
```

| Field | Type | Limits | Default | Meaning |
| --- | --- | --- | --- | --- |
| `format` | integer | 1 | required | |
| `cut_ticks` | integer | 1–72000 | none | Time to cut one block. Without it the tool is only a `station`, like a cord without the other fields |
| `bay.line` | word | `"row"`, `"strip"` | with `bay` | Opens a [braced bay](../design/underground-start.md#one-bay-three-ways-to-open-it) by rows or by strips |
| `bay.block` | id | a block | none | The block that drives the tool. Without it the player touches both braces with the tool |
| `bay.ticks` | integer | 1–72000 | with `block` | Work at the block for one line. Not allowed without `block` |
| `bay.beats` | integer | 0–`charge.holds` | 0 | Beats that one line costs. Needs `charge` |
| `charge.ticks` | integer | 1–72000 | with `charge` | Time held against rock for one gain |
| `charge.gain` | integer | 1–`holds` | with `charge` | Beats gained |
| `charge.holds` | integer | 1–64 | with `charge` | Most beats that the tool keeps |

## Power

Ours, for #28 and #30. A block in a [power or fluid network](../design/power.md). Its id is the block's id.
For example, a dew tank uses `{ "format": 1, "medium": "dew", "work": "hold", "capacity": 1000 }`.

`definitions/power/catch.json`:

```json
{ "format": 1, "work": "make", "per_tick": 2 }
```

`definitions/power/tie.json`:

```json
{ "format": 1, "work": "carry" }
```

`definitions/power/coil.json`:

```json
{ "format": 1, "work": "hold", "capacity": 24000 }
```

| Field | Type | Limits | Default | Meaning |
| --- | --- | --- | --- | --- |
| `format` | integer | 1 | required | |
| `medium` | word | `"power"`, `"dew"`, `"brine"` | `"power"` | Only neighbours with the same medium join |
| `work` | word | `"make"`, `"carry"`, `"hold"` | required | Producer, relay or store |
| `per_tick` | integer | 1–1000000 | with `make` | Units made in a tick at a site that is not crowded. Not allowed with other work |
| `capacity` | integer | 1–2147483647 | with `hold` | Units it can hold. Not allowed with other work |

## World rules

`definitions/rules.json`, a single file:

```json
{
  "format": 1,
  "cut_bare": 400,
  "site_radius": 4,
  "site_full": 2,
  "hum_radius": 8,
  "hum_time": 2400,
  "bay_reach": 6
}
```

All fields are required. Distances are 1–64 blocks, times 1–72000 ticks and `site_full` 1–16. The meanings are in the
[design table](../design/resources.md#fixtures-and-rules). Its other rows live with what they describe: `cut_wedge` in the
wedge, `loud_screen` and `loud_bed` in the sources, `nap_food` in the item and `light_level` in the block.

## In the game

The first chain works since #27: the reed gives fibre, the heel makes a wedge, the wedge cuts rock, a rough screen on the
cut face gives grit, and grit makes a light and the better screen. The code reads the tables and names no block or item,
except the tag below, so a new source, recipe or tool of these kinds needs only data.

| Data | What it does |
| --- | --- |
| Source with `stroke` | Hold "use" on the block with an empty hand. A pause of more than 10 ticks starts again |
| Source with `timed` | Use the block to take what fits in the pack. It never ticks: the server saves the amount, the time it was counted, the unfinished ticks and the size of the site, and works out the rest. It also saves until when the rock is loud |
| Recipe at `"hand"` | Use any of the ingredients, unless it can be eaten. A window shows all hand recipes |
| Recipe at a machine without `slots` | Use the machine. The window shows its recipes. Without any, a message says so |
| Machine with `slots` and `energy` | Works [by itself](../design/machines.md) on what is in its slots, with power from a line |
| Tool with `cut_ticks` | In the main hand, cuts any block in the tag `underforge:rock` in that time, whatever its hardness. Effects such as haste still count |
| Recipe at the `"anchor"` for `underforge:brace` | Hold "use" on an anchor of a [bay](../design/underground-start.md#bays-in-the-game), with an empty hand or an ingredient |
| Tool with `bay` and `block` | Hold "use" on the block with the tool. It cuts the nearest bay within `bay_reach` and, with or without a bay, makes the rock within `hum_radius` loud for `hum_time` |
| Tool with `bay` and no `block` | Use it on one brace of a bay and then on the other |
| Tool with `charge` | Hold "use" on rock with it. The item keeps its beats in `minecraft:custom_data`, with a version |

A click in the window starts the work, and a shift-click repeats it. Ingredients stay in the pack until the time is up;
then they are taken and the result is given together, or neither. Closing the window or walking away loses only the time.

A source drops its contents when it is broken. One saved by a newer version is left as it is: it cannot be used, and a
player cannot break it. Commands and other causes still can, and then its contents are lost, with a line in the log.

**Not done yet.** Machines with `slots` but without `energy`; recipes at the `anchor` for anything but the brace; a source with `"hum": "loud"`,
which gives nothing yet; `min_distance`; `cut_bare`; a visible sign on a full source, which only says so
when used. Screens and beds hang on walls only, because their template is a ladder.

**What the world must provide.** The blocks `underforge:reed` and `underforge:heel`, which stand in the
[start room](../design/underground-start.md#in-the-game), and rock with sturdy faces in the tag `underforge:rock`: the four
leaf and band blocks. Bare hands take `cut_bare` because of that rock's hardness, 4 with a required tool, and not because
of the rule.

## Tiers

Only recipes state a tier. The rest follows: an item has the lowest tier of its recipes and sources; a source has the
highest tier among its mount and `needs`; fixtures of the start room have tier 0. A tier's name is the language key
`tier.underforge.<number>`.

## Rounding

- An amount of items is never rounded.
- A source with `n` mounts at its site needs `period × n / site_full` ticks, where `n` counts as at least `site_full`. In
  loud rock, multiply by `num / den` as well, and divide only once, at the end. Rule V12 makes both whole numbers for
  every `n`.
- When the rate changes partway, convert the unfinished part to the new period and round down. The player may lose less
  than a tick, never gain one.
- That conversion is `elapsed × new_period / old_period`. Count finished items first, so `elapsed` is below `old_period`.
  **Multiply in `u128`**, divide, then convert back to `u64` with a checked conversion. In `u64` the product can overflow:
  a site may hold up to 129³ = 2,146,689 mounts at `site_radius` 64, so with `loud_period` 100 one period can reach about
  3.7 × 10¹⁴ ticks. Periods themselves fit in `u64`; the product of two such periods, about 1.4 × 10²⁹, fits in `u128`.
- `crates/content/tests/loader.rs` tests this with a large site: `period` 1,728,000, `site_full` 1 and 10,000 mounts give 17,280,000,000 ticks.
  With 17,279,999,999 of them elapsed, one more mount makes the period 17,281,728,000 and the progress 17,281,727,998. The
  product is about 2.99 × 10²⁰, above the `u64` limit of 1.84 × 10¹⁹.

## Validation rules

`tests/content` has at least one passing and one failing test for each rule. The files in `tests/content/recipes/` go through
both the Python check and the game's reader, which must agree. "CI" is the check on the repository. "Game" is what can
still happen at run time, for example through a server's data pack.

| Rule | Error when | CI | Game |
| --- | --- | --- | --- |
| V1 | A file is not one JSON object in UTF-8, or repeats a key | yes | Horizon, but not repeated keys |
| V2 | `format` is missing or not supported; the message gives both numbers | yes | yes |
| V3 | A field is unknown, missing, of the wrong type, out of range or not an integer | yes | yes |
| V4 | An id breaks the id rule or uses a reserved name, or a file name does not make a valid id | yes | yes |
| V5 | An id is defined twice: two items (a block's own item counts), or a machine and a tool. Or a power block is also a machine or the mount of a source | yes | yes, but not for a power block |
| V6 | A reference does not exist: item, block, menu, station, behaviour. A machine or power block needs its block, a tool its item | yes | yes |
| V7 | `type` is not `underforge:work`, or the adapter does not register that serializer and recipe type | yes | Horizon |
| V8 | A `count` is larger than the item's stack size. A block's item counts as 64 unless its components say otherwise. For an `anchor` result only this applies: `count` is not 1 | yes | yes |
| V9 | A result is not an item. For `anchor` it must be a block with `"item": false` | yes | yes |
| V10 | Recipes form a circle. Draw an arrow from each input to the result; any circle is an error, including a recipe that uses its own result | yes | no |
| V11 | Two recipes at a station with slots take the same set of items, or a recipe has more inputs than the station has input slots | yes | yes |
| V12 | For a timed source, `period` cannot be divided by `site_full`, or `period × num` by `den × site_full` | yes | yes |
| V13 | Two sources on one mount can work in the same rock, or differ in `holds` or `site` | yes | yes |
| V14 | For a source's mount or a machine's block only: `place` is `"room"` but the block has an item, or is not `"room"` and it has none | yes | yes |
| V15 | A menu does not match its machine: `slots`, `inputs` and `results` follow from `slots.input` and `slots.output`. With `energy`, `data_slots` is 4 and the menu has the id of the machine | yes | no |
| V16 | A recipe's tier is lower than that of an input or its station | yes | no |
| V17 | A blockstate, item definition, model, texture, English name or loot table that the sections above ask for is missing | yes | no |

- **V4** is tested with `con`, `com1` and `lpt9` as failures, and `type`, `console` and `com10` as passes. The one for
  `type` also compiles the generated file.
- **V13** allows only one pair, `"loud"` with `"still"`. Since `"any"` works in both, `"any"` with anything else is an
  error, and so are two equal values. A mount therefore has at most two sources.
- **V14** does not look at other blocks. A brace is built at the anchor, stands outside the room and has no item, as V9
  requires. A light has an item and is neither a source nor a machine.
- **V10** is stricter than "nothing from nothing" needs, since packing nine items into one and back would be harmless. It is
  easy to check, matches the resource design and matches the planner, which disables circular recipes. Sources are not
  part of the graph: a bed pays its fibre back only through time.
- **V17** has to be ours. Horizon's packaging check [skips completeness for code mods][codecheck].
- Whether everything can be reached from an empty inventory is a [check of its own](../development/progression.md), on the
  same files.

An error names the file, the field and the problem. The check lists every error before it fails:

```text
definitions/source/screen.json: gives.id: no item underforge:grti
data/underforge/recipe/close_mesh.json: inputs[1].count: 120 is not between 1 and 99
```

[folders]: https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/crates/horizon-mod-package/src/content.rs#L2012-L2015
[phases]: https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/docs/modding/src/concepts/load-phases.md?plain=1#L19
[ids]: https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/crates/horizon-mod-package/src/content.rs#L151
[blocks]: https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/docs/modding/src/how-to/content-mods.md
[deny]: https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/crates/horizon-mod-package/src/content.rs#L653
[refused]: https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/crates/horizon-client/src/game/modding/mods/mod.rs#L933-L940
[nine]: https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/crates/horizon-client/src/crafting/ingredient/components.rs#L451-L458
[kinds]: https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/docs/modding/src/crafting-recipe-kinds.md
[codecheck]: https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/crates/horizon-mod-package/src/content/references.rs#L116-L117
