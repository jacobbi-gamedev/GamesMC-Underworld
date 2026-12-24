# Recovery recipes

Start with `python scripts/uf.py task-status --issue N`. The claim record is the truth; labels are not.
The rules behind these recipes are in [PROTOCOL.md](PROTOCOL.md). Set `UNDERFORGE_AGENT` or pass `--agent` first.

## The session ended, same clone

```
python scripts/uf.py resume-task
```

This renews the lease and prints the notes and the worktree path. Uncommitted files are still there. If you hold several
claims, add `--issue N`.

## New clone or new machine

```
python scripts/uf.py resume-task --issue N --adopt
```

Only do this when the old session is gone, because it is locked out. The new worktree starts from the pushed branch.
Work that was never pushed exists only in the old clone.

## The lease expired

- **Nobody took the task:** run `resume-task`. The claim is still yours.
- **The other agent recovered it:** stop, and do not push. If you have useful unpushed work, tell the new owner
  on the issue. Then run `resume-task` or `claim-task` for something else.

## The other agent is gone

Ask on the issue. When the lease has been expired for more than 60 minutes and the pushed branch has had no commit for
240 minutes:

```
python scripts/uf.py resume-task --issue N --recover
```

Read `previous_branch`, `progress` and `next_action` in the output. If the command refuses
because of an open PR, review it, or close it if it is abandoned. Otherwise wait; there is no override. If the old PR is already merged, see below.

## Interrupted between push and PR

Run `request-review` again with the same options. It updates an open PR or creates a missing one.

If it said that opening the PR needs `gh auth login`, the branch is already pushed. Log in, then run it again.

If the PR exists but auto-merge or the review request is missing, running it again repeats those steps too.

## Merged but not completed

From the main clone:

```
python scripts/uf.py complete-task --issue N
```

In a new clone, run `resume-task --issue N --adopt --no-worktree` first.

If the claim belongs to the other agent, leave it. The merge has closed the issue, so dependent tasks are not held up, and
the leftover claim is harmless. Recovery refuses it on purpose, because the work is already on `main`.

## A label is wrong

```
python scripts/uf.py sync-backlog
```

The scheduled workflow does the same. If a task released with a blocker is no longer blocked, run
`python scripts/uf.py update-task --issue N --status ready`.

## PowerShell cannot find gh

An open terminal or desktop app may still have the PATH from before GitHub CLI was installed.
If `Get-Command gh` fails, check the standard Windows installation in the current shell:

```powershell
if (Test-Path -LiteralPath 'C:\Program Files\GitHub CLI\gh.exe') {
    $env:Path += ';C:\Program Files\GitHub CLI'
    gh auth status
}
```

If the expected account is active, retry the original command. Restart the parent app to pick up
an updated system PATH in new shells. The task tool also checks this installation directly,
so it can work even when PowerShell cannot resolve `gh`.

## Git cannot open FETCH_HEAD in a linked worktree

Run `git rev-parse --absolute-git-dir` and `git rev-parse --path-format=absolute --git-common-dir`.
Both locations may be outside the visible working directory. Use an environment with permission
to write the clone's Git metadata and create sibling task worktrees. If a claim was interrupted,
check `task-status --issue N --verify` and resume a claim you own before trying to claim again.

## gh is not logged in

Commands that write to GitHub fail with a message that mentions `gh auth login`. The owner must log in or provide
`GH_TOKEN`; an agent must not ask for the token in chat or store it in the repository. Then repeat the command.

A `note: GitHub labels/comments not updated` message means the claim change itself succeeded. Sync repairs the label, but
not the comment.

## Lost a race

`was changed by another writer` or `was just claimed by` means someone else changed the claim first.

- **While claiming:** run `claim-task` again, or choose another task from `next-task`.
- **While renewing or releasing your own task:** run `task-status --issue N --verify`. If you still own it, repeat the
  command. If not, stop work on it.

`the backlog is being changed by someone else` means the backlog lock is held. Try again in a few minutes; an abandoned
lock expires after 10 minutes.

## Claimed, but there is no worktree

Run `resume-task --issue N`. If it says the directory already exists and is not the right worktree, check that directory
for unsaved work and move it away.

## Git cannot create the task branch

`cannot lock ref 'refs/heads/agent/astra/issue-N-...'` means that a local branch is named exactly `agent/astra` (or
`agent/claude`). Git cannot store a branch and a folder under the same name. In the worktree that uses it, run
`git branch -m astra-home`, then `resume-task --issue N`.
