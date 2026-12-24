# Storage and autocrafting

Design proposal for #23. The names, limits and examples below are starting points for testing.
No Horizon capability, save format or public interface is assumed.

## What the player builds

A **shelf** exposes selected slots of one local inventory. A **bench** runs a recipe.
A **dispatch desk** shows the stock and work reachable through the item network.
The player sets a minimum for each exposed slot. To keep four seals for manual repairs,
protect four in one slot or two in each of two slots. The desk separates protected,
reserved and free stock. A machine on the same
network can still use its own unexposed slots.

At the desk, select an exact item variant and quantity. Preview the amounts taken from
shelves, batches per bench, missing materials, surplus and output space needed. Confirmation
claims the full delivery, including existing stock. If the quoted plan can no longer
be honored, show a fresh preview before charging anything. Finished items wait in a finite collection tray.
Nothing appears in a disconnected player's inventory.

## Stock index

The server owns each physical slot exactly once. Two shelf faces exposing the same slot
must resolve to the same stable inventory and slot identity. All views share the slot's
one minimum and priority. Reject conflicting settings or ambiguous ownership on attachment.
Only expose slots whose mutations and reservations the server can coordinate. A slot key
includes the inventory's generation so replacing a container cannot revive old claims.

Use an ordered map per connected component from exact stack identity to totals and a
second ordered map of its contributing slots. Stack identity includes all properties
needed for safe stacking, including wear and custom data. Intern validated identities
before indexing. Never equate two variants on a hash alone. A reverse map stores the
last observed identity, count, protected minimum, reservations and revision per slot.

- Check that physical count covers reservations before subtracting them. Effective
  protection is the smaller of the configured minimum and this unreserved remainder.
  Free stock is the remainder minus effective protection. Automation can take only free
  units. Authorized manual withdrawals can also use protected units, never reserved ones.
  Recompute on every change, keeping the configured minimum for future deposits.
- Apply an authoritative slot change by subtracting the old contribution, then adding
  the new one under the same server transaction. Ignore repeated revisions. Invalidate
  and rescan after a revision gap. Remove empty entries.
- Order withdrawals by shelf priority then stable slot key. Keep a separate ordered set
  of slots with free stock per item so a fully reserved shelf costs no scan.
- Page in stable item-key order. Seek strictly past the cursor's last key, even if it
  disappeared. A stock revision hints that counts may have changed. It never resets
  the cursor. Inserts behind the cursor appear on refresh. Recheck access on each page
  and restart only for a changed query or component identity.
- On split, merge or unload, freeze affected transfers and mark affected views as
  updating. Queue only slots that moved, appeared or disappeared, coalescing repeated
  changes by slot key. Process at most 256 slot updates per server tick across components
  in round-robin order, including any full recovery scan. Enumerate affected inventories
  incrementally within that budget. Recheck membership before publishing a coherent
  view. Keep unavailable claims bound to their source until reconciled.
- Refuse removal of a claimed container until custody is settled. If destruction cannot
  be prevented, require an atomic handoff to recovery storage that excludes claimed
  items from normal drops. Exclude containers without either guarantee from automation.

For S exposed slots and K distinct keys, balanced trees take O(S + K) space.
A change costs O(log(S+1) + log(K+1)), a total lookup O(log(K+1)), and an ordered
page of p entries O(log(K+1) + p). Collecting r free slots for one key costs
O(log(K+1) + r) before reservation writes. Updating m affected slots costs
O(m log(S+1)) using the larger of the old and new slot counts. A full rebuild costs O(S log(S+1))
after the network graph supplies the component. These bounds assume fixed-size interned
keys and exclude decoding item data and graph traversal.

## Patterns and planning

Pin a validated recipe revision to a bench class, exact positive integer inputs and
one positive integer output per batch. Coalesce repeated inputs. Choose one active
pattern per output key in a component. If two become active after a merge, require a
choice before planning that key. The first version excludes alternative ingredients,
random yields, returned tools, fluids and multiple products. It does not search for a
cheapest recipe. Validate the entire active pattern graph when it changes and disable
cyclic recipes, including self-loops. Find strongly connected components in linear time.
Disable patterns in components with multiple keys or a self-edge, then remove their
outgoing edges for planning. Existing stock remains withdrawable.

Plan against one consistent server revision using a read lock or immutable snapshot.
At graph validation, assign each key a unique topological rank with every consumer
before its inputs, treating disabled keys as leaves. Keep a min-heap of demanded keys
ordered by rank. Insert each key only on first demand. All consumers of a key will have
contributed before it is popped, even if they are reached along paths of different lengths.

1. Seed demand for the requested key. Pop the lowest rank, allocate up to its free
   count once and record the deficit. If fully covered, skip its recipe and inputs.
2. For a positive deficit without a usable pattern, record the missing amount and reason.
   Otherwise compute batches by integer division plus one for a nonzero remainder.
   Add each input quantity times batches to its demand. Record surplus separately.
   Report a disabled cycle with a bounded excerpt from a stored cycle witness
   only if that recipe is needed. Repeat until
   the heap is empty.
3. If any shortage, overflow or budget violation exists, return diagnostics and discard
   the tentative plan. Otherwise reverse the selected operations for execution, so inputs
   are made first. Allocate concrete sources and destination capacity before confirming.
   Reserve space for intermediate outputs and surplus even when the final tray has room.

Example: one vent needs two fins and one collar. A fin needs two strips and a collar
needs three. A press produces four strips per billet. With three free strips, demand
is seven, so exactly one billet is needed. With two free strips the desk quotes two
billets and three spare strips. With only one billet it reports a shortage of one and
reserves nothing. The two branches cannot each spend the same free strips.

With V demanded keys and E expanded input edges, traversal and aggregation use
O(V log(V+1) + E) time for heap operations and input accumulation
assuming expected constant-time hash lookups, plus O(V log(K+1)) for stock lookups.
The planner uses a sparse per-request demand map so a small job does not clear a catalog-sized
array. Scratch and plan storage cost O(V + E) or less, excluding concrete slot picks.
The initial catalog allocation, cycle check and rank assignment take expected linear time. These
costs exclude snapshot creation, slot selection, machine scheduling and actual batches.

Start with at most 4,096 requested units, 256 demanded keys, 1,024 expanded edges, 4,096 total
batches and 512 distinct reserved slots per job. Stop as soon as a limit is exceeded,
including while scanning candidate slots. Use checked unsigned 64-bit counts throughout.
Reject zero, negative and out-of-range requests before conversion. Limit each player to
one pending preview and each component to eight active jobs. After a merge, keep all
claims, run the oldest eight jobs by server sequence and pause the rest at safe batch
boundaries. Resume paused jobs before admitting new work. Return the exceeded limit
and offer a smaller request or simpler pattern. Tune using measurements from #29.

## Execution and recovery

Clients send intent. Verify access, reachability, quantities and ownership on the server
for every command. Bind preview IDs to the player, desk and quoted plan. Under the
component lock, verify the selected slot identities and available quantities, chosen
recipe revisions, routes, bench availability and destination capacity. Commit all
reservations or none. Unrelated stock updates and additional supplies never invalidate
a still-feasible quote. Require a new preview before changing the plan. Deduplicate
confirmations by player and request ID, returning the original job on replay. Reject
expired IDs. Serialize inventory and topology changes with confirmations on the same
server queue. Before enabling parallel level ticks, verify that all writers use this
queue or acquire affected component locks in stable ID order and recheck membership.

Run ready jobs round-robin, one batch per available bench at a time. Show the current
step and the blocking reason, including missing power, inaccessible shelf or full tray.
Do not hold a component lock while waiting. A reservation is a claim on stock, never a
second stack. Give each transfer a unique ID within its job, step and batch, including
the transfer phase and source allocation to distinguish split inputs. Keep one authoritative owner
at a time: shelf, in-transit buffer, bench, output buffer or tray.

Persist custody, inventory changes and step progress together, or require idempotent
source and destination operations with durable receipts. A receipt must survive a
restart with its corresponding mutation. On reload, reconcile unfinished transfers
before reopening stock. Pause ambiguous jobs for inspection. If the host cannot provide
either guarantee, restrict automation to managed inventories with a shared commit
boundary. Do not ship transfers that can replay a withdrawal or craft.

Cancellation stops new batches and releases unused reservations. Finish an already
committed batch once. Return staged inputs and completed products to reserved space
or keep them in a visible recovery buffer until collected. Never recreate consumed
inputs. Reconnecting clients query the server for job state and collection rights.

## Implementation and evidence

- [#29](https://github.com/jacobbi-gamedev/GamesMC-Underworld/issues/29) implements
  the engine-independent index and planner. Test the vent example,
  shared inputs, exact variants, duplicate slot exposure, short supply, cyclic and
  oversized graphs, and arithmetic limits. With 10 seals, minimum 4 and 6 reserved,
  manually take one. Expect 9 physical, 6 reserved, 3 protected and 0 free. Reject
  taking four more. Check that a stocked item with a 300-key recipe chain costs one
  demanded key. Benchmark 100,000 distinct keys with hot
  and sparse updates, page reads and preview latency. Record the fixture, machine,
  build, memory and latency distribution.
- [#43](https://github.com/jacobbi-gamedev/GamesMC-Underworld/issues/43) implements
  execution using #29, network topology (#17), machines (#31) and transport (#34).
  Inject splits, reloads and cancellation at each custody transition. Test destruction
  without duplicate drops, repeated chunk crossings within the tick budget, and a
  merge of two eight-job components with eventual resumption. Check stock against
  initial quantities plus recipe outputs minus consumed inputs and delivered quantities.
- [#44](https://github.com/jacobbi-gamedev/GamesMC-Underworld/issues/44) connects the
  desk to the executor (#43) and validated content (#22). Test independent clients
  racing for the last stack, stale previews, unauthorized requests, retries, full
  destinations and reconnects. Exactly one claimant may receive the last stack.
  Deposit unrelated stone every tick while paging past the first page and confirming
  a billet plan. Both operations must progress. Remove a required billet before a
  second confirmation and expect a fresh preview with no partial reservations.
