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
Checking the game's recipes and sources belongs to #32. Until the shared content
crate lands, the generated table lives beside the engine. Keep a single copy when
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
`catalog.load(player_id, saved)` to restore. The tab-separated UFQ1 header contains
the quest fingerprint, player ID, sequence and credits. Sorted rows hold ID, count
and claim flag. On failure preserve the original save. Catalog changes require
an explicit migration before loading existing worlds. The fingerprint detects a
different quest table. The server must protect save integrity and keep worlds
separate. Disk transactions, UI and game event hooks remain integration work.
