# Storage index and crafting previews

This standalone crate implements the read-only planning part of the [storage design](../docs/design/storage.md).
It uses the Rust standard library. The future ModCore workspace can include it without an engine dependency.

## Contract

- Intern each exact stack variant to a stable, unique `u32`. Keep that mapping for the lifetime
  of the catalog, index and cursors. The host validates identity and owns access control.
- Attach a physical slot once across all views. Supply contiguous authoritative observations
  via `Index::update`. Serialize changes, drop events for detached inventories and call
  `detach` only after the last view disappears. Rebuild from a complete snapshot after a
  gap. A rejected observation must not commit to the inventory. If already committed,
  stop using that view and rescan.
- Build a `Catalog` from the chosen single-output recipes. `preview` returns the ordered
  batches, surplus and concrete stock sources or a diagnostic. No stock changes on preview.
  Cyclic recipes are disabled, but their existing outputs remain available. Demand is
  aggregated before rounding each recipe to full batches.
- Use `preview` for combined source limits and index validity checks. The lower-level
  `Catalog::plan` takes a consistent free-count function and never selects slots.
  Binding claims, checking destination space and revalidation under the server lock are
  executor work (#43). A quote is insufficient authority to move items.

## Checks and measurement

From this directory with Rust, rustfmt and Clippy installed:

```sh
cargo fmt --all --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
cargo build --release --locked
cargo bench --locked --bench stock
```

On 2026-12-24, Windows x86-64, Intel Core i7-10750H, rustc 1.100.1 MSVC,
the optimized benchmark built **100,000 distinct variants** in 196.3945 ms.
Each had one slot with 63 items, four protected and two reserved. The benchmark
checks the count by reading a full page, then times 10,000 single operations per row
using `Instant`. The table gives the middle and 95th-percentile samples in nanoseconds.

| Operation | Median | p95 |
| --- | ---: | ---: |
| Alternate count on one slot | 800 | 1,000 |
| Update scattered slots, stride 7,919 | 3,700 | 4,500 |
| Seek and copy 32 totals | 2,200 | 2,700 |
| Preview three recipes sharing one stocked input, including source selection | 2,000 | 2,400 |

A second run sampled via Windows Process.PeakWorkingSet64 every 5 ms observed
115,785,728 bytes for the whole process, including the full-page allocation.
This is a local baseline with other tests running. It includes timer and allocation
overhead and excludes network, persistence, execution and engine ticks. The catalog
in this fixture has three recipes, not 100,000 recipes.
