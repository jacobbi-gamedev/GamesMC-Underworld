# 0006: One provenance file for all assets

- Status: Accepted
- Date: 2026-12-24
- Task: #3

(0005 is in use by the open licensing task.)

## Context

Every asset needs a recorded origin that CI can check. Assets will come from two agents and from people, and may
later sit in several mod folders. The repository's licence is still the owner's decision.

## Decision

`assets/provenance.json` holds one entry for every asset, wherever it is. `check-repo` compares it with the files in the
repository, including a SHA-256. Our own work has the licence `pending` until the owner decides. The format is in
[docs/design/provenance.md](../design/provenance.md).

## Alternatives

- **A side file next to each asset**: no merge conflicts, but it doubles the number of files and they could end up in
  packages.
- **Metadata inside the asset**: not possible for every format, and editors drop it.
- **Git history only**: shows who committed a file, not where it came from or under which licence.

## Consequences

Any changed asset fails CI until its entry is looked at again. Two tasks that add neighbouring assets can get a merge
conflict in the file; keeping both entries, sorted, resolves it. If that becomes frequent, one file for each mod is
the next step. When the licence is chosen, the `pending` entries are updated in one change.
