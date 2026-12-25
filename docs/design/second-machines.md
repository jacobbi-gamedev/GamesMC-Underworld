# The second machines

Design for #102: the powered tier beyond the [beater](machines.md). Nothing here is built. **Names and numbers are
untested starting values.** Prices, rates and uses stand under [Numbers](#numbers) and nowhere else; the rest only uses
them.

## What they are for

Opened space is the scarce resource, and machines turn material into it:

```text
nap --comb--> fibre --ram--> swell --splits rock--> room for beds, screens and mesh
grit --steep--> tang --beater--> bar --> the machines and a faster wedge
```

| Machine | Job | Uses | Reason to build it |
| --- | --- | --- | --- |
| **Beater**, as it is, with a second job | Tang and grit into bars | beats | Bars without standing at the treadle. While it works, it keeps the rock loud for the next tang |
| **Comb** | Draws nap out into fibre | beats, dew | More fibre from a bed than by hand, and no strokes |
| **Steep** | Soaks grit in brine until the heavy tang sinks out | beats, brine | Tang in still rock, at any distance, from spare grit |
| **Ram** | Beats fibre into a **swell**, a hard dry peg | beats | A swell opens a whole cube of rock |

A swell is set into a cut face. It drinks the damp of the wall, swells and splits the rock behind the face. The rock gives
nothing, as always, so all that a swell buys is room and time.

The first bar also gets a use without power: a **shod wedge**, made at the treadle, cuts twice as fast as a wedge.

## Numbers

### Machines

| Id | Beats per tick | Beats held | Fluid per tick | Fluid held | Slots in, out | Loud |
| --- | --- | --- | --- | --- | --- | --- |
| `beater` | [as it is](../../mods/underforge/definitions/machine/beater.json) | as it is | none | none | 2, 1 | yes |
| `comb` | 1 | 200 | dew 1 | 200 | 1, 1 | no |
| `steep` | 1 | 200 | brine 1 | 200 | 1, 1 | no |
| `ram` | 4 | 800 | none | none | 1, 1 | yes |

**Loud:** while the machine works, and for `hum_time` after, the rock within `hum_radius` is loud, as
after a [treadle stroke](resources.md#fixtures-and-rules). A machine that rests makes no hum.

### Recipes

| Output | Tier | Inputs | Where | Seconds |
| --- | --- | --- | --- | --- |
| `beater 1` | 3 | `bar 1` on top of [today's price](machines.md#the-first-machine) | in hand | as now |
| `comb 1` | 3 | `bar 2`, `dew_pipe 1`, `tie 1`, `fibre 12`, `grit 8` | in hand | 16 |
| `steep 1` | 3 | `bar 2`, `brine_tank 1`, `tie 1`, `grit 8` | in hand | 16 |
| `ram 1` | 3 | `bar 4`, `treadle 1`, `tie 1`, `grit 16` | in hand | 16 |
| `shod_wedge 1` | 2 | `bar 2`, `wedge 1` | treadle | 6 |
| `bar 1` | 3 | as [at the treadle](resources.md#recipes) | beater | 120 |
| `fibre 3` | 3 | `nap 1` | comb | 20 |
| `tang 1` | 3 | `grit 8` | steep | 60 |
| `swell 1` | 3 | `fibre 16` | ram | 30 |

### Tools

| Id | Value |
| --- | --- |
| `shod_wedge` | Cuts a block in 2 s |
| `swell` | Hold it against a cut face for 2 s. It opens a cube of 3 × 3 × 3 blocks, from the face inwards, and is used up |

## Choices

- **Nap** can be eaten, teased by hand, combed, or fed to a [pleatback](creatures.md#growth-yield-and-limits). The comb gives
  more than the hand and less than the animal: a pleatback gives twice as much for a nap, but wants still rock, time to grow and one of few
  places. The comb works anywhere and at once.
- **Tang** comes from mesh in loud rock, or from the steep. The same site gives far more with mesh. The steep leaves the
  rock still for beds, lull and the cord.
- **Noise** sorts the base. Beater and ram belong with screens and mesh; comb and steep may stand among the beds. The fibre
  then has to cross from the quiet end to the loud one, which is what the item lines of #34 are for.
- **Fibre** can be woven or beaten into room. Stroked fibre is a poor swell: the strokes take as long as cutting the
  cube with a shod wedge. So the reed stays what starts everything, and beds are what grows it.
- **Beats.** The site rule holds for catches too, so running everything at once needs coils or a second site.

## Checks

One hour of a small base: two beds in still rock, one mesh, one screen and one beater in loud rock, and two
screens in still rock.

| Work | Made | Beats | Fluid |
| --- | --- | --- | --- |
| Bars from the mesh | 15 bars | 72,000 | |
| Combing all 30 nap | 90 fibre | 12,000 | 12,000 dew |
| Ramming that fibre | 5.6 swells: 152 blocks | 13,500 | |
| Steeping all 240 grit | 30 tang | 36,000 | 36,000 brine |
| **Total** | | **133,500** | |

- **Power.** One catch makes 144,000 beats an hour, so it just carries this base. All four at work draw four times what it
  makes, so the line needs its coil. One pump of each fluid feeds one
  running machine, at least twice what this base uses.
- **Noise feeds the beater, barely.** One bar is 120 s of work and 120 s of hum after it, and one mesh needs just these
  240 s for the next four tang. A treadle stroke starts it. Any longer gap lets the rock fall still; a second
  mesh gives slack.
- **A site for an hour:** 120 tang from two loud meshes, 60 from the grit of two loud screens, 30 from two still ones.
- **Time for one cube:** 108 s with a wedge, 54 s with a shod wedge, 2 s with a swell, plus 48 s if its fibre is stroked.
- **Price.** All four machines and the shod wedge take 11 bars, which is 44 tang, and with all their parts 56 fibre and
  113 grit. The first bar is made by hand; a beater with one mesh makes the other ten in 40 minutes.
- **The first two hours stay as they are.** The 115 strokes there come before any bar. The comb eases what follows.

**Nothing from nothing.** The new arrows are nap → fibre, grit → tang, fibre → swell, wedge and bar → shod wedge, and
those into the machines. No recipe gives nap or grit, tang gives only bars, and a swell and a machine turn into nothing,
so there is no circle. The comb's third fibre comes from a source with a period, a limit and a site, never from fibre.

**Neither path needs the other.** Both [first tiers](magic.md#two-independent-first-tiers) end before this page begins. No
machine here takes lull, strand or a cord. What strands add to this tier is left to magic (#105).

## What the framework can do

| Part | Today | Missing |
| --- | --- | --- |
| Bars at the beater, its new price, shod wedge | Data alone, once `bar` is in the game (#94) | |
| Ram | Data alone, but quiet | **Noise** |
| Comb, steep | Slots, beats and recipes | **Drink** |
| Swell | The item | **Split** |
| All of it without carrying | Lines between machines and chests (#34) | **Draw** |

- **Drink.** A machine gets a `fluid` in its definition, with `medium`, `capacity` and `per_tick`, and a side of the kind
  `fluid`. It works like `energy`: taken from the line's tanks, saved, spent in each tick of work. Today `Lines::draw`
  gives only power. It needs one more status ("needs dew"), a gauge in the window and the amount kept on the item. The
  fluid belongs to the machine, not to the recipe, so recipes keep their format and the
  [planner](storage.md#patterns-and-planning), which leaves out fluids, can use them.
- **Noise.** A machine gets `"loud": true`. The game strikes the hum when work starts, at least every 20 s while it goes on,
  and with each finished piece. A behaviour cannot do it: it cannot reach the hums and does not know whether work was done.
- **Split.** A tool gets `split` with `size`, `depth` and `ticks`, and is used up. It opens only loaded blocks of the tag
  `underforge:rock`, never a seam, through the same queue and the same care for players' builds as a
  [bay](underground-start.md#bays-in-the-game), at most nine blocks in a tick. If nothing would open, nothing is spent.
- **Draw.** A drawing cuff can take from a source. A source never ticks and tells nobody when an item is ready, so the line
  must work out when to look again. Until then a player carries nap, grit and tang to a chest or a machine.

**Rule for new recipes at a machine with slots:** the inputs of one must never all be among the inputs of another. The
machine would make the smaller one whenever the rest is late. No recipe here breaks it.

## Tasks

Each fits one pull request.

| Order | Task | Contains | Needs |
| --- | --- | --- | --- |
| 1 | Let machines drink from a fluid line | Drink, shown with a test machine that never ships | |
| 2 | #103, the first set | Comb, steep, bars at the beater, its new price, shod wedge: data only | 1, #34, #94 |
| 3 | Make working machines loud | Noise, switched on for the beater | #94, #103 |
| 4 | Split rock with a swell | Split, the ram and the swell | 3 |
| 5 | Let cuffs draw from sources | Draw, for screens, beds and mesh | #34, #94 |

## Not chosen

- **A machine that strokes the reed.** The reed is endless and needs no space, so fibre would cost nothing for ever.
- **A machine that digs.** It would need a kind of work without a product, and would cut where nobody looks. With a swell a
  player still chooses each cut.
- **A comb that gives two fibre**, as by hand. It would save two seconds for each nap, which nobody would build it for.
- **A forge of its own.** The beater can do it with one recipe file, and is a treadle already.
- **A loom.** Sleeves, ties and mesh take seconds by hand and are needed rarely. Most would also take the
  fibre and grit of another recipe there.
- **Tang from grit by hand or without brine.** It would skip the second layer. The steep costs bars, so it cannot.

## Open questions

- What goes on using bars after the last machine is built? Nothing here does.
- Is a loud beater a nuisance to a base that only makes lights? If so, let single recipes be quiet.
- Is one mesh for one beater too tight in play? If so, shorten the bar at the beater before changing `hum_time`.
- Does the swell make room so cheap that sites stop mattering? Raise its fibre first.
- When beats are short, a line serves machines by position. Does the ram then starve the comb?
