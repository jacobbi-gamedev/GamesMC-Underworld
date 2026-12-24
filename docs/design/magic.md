# Catching the second beat

Design for #19. The [sounding room](underground-start.md) teaches players to tap a wall.
The listening cord lets them catch the answering vibration and spend it somewhere else.
A short landing favors a cord that fits in one hand. A long excavation favors a treadle
that stays put while the player does other work. These are playtest proposals.

## Power and progression

Make the reusable cord by hand. Its first trick, **Part**, works immediately. Make a
strand using the [resource recipes](resources.md#recipes) and tie it into the cord in
six seconds by hand. The strand becomes a permanent loop on that tool. It unlocks four
more ways to spend the same beat. No quest, electricity, treadle or bar is required.

To charge, hold the cord against an exposed, ordinary rock face and follow the advancing
mark for four uninterrupted seconds. The reed's vibration reaches every layer. The
return stroke fills three beats in still rock or one in loud rock. The tool holds six.
Show the actual gain before starting and stop at six, with no overflow or passive gain.
No rhythm timing or hearing is required. Releasing early or losing reach cancels the
stroke. The server samples hum at completion. Charging neither raises nor suppresses hum.

A full cord has six raised dots. The next cast outlines the dots it will spend and
names its target. The two anchor traces use a separate row of three round indicators
for the three strips in a bay. Text repeats both counts. Opening the cord's menu,
inspecting costs and cancelling a selection are free.

| Order | Ability | Beats | Effect and choice |
| --- | --- | --- | --- |
| 1 | Part | 1 | Touch both braces of the same bay in sequence. Release the next nonempty vertical strip, at most three blocks. Start from the side of the first anchor. An empty or blocked strip costs nothing. |
| 2 | Sound Ahead | 1 | Touch a cut face. Read the next six loaded rock blocks straight ahead, stopping at air, a protected block or an unloaded boundary. Report the first pressure seam and its distance, or the length checked. |
| 3 | Find Stillness | 1 | Inspect up to four marked, reachable candidate faces. Show each face's hum time remaining, site load and expected mesh product. Pick a quiet wall before moving the mesh. |
| 4 | Hold the Way | 2 | Touch a placed light to remember its location. For the next 120 seconds of game time, show that caster the heading and height difference to the marker in the same level. It records a position, never a promise of safe passage. |
| 5 | Run the Hem | 3 | Trace both braces to queue all remaining vertical strips of one bay, nearest first. Spend one beat per strip actually started successfully, up to three. Stay in reach until the final strip. |

For a looped cord, the last four abilities are available in any order. Run the Hem
quotes the number of nonempty strips, so a bay with one strip left costs one beat.
The loop repeats the trace for each strip while both anchors remain in reach.
It saves repeated gestures. It gives no discount on the work. On a full charge a
player can clear two intact bays, or clear one, mark the return route and sound one
wall. In loud rock that same charge takes six strokes instead of two. Walk back to a
quiet wall or stay near the work and accept the extra time.

## Two independent first tiers

For this design, the first branch milestone is an opened braced bay using the chosen
tool and a first fine product, tied into the cord for magic or kept as a bar for
industry. This spans the shared fittings and fine-work tiers of the resource design.
The following example counts one player starting empty, with no drops from digging.

| Purchases | Fibre | Grit | Nap |
| --- | ---: | ---: | ---: |
| Wedge, rough screen, bed | 3 + 16 + 12 = 31 | 0 | 0 |
| One light, two steps, two braces | 1 + 1 + 8 = 10 | 1 + 1 + 8 = 10 | 0 |
| Bench and one close mesh | 12 + 6 = 18 | 12 + 6 = 18 | 2 |
| Common subtotal | 59 | 28 | 2 |
| Magic adds a cord and the fibre for one strand | 18 + 2 = 20 | 14 | 0 |
| Industry adds a treadle, shoe and the grit for one bar | 10 + 4 = 14 | 14 + 8 + 2 = 24 | 0 |

Start with the reed and heel. Hang the rough screen and bed on cut faces, collect
before they fill, and spend the first grit on light and steps. Approach a distance-five
seam and fit both braces. Make the chosen tool, open the bay and place the bench.
Hang the close mesh at distance five or farther. Keep at most two screens including
that mesh at the site. Two nap for the weave take eight minutes on one still bed.
Allow extra nap for meals. These are material budgets, not total elapsed times.

- **Magic alone:** 79 fibre, 42 grit and two nap. One still charge pays for three
  Part traces. Four still mesh periods of 60 seconds give four lull. Weave the
  strand with the cord, then tie it in. Remove every industrial recipe and this
  route still works.
- **Industry alone:** 73 fibre, 52 grit and two nap. Three treadle strokes open the
  three rows. Once the mesh is ready, stroke the treadle at the start and again
  after 120 seconds to cover four uninterrupted loud periods of 60 seconds. Four
  tang and the budgeted two grit make one bar. Remove every magic recipe and this
  route still works.

Both routes can restart at the protected reed after a loss. If another player's
treadle keeps a site loud, move the mesh more than eight blocks away on at least
one axis. The mesh discards unfinished work when its product changes. No rare
pocket, special creature or finite deposit gates either path.

## Combining the paths

Find Stillness also locates a loud site for tang. A treadle's hum doubles grit
collection nearby but slows bed growth. Use a separate quiet bay for nap, lull
and charging, then carry the cord back. A shoe can cut the top row and Part can
finish the three remaining two-block columns. Both tools skip air and read the same
braces. Neither pays out materials for opening a bay. A mixed base gains choices
of reach and scheduling without converting beats to electricity or back.

## Server rules and checks

Use the [audited host primitives](../api/horizon-capabilities.md) through the
[native adapter](../../ARCHITECTURE.md). Keep a nonstacking cord's loop and charge
on the item, with a versioned player attachment for the return marker and expiry.
Verify item state survives transfers before enabling charged tools. Never derive
charge from a client counter. The server checks ownership, tool identity, reach,
permissions, remaining charge and current blocks on every action. Only one action
may use a cord at once. Deduplicate request IDs and cancel unfinished gestures on
swap, disconnect, unload or restart. Rejoining restores committed state only.

For cuts, use the [shared bay rules](underground-start.md#world-and-server-constraints).
Serialize each strip with competing tools. Validate both braces and the entire
strip before cutting. Spend one beat with the first successful block change, then
finish the strip within the shared three-block budget. Cancel the remaining queue
if conditions change. A partially cleared strip remains visible. Require a durable
commit or recoverable receipt for coupled tool and world changes before shipping.
If that cannot be guaranteed, refuse the cast. Never modify protected or occupied
space, wake unloaded chunks or award completion drops.

For implementation, run both routes with the other branch disabled in #32. Check
zero and full charge, interrupted strokes, switching hum at completion, duplicate
requests, two players racing a strip, reload during a queued cut and marker expiry.
Record time per bay and trips to recharge on a tight landing and a broad workshop.
Compare the same sites with a shoe. The aim is a meaningful space and attention
trade-off even after the player owns both tools.
