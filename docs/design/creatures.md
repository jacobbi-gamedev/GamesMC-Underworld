# Pleatbacks in the quiet wall

Design for #18. A pleatback is a small cave animal that braces its ribbed back
against two stone faces. Each time the reed sounds, it draws a little nap through
the folds. In still rock the fibres catch on the ribs and straighten into a long
fringe. A strong hum makes the animal tuck its ribs away. The player harvests
the fringe from a comb beneath the animal.

This is an optional way to turn food into fibre while doing other work. Keep
the reed and the hand recipe in the [resource loop](resources.md) available.
Neither industry nor magic needs a pleatback. All new numbers are playtest
targets.

## Building a roost

1. Cut a side bay at least five blocks from the [start room](underground-start.md#reading-the-rock),
   using the same distance rule as close mesh. A good spot has a spare bed
   nearby and is beyond the eight-block reach of a busy treadle.
2. At a bench, weave one roost from 8 fibre and 6 grit. Fit it between two
   opposing solid rock faces, leaving the front clear for feeding. Preview
   whether the location fits before spending the roost.
3. Place nap in the trough. A small hooked outline in the roost window shows
   the first pleatback settling in. After the first meal it opens one fold.
   The second opens the other. The next meal leaves a fringe in the tray.
4. Read the comb marks or open the roost to see the stage, time remaining,
   food and fibre counts. When a treadle interrupts a meal, the message
   “Hiding — rock is humming” gives the remaining hum time. Other pauses show
   “Needs nap”, “Missing side wall” or “Collect fibre”. Use shapes and words
   from the [visual guide](visual-identity.md) so sound and colour are optional.

The choice is whether to divert a bed from feeding players, put a quiet bay
farther away, or accept interruptions to keep the walk short. Hunger never
kills the animal. An empty trough simply pauses work.

## Growth, yield and limits

| Rule | Starting value |
| --- | --- |
| Residents | One per roost. No breeding, eggs, death drops or wild spawns. |
| Area | Two installed roosts per dimension and horizontal 16 by 16 column, across all heights and owners. |
| Trough | Holds 6 nap. Players can withdraw unused food. |
| Meal | 240 seconds of loaded, still game time with both sides intact and food present. |
| Growth | First two completed meals consume 1 nap each and produce no fibre. |
| Adult | Each later meal consumes 1 nap and deposits 6 fibre. |
| Tray | Holds 24 fibre. An adult works only with room for at least 6. |

Use the roost block's `(floor(x / 16), floor(z / 16))` as its column, including
negative coordinates. For example, -1 and -16 share a column, while 0 starts
another. Check the two places on the server in placement order. Idle and
unloaded roosts keep their places. The third placement fails with the two
occupied positions and returns the unplaced item. Building higher or changing
owners does not bypass the limit. A neighbouring column has its own allowance.
Roosts have a separate limit from screens and beds. A folded pocket grants no
extra resident.

Count whole server ticks. A pause preserves elapsed work, never banking time
past a completed meal. Unlike passive screens, an unloaded resident earns
no progress. A repeated treadle stroke refreshes the same hum under the
[fixture rules](resources.md#fixtures-and-rules). It never erases a meal.
Removing a side wall suspends the roost. Restoring it resumes the same stage.

### Balance examples

Start with a newly provisioned roost, continuous quiet and no unloading.
These figures exclude building time and assume refilling and collecting as needed.

| Game minutes | Nap eaten | Stage | Fibre produced | Same nap teased by hand |
| --- | --- | --- | --- | --- |
| 4 | 1 | One fold | 0 | 2 |
| 8 | 2 | Adult | 0 | 4 |
| 12 | 3 | Adult | 6 | 6 |
| 24 | 6 | Adult | 24 | 12 |
| 60 | 15 | Adult | 78 | 30 |

For `n` completed meals the total is `6 × max(0, n − 2)`. One initial load
fills the tray in 24 minutes. Left untouched for an hour it still holds 24.
With continuous collection a mature roost can produce 90 fibre per hour,
so a column tops out at 180 for 30 nap. Two uncrowded still beds supply
exactly that much after steady production starts, leaving none for food.
One two-minute hum at the start delays the first fringe from minute 12 to 14.
Recheck these examples against #15 when tuning data.

## Server implementation boundary

Use a **resident inside the roost** for the first version. Represent the
animal by its silhouette, folds and fringe in a block menu. Growth changes
the resident record. It never needs a free-moving entity, custom pathfinding,
a spawn event or an entity death hook. This keeps first placement and growth
inside one block even on a server with several players.

The [native API audit](../api/horizon-capabilities.md) confirms block entities,
server ticks, codec-backed saved state, menus and screens. Keep the resident,
stage, partial meal ticks, input and output in one saved roost. The server
rechecks capacity and food before committing one meal, including the debit,
stage or output and timer reset, as one state change. Clients send intent only.
Keep placement counts in chunk-scoped saved state and reconcile against actual
roosts before admitting placements after load. Refuse changes during reconciliation.

Block removal requires an empty tray and trough. The resident retreats into the
wall and the empty roost returns once. Reinstallation starts growth over.
Allow inventory handoffs and removal only where the server can commit them
together or replay them safely with durable receipts. The audit leaves
cross-inventory crash safety open. Keep unsafe transfers disabled pending #43.

If a later version shows the animal outside the window, the audited option is
an explicitly spawned living type in a loaded space. Require a separate test of
resident identity, removal and reload before adding that view. It must have
no independent yield. No engine extension is required for the window version.

## Checks for implementation

- Play from an empty inventory and reach a fringe using the reed, a screen,
  bed and bench. Repeat with the roost omitted and reach both first tiers.
- Test the table, a two-minute interruption, a full tray, 19 fibre already in
  the tray, and an unload one tick before maturity. A blocked meal spends no nap.
- Race two placements for the last place and two collections for one fringe.
  Repeat across a restart and check inventory totals, growth and area counts.
  Test a negative column boundary and an attempted third roost far above the first.
- In #35 compare both clients' menus after feeding, a hum, removal and reconnect.
  These are proposed trials. The arithmetic alone does not demonstrate gameplay
  balance or durable storage.
