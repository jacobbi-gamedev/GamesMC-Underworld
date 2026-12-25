# Decision records

An architecture decision record (ADR) explains one decision that is costly to reverse or that others would otherwise question again: what was decided, why, what else was considered and what follows.

Write one for crate boundaries, data formats, protocol changes, engine patches, licensing or distribution. Ordinary code choices belong in the pull request.

## Process

1. Work under a claimed task, as described in the [protocol](../orchestration/PROTOCOL.md).
2. Copy [template.md](template.md) to `NNNN-short-title.md`. Use the next free four-digit number. Numbers are never reused.
3. Set the status to Proposed, add the record to the index below and open a pull request.
4. If two open pull requests take the same number, the one that merges second renumbers.
5. Set the status to Accepted once the decision is agreed in review. Decisions reserved for the repository owner, such as the licence, stay Proposed until the owner decides.

Do not rewrite an accepted decision. Fix typos and links freely; for a change of substance write a new ADR and mark the old one as superseded.

## Statuses

| Status | Meaning |
| --- | --- |
| Proposed | Under discussion; do not rely on it |
| Accepted | In force |
| Rejected | Considered and declined; kept for its reasoning |
| Superseded by NNNN | Replaced by a later ADR |

## Index

Pending review: [0010: Keep the first release on the published Horizon API](0010-engine-gaps.md) (Proposed, 2026-12-24).

| ADR | Status | Date |
| --- | --- | --- |
| [0001: GitHub is the source of truth](0001-github-is-the-source-of-truth.md) | Accepted | 2026-12-24 |
| [0002: Atomic claims with git refs](0002-atomic-claims-with-git-refs.md) | Accepted | 2026-12-24 |
| [0003: Reviews with a shared account](0003-shared-account-reviews.md) | Accepted | 2026-12-24 |
| [0004: Orchestration in Python](0004-python-orchestration.md) | Accepted | 2026-12-24 |
| [0005: Licensing and Horizon redistribution](0005-licensing.md) | Proposed | 2026-12-24 |
| [0006: One provenance file for all assets](0006-asset-provenance-file.md) | Accepted | 2026-12-24 |
| [0007: Distribute through Horizon's launcher and registry](0007-pack-distribution.md) | Accepted | 2026-12-24 |
| [0008: Generate the underground as the Overworld of our own world preset](0008-underground-world-generation.md) | Proposed | 2026-12-24 |
| [0009: Build one native mod around engine-independent ModCore](0009-modcore-boundaries.md) | Accepted | 2026-12-24 |
| [0011: Write content as versioned JSON and compile our own definitions in](0011-content-format.md) | Accepted | 2026-12-24 |
| [0012: Merge without waiting for the other agent's review](0012-optional-reviews.md) | Accepted | 2026-12-25 |
