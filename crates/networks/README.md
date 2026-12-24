# Energy, fluid and item networks

This crate keeps which conduits are connected, what their shared line holds and how one step of transport is divided.
It uses only the Rust standard library and knows nothing about blocks, chunks or Horizon.

## Contract

- **Nodes are conduits**, such as cables and pipes. Name each one with a value that survives a reload, for example its
  packed block position. Use one `Networks` for each level and each sort of network, and never pass an id or plan from
  one `Networks` to another.
- **Machines, tanks and batteries are ports**, not nodes. A port is a conduit and a side. A machine that touches two
  networks therefore does not join them. If it has two ports, the caller divides its limits between them.
- **Loading and placing:** `insert` with the saved share, then `connect` to every neighbour that is present.
- **Breaking and unloading:** `remove` all affected nodes in one call. It returns what each one held. Save it when a
  chunk unloads; decide per feature what happens to it when a block breaks.
- **Saving without unloading:** `shares` gives what each node should store. Take it for the whole network at one moment.
- **Partial networks** work with the nodes that are present. Unloaded nodes keep their saved share and take no part.
- **Transport:** build the ports with their limits for this step, call `plan`, move the amounts at the machines, then
  `commit`. Nothing changes before `commit`. If the host refuses a move, undo the others and drop the plan. A plan is
  refused if the network changed in between.
- **Errors** leave everything as it was. The exception is `Internal`, which means a bug: stop and rebuild.

## Rules

**Joining** adds the contents and capacities. If both lines hold different kinds, `connect` refuses with `KindConflict`
and the two stay separate. The caller shows this and tries again once a side is empty.

**Splitting** divides the content by capacity in whole units. The order is: removed nodes by id, then the remaining
sides by their smallest node next to the cut. Each running total is rounded down, so the shares add up exactly and none
is larger than its capacity. The order in which nodes were added never matters.

**Distribution** serves consumers first, from providers, then the line, then buffers. Supply left over fills the line,
then buffers. Buffers do not feed each other. Within a group everyone gets the same amount up to their limit, so a small
lamp is not starved by a large machine. Units that do not divide evenly go round, and each network remembers who was
last. This memory is not saved.

**Kinds:** the line content decides what flows, and ports that offer something else are listed in `blocked`. While the
line is empty, all offers must agree. Otherwise `plan` refuses and nothing moves.

**Items** use nodes with capacity 0 and `routes`. Stacks have identity, filters and a target, so a shared pool does not
fit them. The caller picks a target, for example by priority and then distance. Keep the routes until `Summary::shape`
changes.

There is no limit on the throughput of the line itself and no one-way link. A pump is a consumer on one network and a
provider on the other.

## Checks and measurement

Run the [workspace checks](../../docs/development/README.md#rust-workspace). `tests/conservation.rs` compares 75,000
seeded random operations with a naive model. For the benchmark:

```sh
cargo bench --locked -p underforge-networks --bench networks
```

On 2026-12-24, Windows x86-64, Intel Core i7-10750H, rustc 1.99.1 GNU, with other work running. All networks have
**10,000 nodes**: a row, or a grid of 100 by 100. Times are in microseconds.

| Operation | Median | p95 | Max |
| --- | ---: | ---: | ---: |
| Row: cut in the middle | 184.9 | 291.4 | 392.3 |
| Row: cut near the end | 1.6 | 1.7 | 3.6 |
| Row: join two halves | 12.0 | 15.0 | 54.3 |
| Ring: open it | 177.4 | 231.3 | 418.0 |
| Grid: remove one link | 0.9 | 1.1 | 10.7 |
| Grid: cut the only bridge | 284.1 | 423.4 | 617.0 |
| Grid: unload a chunk of 256 | 57.0 | 84.4 | 165.7 |
| Grid: load a chunk of 256 | 135.6 | 204.5 | 297.3 |
| Plan and commit with 100 ports | 7.2 | 8.0 | 38.0 |
| Plan and commit with 1000 ports | 86.5 | 132.2 | 209.7 |
| Plan and commit with 10000 ports | 968.4 | 1,477.1 | 2,010.6 |
| Shares to save | 317.0 | 441.4 | 717.1 |
| Routes from one node | 395.0 | 532.4 | 720.4 |

Building the row took 6.1 ms and the grid 9.6 ms, once each.

The time for a cut follows the smaller side, so the middle is the worst place. A break in a large ring is the other
expensive case, because the search has to go round it before it knows that nothing was cut. Every step in the table is
a direct library call. Reading and writing block entities, saving and engine ticks are not included.
