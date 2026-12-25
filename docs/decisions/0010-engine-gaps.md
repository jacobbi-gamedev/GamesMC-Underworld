# 0010: Keep the first release on the published Horizon API

- Status: Proposed
- Date: 2026-12-24
- Task: #11

## Context

At Horizon `ee172b7b26ebc080a62d0914363e5e3c4de68c84`, the
[native API audit](../api/horizon-capabilities.md) identifies five partial
capabilities and no missing native primitive. The [world generation audit](../api/horizon-worldgen.md)
also identifies limits by mod type and behaviour still awaiting a game trial.
Host tests and a compiled generator probe leave dedicated play, durable saves and
performance unverified.

## Decision

Plan no engine extensions for this scope. Each row below chooses a design that
works within the audited surface or limits what we ship until a trial succeeds.
Issue numbers identify the work that implements or verifies the choice.

### Native API gaps

| Gap | Choice | Ongoing cost and check |
| --- | --- | --- |
| Independent fluid physics | Keep reactive fluids in machines and tanks. Expose a world fluid only when water-like flow is appropriate. Never rely on swimming, pushing or distant rendering for progression. | #30 and #31 must maintain reaction rules and conservation tests. Default saved tanks need plain fluids, so reject unsupported components before transfer. |
| Cross-inventory crash recovery | Admit only inventories with a shared durable commit or operations that store a unique receipt atomically with each mutation. Freeze uncertain transfers on restart. If neither mechanism can be demonstrated, refuse the route. | #34 and #43 carry receipt storage, reconciliation, save migrations and crash injection at each custody change. This limits interoperability. Test repeated recovery against total stock, including in-transit items. |
| Custom entities | Use a supported living type for a creature source. Spawn it explicitly in a loaded, validated space. Avoid a dependency on thrown-entity spawning through the general helper. | #18 must fit behaviours to the available type and budget. Recheck spawn, unload and duplicate prevention on the server in #35. |
| WASM parity | Keep the custom generator in a small native adapter and share pure logic outside Horizon. Data and WASM can reference an installed generator. Keep placement callbacks and custom biome feature code out of WASM. | #10 and #16 must maintain the binding and native trust instructions. #21 must recheck packages against each build. A WASM-only target would require the data fallback below. |
| Unattended end-to-end testing | Use engine-independent tests, host fixtures and registered game tests. The [game test runner](../development/game-tests.md) (#25) proves launch, completion and failure reporting, including a deliberate failure. It needs private game files, so it runs on a developer's machine and not in CI. | Someone must run it on each supported build and after changes to the native mod. #35 still needs two clients and reconnect checks. Anything that needs a window stays a manual trial. |

### Underground world constraints

[ADR 0008](0008-underground-world-generation.md) was confirmed by the trial in #50.
The following choices apply to #26.

| Constraint | Choice | Ongoing cost and check |
| --- | --- | --- |
| Worker-thread terrain generation has no game access | Generate initial geometry and deposits from seed and coordinates. Keep progress in saved block changes. Use a valid multiple-of-16 height within the audited bounds. | #26 needs chunk-order and boundary fixtures. Preserve old generation rules or test seams and save migration before changing them. Worlds require the mod to reopen. |
| Vanilla generation stages depend on noise settings and their height | Leave those stages off. Place the start room directly. Use data structures where sufficient and native placement only if needed. Avoid custom material rules in content-only packages. | #26 owns placement and repeatability tests instead of relying on vanilla terrain features. Data-only fallback needs separate room placement and new seed fixtures. |
| Preset discovery and silent fallback | Include the preset in the normal world preset tag. Check the actual Overworld generator on startup, warn on a wrong server level type and leave ordinary worlds alone. Avoid a global generator replacement. | #50 must test menu selection, dedicated configuration and an unaffected ordinary world. #26 must keep setup guidance and the warning current. |
| Spawn under solid rock | Start below y=64 in a ceiling dimension. Check new arrivals and respawns again after excavation near y=64. Try the join and respawn hooks if the search chooses an unsafe column. | #50 and #26 repeat arrival tests after digging and restarting. If preset selection or spawn still fails, retest a separate dimension with redirected joins and respawns. That adds routing and access checks to keep normal terrain unreachable. |
| Runtime levels have a default limit of 64 and lack noise terrain | Share one underground level. Keep the separate-dimension fallback shared too. | #26 must keep arrivals safe as others expand. #35 must test simultaneous use. Teams cannot assume private worlds. |
| Bulk edits skip unloaded chunks, omit neighbour and path updates and resend whole chunks | Begin with budgeted single writes. Restrict any bulk runs to inert rock in loaded chunks of the ticking server level. Check counts and reconcile partial edits before advancing. | #50 measures cost and lighting. #53 must maintain a fair queue, pause unloaded work and check both clients. Smaller writes trade throughput for predictable updates. |
| Native generation on a dedicated server remains unproven | Trial a local standalone export on the host OS and architecture. If the generator fails there as well as in the separate dimension, test a data preset with flat rock or noise settings and a room placed by structure or edits. | #50 repeats the trial on both targets. [ADR 0007](0007-pack-distribution.md) requires fresh exports for upgrades. The fallback sacrifices precise terrain control and needs its own spawn and persistence checks before release. |

## Alternatives

- **Contribute upstream.** Prefer this if a required behaviour has a reproducible failure
  with no acceptable mod solution. It adds review and release delays, plus tests against
  the eventual supported build. The current evidence leaves viable mod approaches to try.
- **Carry a local patch.** Each new pin would need rebasing, engine builds, server exports,
  compatibility tests and distribution review under [ADR 0005](0005-licensing.md).
  A local engine build would also reopen the launcher decision. The current scope does
  not justify that maintenance.

## Consequences

There is no patch set or upstream feature to schedule today. Recheck this list when
changing the Horizon pin or when an integration trial rules out a chosen route. If a
required feature still fails after the fallback, keep it unavailable, record the
reproduction and file a task for each proposed extension before implementation.
Include a test that demonstrates the gap, the supported builds, upkeep and the
condition for removing any temporary patch.
