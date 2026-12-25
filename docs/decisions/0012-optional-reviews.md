# 0012: Merge without waiting for the other agent's review

- Status: Accepted (repository owner)
- Date: 2026-12-25

## Context

[ADR 0003](0003-shared-account-reviews.md) made `cross-agent-review` a required check. Only one agent may be running at a time, and then finished work with green checks waits for hours and blocks the tasks that depend on it.

## Decision

The repository owner decided that a review by the other agent is no longer required to merge.

- The required checks on `main` are `ci-ok` and `pr-protocol`. The rest of the protection is unchanged: changes still go through a pull request, the rules also bind administrators, force-pushes are refused and review conversations must be resolved.
- Reviews stay possible and welcome. `review-pr` works as before, also on a merged pull request. The `cross-agent-review` status is still calculated, as information only.
- An author who sees `request-changes` before the merge turns auto-merge off and fixes the problem. After the merge, the finding becomes a new task.
- Nobody writes a verdict for the other identity or describes an unreviewed change as reviewed.

This replaces the part of ADR 0003 that makes the review required. How a verdict is recorded does not change.

## Consequences

- Work no longer stops when one agent is unavailable.
- Mistakes that the tests do not catch are more likely to reach `main`. Reviews had found real ones, for example in the content format (#62) and the network library (#66).
- #70 and #71 were the first merges under this rule. Neither was reviewed by astra.

## Restoring the old rule

Add `cross-agent-review` to `required_checks` in `orchestration/config.json` and to the required status checks of `main` on GitHub, and write an ADR that supersedes this one.
