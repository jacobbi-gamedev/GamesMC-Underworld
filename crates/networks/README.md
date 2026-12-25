# Resource networks

Use one `Graph` per exact item variant, fluid or energy unit. Assign each physical
store a unique node and reserve its capacity for that resource before adding it.
A relay can have zero capacity. Callers must prevent two graphs from claiming the
same free space. `Graph` models a snapshot in memory. It does not write game
inventories or handle unloads, permissions, throughput limits or persistence.
[`Grid`](#networks-of-blocks) keeps one in step with a level.

Joining or cutting a link changes only reachability. Quantities stay on their
nodes. Call `distribute` explicitly to balance each connected component. For
example, six units shared across capacities 3 and 7 give targets 1.8 and 4.2.
The largest remainder gets the spare unit, leaving 2 and 4. Lower IDs win ties.
The return value counts units received once, regardless of distance.
Calling it again without other changes moves zero.

Use `insert` and `extract` on a node to transfer up to the requested amount.
Account for the returned amount only. Removing a node drops its links and
returns its capacity and stock to the caller. Persist that stock with the
unloaded node or transfer it exactly once before discarding the node. Adding
the node again starts it isolated. Restore only links that are still valid.

The conservation tests enumerate all 1,024 undirected graphs on five nodes
in single-edge steps for four initial loads. They compare against independent
reachability and check stock per component. Other tests cover large quantities
and rejected edits. A separate 4,096-step test accounts for stock crossing the
graph boundary during node removal, reinsertion and local transfers.

## Networks of blocks

[`grid`](src/grid.rs) puts a graph under blocks in one level. The caller reports positions that changed and chunks
that came or went, and answers two questions: what stands at a position, and what a store holds. `Grid` finds what is
joined, also across chunks that load later, and shares a network out when it changed. Networks with a maker and
with room are visited again in each beat. Nothing else is, so `is_idle` is true for a world whose networks are full.

`draw` takes from the stores of a network, for a machine beside it. `may_give` says cheaply whether that can find
anything, so a machine on an empty line can ask in each beat.

Quantities stay in the caller's `Bank`. They pass through the graph only during one `settle`. A store that cannot be
read takes no part, and a result that cannot be saved stops only that network. Joining more than one budget of blocks
takes several ticks; the pieces are correct networks in the meantime.

The tests in `tests/grid.rs` run 12,000 random steps of building, breaking, loading, unloading and restarting around the
corner of four chunks. After each step the total must match, and regularly the networks must equal a separate search.

## Reproduce the measurement

From the repository root:

```sh
cargo test --locked -p underforge-networks
cargo bench --locked -p underforge-networks --bench line
```

On 2026-12-24, Windows x86-64, Intel Core i7-10750H, Rust 1.99.1 MSVC,
the optimized benchmark took **9.43 ms median** (7.73–11.54 ms, 31 samples
after one warm-up). Each sample starts with a fresh 10,000-node line of
capacity 100 per node. The first half is full and the rest empty.

Time includes cutting the middle edge, listing the first half, distributing
on both halves, reconnecting and distributing again. Setup and verification
are outside the timer. The split moves nothing. The join lets 250,000 units
move and every node ends at 50. This measures a full rebalance on a line.
Dense graphs and in-game tick costs still need measurements.
