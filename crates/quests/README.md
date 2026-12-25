# Quest engine

The server records actions, checks prerequisites and awards credits. No menu or
game installation is needed. The sample graph starts at the reed and opens two
independent paths after the first wedge.

## Editing the graph

Each [quest file](../../mods/underforge/definitions/quest) defines one ID, such as
`underforge:first_wedge` for `first_wedge.json`. Follow the [common rules](../../docs/api/content-format.md#common-rules).
All five fields are required.

| Field | Meaning |
| --- | --- |
| `format` | Integer 1 |
| `requires` | Distinct full quest IDs, all required. An empty list means available from the start |
| `event` | One of `gather_fibre`, `craft_wedge`, `craft_bar`, `weave_strand` |
| `count` | Required units of the event, 1 through 4,294,967,295 |
| `reward` | Credits earned on claim, same range as count |

Run from the root and commit the generated table with the JSON.

```sh
python scripts/generate_quests.py
python scripts/generate_quests.py --check
python -m unittest discover -s tests/quests
cargo test --locked -p underforge-quests
```

The generator visits quests from roots only after every prerequisite has been reached.
Missing parents, cycles, descendants blocked by cycles and unknown event types fail
validation. This proves structural reachability assuming each listed event can occur.
The [progression check](../../docs/development/progression.md) shows whether it can: `EVENTS`
in the generator names the item behind each event, and that item must be reachable.
Until the shared content crate lands, the generated table lives beside the engine. Keep a single copy when
integrating with [ADR 0011](../../docs/decisions/0011-content-format.md).

## Server contract

Build `Catalog::generated()?` once. For a new authenticated player in a world,
use `catalog.start(player_id)`. Serialize changes for that world and player.
Feed `record(sequence, event, amount)` committed actions in contiguous order
starting at 1. Count units produced, never client predictions. A replay returns
false. A gap fails. An event advances only quests available before the action.
Completion unlocks children immediately. Claiming is optional and pays once.
Credits are a cumulative counter, with no external inventory grant.

Persist the whole `save()` string atomically before acknowledging a change. Use
`catalog.load(player_id, saved)` to restore. The server must protect save integrity
and keep worlds separate. Disk transactions, UI and game event hooks remain
integration work.

### When a save cannot be loaded

`load` only reads the text. On an error it returns no player and changes nothing.
The adapter must then keep the stored text exactly as it is, log the error and leave
quests off for that player. Never call `start` instead and save over the old text:
that would lose progress and allow rewards to be paid again.

## Changing quests after a release

A save made with another quest table still loads. Progress is matched by quest ID, so
[never rename or reuse a shipped ID](../../docs/api/content-format.md#common-rules).

| Change | What happens to an older save |
| --- | --- |
| Quest added | It starts empty |
| Quest removed | It is no longer shown and cannot be claimed. Its row stays in the save unchanged and is used again if the quest returns. Credits stay |
| Count lowered | Progress that reaches the new count completes the quest on load. It can be claimed once |
| Count raised | An uncompleted quest keeps its count and continues. A completed one stays completed |
| Prerequisite added or changed | Progress is kept. The quest advances only while all its prerequisites are complete. A completed quest stays completed and can be claimed |
| Reward changed | A claimed quest keeps the amount that was paid. An unclaimed one pays the new reward |
| Event changed | The count is kept and the new event continues it. For a different goal, use a new ID |

A completed quest stops counting, so its count can be below a raised requirement.
Show it by `completed`, not by comparing counts. Completion found on load is permanent
from the next `save()`.

An older build with the same save version follows the same rules. It keeps rows of
quests it does not know.

## Save format

Version `UFQ2` is text. Fields are separated by tabs and every line ends with a newline.
This player has completed the first quest and claimed its 1 credit:

```text
UFQ2	<fingerprint>	41	1	1	4
underforge:first_bar	0	0	0	0
underforge:first_strand	0	0	0	0
underforge:first_wedge	0	0	0	0
underforge:reed	3	1	1	1
```

- Header: version, fingerprint, player ID, sequence, credits, number of rows.
- Row: quest ID, count, completed, claimed, amount paid. Rows are sorted by ID.

The fingerprint names the table that wrote the save. It is information for people and
is not checked.

| Refused | Error |
| --- | --- |
| Any other version | `UnsupportedVersion` |
| Another player's save | `WrongPlayer` |
| Missing final newline or a wrong number of rows, so a save cut off anywhere | `InvalidSave` |
| Repeated or unsorted rows, invalid IDs, wrong fields, numbers that are too large | `InvalidSave` |
| Completed with count 0, claimed but not completed, claimed without payment, payment without claim | `InvalidSave` |
| Progress while the sequence is 0 | `InvalidSave` |
| Credits that differ from the sum of all amounts paid, including removed quests | `InvalidSave` |

Three older checks are gone because a table change can cause each case: an unknown or
missing ID, a count above the required one, and progress on a locked quest. There is no
checksum. A changed ID or count that still looks valid cannot be detected.

`UFQ1` was never released. It is refused with `UnsupportedVersion`, not converted.
