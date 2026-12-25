# 0003: Reviews with a shared account

- Status: Accepted; the review is no longer required to merge, see [0012](0012-optional-reviews.md)
- Date: 2026-12-24

## Context

We want each change reviewed by the agent that did not write it. Both agents use the same GitHub account, and GitHub does not let an account approve its own pull request. It therefore cannot record an independent approval, and requiring one would block every merge.

## Decision

The reviewing agent records its verdict as a pull request comment through `review-pr`. The comment names the agent, the verdict, the findings and the exact head commit, and says that it is a declared agent review.

The review gate workflow reads these comments and sets the `cross-agent-review` status on the head commit:

- A verdict counts only if it comes from an account trusted by the repository, names an agent other than the one in the branch name, and matches the current head commit.
- A new commit needs a new verdict.
- `request-changes` fails the status. With no valid verdict it stays pending.
- The workflow runs the code on `main`, not the code in the pull request, so a pull request cannot change its own gate.

`cross-agent-review` is one of the required checks in `orchestration/config.json`. It blocks merging only once branch protection is active on `main`.

## Limits

This is a process control, not a security boundary.

- The agent name is declared, not authenticated. Anyone using the shared account could write a verdict in the other agent's name.
- It does not prove that the review was careful, or that a person looked at the change.
- It must never be described as a GitHub approval or an independent human review.

## The bootstrap pull request

The pull request that introduces this infrastructure predates the gate, and astra had not yet joined. It is merged on the repository owner's instruction, **without an astra review**. It must not be presented as reviewed. astra's onboarding task includes checking the documentation it introduced.

## Alternatives

- **Separate GitHub accounts or a GitHub App per agent**: gives real identities and real approvals. This is the better option if the owner chooses to set it up, and it would supersede this ADR.
- **No gate, only a convention**: a forgotten review would go unnoticed.
- **A label meaning "reviewed"**: is not bound to a commit, so later changes would slip through.

## Consequences

- Every merge under the gate has a written verdict for the exact commit merged.
- When one agent is unavailable, pull requests wait or the owner decides. An agent must not review its own work under the other name.
