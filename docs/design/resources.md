# The renewable resource loop

Design for #15, built on [the sounding room](underground-start.md). **Every number is an untested starting value,
meant to be tuned.** The numbers to turn into data are in [Numbers](#numbers) and nowhere else; the arithmetic further
down only uses them. Names are working names.

## The loop

The reed gives fibre by hand. Fibre makes a wedge, the wedge opens rock, and opened rock gives a place to hang things.
A screen hung there gathers grit. A bed hung there grows food. Fibre and grit make the lights, steps and braces that
open more rock. **Opened space is the scarce resource, not material.**

Two rules make the place matter:

- **A site carries two.** The reed's beat runs through all the rock, but only so much of it reaches one spot. More than
  two mounts of the same kind close together share what two would make. More output needs a new site, not a longer wall.
- **Hum.** Some work makes the rock around it loud for a while. Screens gather faster in loud rock; beds grow slower.
  Finer dust splits: loud rock shakes loose heavy *tang*, still rock lets pale *lull* settle. A good base has a noisy
  end and a quiet end, with room between them.

| Resource | Where it comes from | What it is for |
| --- | --- | --- |
| Fibre | Stroking the reed; later also teased out of nap | Everything woven, tied or hung |
| Grit | Screens on any cut face | Light, steps, braces and first tools |
| Nap | Beds on any cut face | Food; stiffens fine mesh; a slow fibre source |
| Tang | Close mesh in loud rock | The metal equivalent, for industry |
| Lull | Close mesh in still rock | The fine material for magic |

The list stays short on purpose: fibre, grit and nap each have several uses, and tang and lull each open one path. Rock itself gives nothing, so digging is never a
way to farm.

## Numbers

Time is in seconds of game time. "Hand" is the assumed length of one action, used for the checks below. In the lists,
`fibre 3` means three fibre.

### Fixtures and rules

| Id | Value | Meaning |
| --- | --- | --- |
| `cut_wedge` | 4 | Hand time to cut one block with a wedge |
| `cut_bare` | 20 | The same with an empty hand: a rescue, not a method |
| `site_radius` | 4 | Mounts of one kind this near, by the largest axis offset, share a site. All screens and close mesh are one kind, beds another |
| `site_full` | 2 | Mounts a site carries at full speed. With `n` mounts, counting itself, above that, each takes `n / site_full` times as long |
| `hum_radius` | 8 | Reach of a hum, by the largest axis offset |
| `hum_time` | 120 | How long one treadle stroke keeps the rock loud. A stroke needs no bay to cut. It restarts the time; hums do not add up |
| `loud_screen` | 0.5 | Period factor for both screens in loud rock |
| `loud_bed` | 2 | Period factor for a bed in loud rock |
| `nap_food` | 4 + 2 | Hunger points and saturation points per nap eaten |
| `light_level` | 12 | Light from a placed light. It never burns out |

### Sources

`Holds` is the amount at which a source stops. "Any" means any cut face, in any layer.

| Source | Needs | Place | Gives | Period | Holds |
| --- | --- | --- | --- | --- | --- |
| `reed` | empty hand | room | `fibre 1` | 3 | none: hand work |
| `rough_screen` | `rough_screen 1` | any | `grit 1` | 60 | 8 |
| `screen` | `screen 1` | any | `grit 1` | 30 | 16 |
| `bed` | `bed 1` | any | `nap 1` | 240 | 8 |
| `mesh_loud` | `close_mesh 1`, `treadle 1` | distance 5 or more, loud | `tang 1` | 60 | 8 |
| `mesh_still` | `close_mesh 1` | distance 5 or more, still | `lull 1` | 60 | 8 |

### Recipes

| Output | Tier | Inputs | Where | Hand |
| --- | --- | --- | --- | --- |
| `wedge 1` | 0 | `fibre 3` | heel | 4 |
| `rough_screen 1` | 0 | `fibre 16` | in hand | 10 |
| `bed 1` | 0 | `fibre 12` | in hand | 10 |
| `light 1` | 1 | `fibre 1`, `grit 1` | in hand | 2 |
| `step 2` | 1 | `fibre 1`, `grit 1` | in hand | 2 |
| `screen 1` | 1 | `fibre 6`, `grit 6` | in hand | 10 |
| `brace 1` | 1 | `fibre 4`, `grit 4` | at the anchor | 4 |
| `treadle 1` | 1 | `fibre 10`, `grit 14` | in hand | 10 |
| `shoe 1` | 1 | `fibre 4`, `grit 8` | in hand | 6 |
| `cord 1` | 1 | `fibre 18`, `grit 14` | in hand | 16 |
| `bench 1` | 1 | `fibre 12`, `grit 12` | in hand | 10 |
| `fibre 2` | 1 | `nap 1` | in hand | 2 |
| `close_mesh 1` | 2 | `fibre 6`, `grit 6`, `nap 2` | bench | 10 |
| `bar 1` | 2 | `tang 4`, `grit 2` | treadle | 6 |
| `strand 1` | 2 | `lull 4`, `fibre 2` | cord | 6 |

The [beater](machines.md#the-first-machine) also makes `light 1`, for the same price and with power.

Reasons for the main choices:

- **Rough screen and bed cost only fibre**, so grit and food can always be started again from nothing.
- **The better screen doubles the rate for the same share of a site.** This is the first real choice: with the grit
  left at minute 25 a player can afford a better screen or a pair of braces, not both.
- **Wedges, lights, cords and shoes do not wear out.** Wear would add reed strokes, not decisions, and a dying light
  could strand someone.
- **A brace is built in place** from its ingredients, as the start design requires, and gives nothing back when removed.
  Other placed things return themselves and their contents, never their ingredients.
- **Treadle and shoe cost more grit than the cord** (22 against 14) because they leave the hands free.

## Tiers

| Tier | Made with | Opens |
| --- | --- | --- |
| 0 Hand | Reed and heel | Wedge, first grit, food |
| 1 Fittings | Fibre and grit | Light, return routes, braced bays, treadle or cord |
| 2 Fine work | A bench and close mesh in the second layer | Bars for industry, strands for magic |
| 3 Powered | Fibre and grit for the [first power line](power.md#recipes) and the [first machine](machines.md); bars for the [second machines](second-machines.md) | See [Interfaces](#interfaces) |

## No dead ends

Read each row as "possible once the rows named are possible". The order is a proof: no row needs a later one, and only
the first two rows need nothing.

| Step | Can do | Because of |
| --- | --- | --- |
| 1 | Stand in the lit room, use the reed and heel | Always there, endless, protected |
| 2 | Cut any plain rock, slowly | An empty hand |
| 3 | `fibre` | 1 |
| 4 | `wedge` | 3, heel |
| 5 | A cut face in any layer | 2, or 4 for speed |
| 6 | `rough_screen`, `bed` | 3 |
| 7 | `grit`, `nap` | 5, 6 |
| 8 | `light`, `step`, `screen`, `brace`, `treadle`, `shoe`, `cord`, `bench` | 3, 7 |
| 9 | `close_mesh` | 3, 7, 8 (bench) |
| 10 | `lull`, then `strand` | 5, 9, then 3 and 8 (cord) |
| 11 | `tang`, then `bar` | 5, 8 (treadle), 9, then 7 |

- **After losing everything** a player respawns at step 1 with an empty inventory. Nothing in the table assumes that
  earlier screens, tools or shelves survive.
- **Used-up rock.** Plain rock continues outward in every direction, so a new face can always be cut. Tier 2 asks for a
  distance, not for a pocket. The folded band is a bonus: a screen on its second mounting face does not count towards
  the site limit. Two ordinary screens elsewhere replace it.
- **Stuck in a hole.** A stair cut upwards needs no steps, only a wedge or, without one, an empty hand. This is why
  `cut_bare` exists.
- **Neither path needs the other.** Bars use no lull or cord. Strands use no tang or treadle.
- **Hunger** stops nobody: stroking, weaving and hanging a bed need no food.

## Nothing from nothing

Items enter only through the six sources, each limited by time and by what it holds. Recipes form no circle: fibre is
the only item that is both raw and made, and it is made only from nap, which no recipe makes. No recipe undoes another.
A bed does repay its fibre after six nap, 24 minutes of growth; that is a source paying off, not a conversion.
CI keeps both checks: [everything reachable from step 1](../development/progression.md), and no circle among recipes.
The storage planner also [refuses circular recipes](storage.md#patterns-and-planning).

**Full means stop.** A full source keeps what it holds and shows "Full". A recipe checks room for its result before it
takes anything. Taking from a source with a full pack leaves the rest where it is.

## Does it fit two hours?

Assumptions: one player, one rough screen working from minute 10, a collecting round every 8 minutes, and nothing
bought before it is affordable. The list is generous: both the better screen and the braces, a tool, a bench and a
second site.

| By minute | Added in this window | Grit needed in total | Grit gathered, screen first | Grit gathered, braces first |
| --- | --- | --- | --- | --- |
| 10 | wedge, rough screen | 0 | 0 | 0 |
| 25 | 3 lights, 8 steps, bed, then screen **or** 2 braces | 13 or 15 | 15 | 15 |
| 45 | the other choice, 2 lights | 23 | 75 | 57 |
| 70 | treadle and shoe (or cord), 2 braces | 53 | 150 | 132 |
| 95 | 16 steps, 4 lights | 65 | 225 | 207 |
| 120 | screen, bench, 2 braces at the second site | 91 | 350 | 332 |

The totals use treadle and shoe; the cord makes them 8 lower from minute 70 on.

- **The only tight point is minute 25**, on purpose: both options together would need 21 grit and 15 are there. Braces first
  uses all 15, so a player who hangs the first screen a few minutes late gets them that much later. Nothing is lost.
- **A careless player** who collects every 15 minutes loses time to full screens. The first choice slips to minute 40,
  and with braces first the next lights slip to 55. Everything from the tool onward still fits its window.
- **Later there is spare grit.** By then digging and sites should set the pace. If tests show no interest left in grit,
  raise later costs, not the early ones.
- **Hands are free most of the time.** The list needs 114 fibre (118 with the cord), 6 minutes of strokes. Making adds
  2–3 minutes, cutting 150 blocks 10 minutes, and 14 collecting rounds of half a minute 7 minutes. That is about
  25 of 120 minutes, leaving the rest for walking, listening, building and mistakes.
- **Return before depth.** Lights and steps are affordable at minute 18 and are needed at 25–45.

**Several players.** If each follows the whole list alone, each needs two mounts in the first 45 minutes. Two fit in the
first cut of each exit, and the exits are more than `site_radius` apart, so four players get the solo figures without
sharing anything. A larger group needs another cut about five blocks further out for each extra pair. Eight mounts
crowded into one exit would each run at a quarter speed. Four players who build one base together, with their own wedges,
lights and beds, need about 100 grit; four rough screens alone gather that by minute 35. Digging then sets their pace.
The reed serves every player at once, each with their own strokes, so nobody waits.

**Food.** Assuming the usual hunger rules (4 exhaustion cost 1 point; 0.1 per metre sprinted), an ordinary player who
sprints 20 m a minute, jumps a little and heals 10 health in two hours uses about 0.65 points a minute: 78 in two hours.
A new player has 25 and can no longer sprint after about 29 minutes. A bed hung by minute 25 has its first nap at 29 and
up to 23 by minute 120; about 9 are needed. One bed therefore feeds two ordinary players. Someone who sprints four times
as much needs two beds. No water is needed, because the game has no thirst. The bed should be suggested right
after the first screen.

## Why growth is not more of the same

- The third screen at a site adds nothing, so output grows by choosing and opening the next site.
- Hum helps screens and slows beds and lull. A treadle in the wrong bay costs something; moving it is a real
  improvement without a single new machine.
- Close mesh is one item with two results. Where it hangs decides which path it feeds.
- Longer distances between sites make carrying the next problem. That is where shelves, transport (#34) and storage begin.

## Machines may be idle

No source needs to tick. Each keeps an amount, the game time it was last counted, the end of the current hum and the
size of its site. Work out the gain when someone opens it, a network asks, a hum starts or a neighbour changes. Use whole
ticks, and use game time, not the time of day. Time in unloaded chunks counts too; `Holds` limits it. When a hum starts or
ends, settle each part at its own rate. A close mesh drops its unfinished unit when its product changes, so switching
never gains anything; it keeps the two products apart, with `Holds` for both together.

Showing "Full" needs one update when the source fills, not a steady tick. Whether the host offers a delayed block update
is not confirmed; otherwise check every 100 ticks or slower, spread over time.

[#9](https://github.com/jacobbi-gamedev/GamesMC-Underworld/issues/9) has no measurements yet. It should still measure
the cost of block entities that exist but do nothing, of a check every 100 ticks at 100, 1,000 and 10,000, and of loading
a chunk with many sources to settle. If idle ones are costly, keep the counts per chunk instead. Slow periods also mean
that no rate here depends on the answer.

## In the game

Tiers 0 and 1 are in the game, the bed, nap and the bench since #93. The numbers are those above. What this page left open:

- **Loud rock** comes from a full treadle stroke: 4 s with the cutting shoe, with or without a bay. Each source within
  `hum_radius` saves the end of its hum, so it survives a restart. Only a source that is hung after a restart, into
  a hum from before it, does not know of it. A slow bed says "The rock is loud" when it is used.
- **Beds** hang on walls only, like screens.
- **Nap** in hand is eaten and opens no window. To tease it, use fibre or grit. A click on a block of ours, such as the bed itself,
  does not start eating.
- **The bench** has no recipe until close mesh (#94) and says "Nothing can be made here yet".

## Interfaces

These fix only what other designs can rely on.

| For | Can rely on | Must keep |
| --- | --- | --- |
| Industry (#28, #31) | `bar` as its metal; machines may make hum; the [first power line](power.md) and the [machine framework](machines.md) | First tier needs no lull. The first bar takes 4 minutes of one mesh in loud rock, kept loud by two strokes |
| Magic (#19) | `strand` and still rock | First tier needs no tang. The first strand takes 4 minutes of one mesh in still rock |
| [Creatures](creatures.md) (#18) | Nap as feed; loud and still rock as conditions | May add a source of any resource, with a limit and a period, but never the only one |
| Fluids (#30) | [Dew and brine](power.md#fluid-lines) | Wall pumps use fibre and grit. Each fluid has its own pipes and tanks |
| [Powered tier](second-machines.md) | `bar` and `strand` | Raise speed or reach, never yield from a circle of recipes; keep `Holds` and `site_full` or replace them openly |
| Data (#14, #22, #27) | The tables under Numbers | #27 needs only tiers 0 and 1: reed, screen, grit, brace |
| Checks (#32) | The same tables | Tests should read the data, not copy the numbers |

## Open questions

- Is stroking the reed about 115 times pleasant? If not, let one held action give several strokes before changing costs.
- Should fibre have a faster source once machines run? Nap gives only 30 fibre an hour for each bed.
  The [comb](second-machines.md) is the proposed answer.
- Can players tell loud from still rock at a glance, and by sound and text as well?
- Does cutting with an empty hand weaken the first wedge too much? #26 and #53 must allow it for this design to hold.
- Does the host apply the usual hunger rules in our world, and can creatures appear in dark cuttings? Test with #50.
- Should a stranger's treadle be able to slow another player's beds on a public server?
