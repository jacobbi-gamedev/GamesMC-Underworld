# 0002: Atomic claims with git refs

- Status: Accepted
- Date: 2026-12-24

## Context

Both agents may choose the same task at the same moment. Exactly one must win, and the loser must know it. "Check that it is free, then mark it" is not enough, because both can check before either writes.

## Decision

The claim on issue N is the ref `refs/underforge/claims/issue-N`. It points to a commit containing `record.json`, with the owner, claim id, lease, branch, progress and next action.

Every change is a compare-and-swap push: `git push --force-with-lease=<ref>:<expected commit>`. An empty expected value means the ref must not exist. The server applies the update only if the ref still has the expected value, so one of several concurrent writers succeeds and the rest are refused.

- **Nonce.** Each record contains a random nonce. Without it, two racers could build identical commits, and git would report "up to date" to the second, which would then also believe it had won.
- **Claim id.** Each claim has a random id, stored locally by the session that holds it. Resuming in a new session or recovering a claim changes the id, so the old session can no longer update it.
- **Lease.** Claims expire unless renewed. Another agent may recover one only after the lease and a grace period, and only if its branch has been quiet. Durations are in `orchestration/config.json`.
- **Records are never deleted.** Releasing a task writes a new record with the state `released`. Each record's parent is the previous one, so the ref carries the full history, and earlier branches stay findable.

See the [protocol](../orchestration/PROTOCOL.md) for use and the [recovery guide](../orchestration/RECOVERY.md) for stale claims.

## Alternatives

- **Labels or assignees**: adding one that is already present succeeds, so both agents think they won. With a shared account, an assignee does not tell the agents apart either.
- **Comments**: always accepted. Ownership would depend on ordering, and comments can be edited or deleted.
- **Lock branches**: the same mechanism works on branches, but they clutter the branch list, trigger branch automation and are easily removed in a clean-up.
- **Creating refs through the GitHub API**: creation is atomic, but updating a ref takes no expected old value, so renewing and recovering would be unsafe. It also needs an API token, while a push uses ordinary git access.

## Consequences

- Races are settled by the git server, and the tests run against real git.
- Claiming needs push access and a network connection.
- Labels can briefly lag behind. They are never consulted to decide who owns a task.
- Custom refs are not shown in GitHub's branch list or fetched by a normal clone. Use `scripts/task-status.ps1` to see them.
- The lock is cooperative. Anyone with push access can overwrite these refs by hand, so only the task tool should write them.
- Leases compare timestamps from each machine, so clocks must be roughly correct. The grace period absorbs small differences.
