# Running the tools and workers

## Requirements

- git, with push access to this repository. Claims are pushed to `refs/underforge/*`; changes to `main` go through PRs only.
- Python 3.10 or newer. No packages are needed.
- GitHub CLI logged in with `gh auth login`, or a token in `GH_TOKEN` (`GITHUB_TOKEN` also works). Keep tokens out of the
  repository.

## Two ways to run a command

```
python scripts/uf.py task-status --issue 12
```

```powershell
.\scripts\task-status.ps1 --issue 12
```

On Linux, `sh scripts/uf.sh task-status --issue 12` also works. The wrappers take the same options, including
`--agent`. They exist for `next-task`, `claim-task`, `task-status`, `renew-claim`, `release-task`, `complete-task`,
`sync-backlog`, `create-task`, `update-task`, `request-review`, `review-pr` and `resume-task`.

These commands have no wrapper:

| Command | Use |
| --- | --- |
| `check-repo` | Checks required files, links, wrappers, the backlog file, [asset records](../design/provenance.md), and scans for credentials |
| `validate-pr --pr N` | The `pr-protocol` check |
| `review-gate --pr N` | Sets the `cross-agent-review` status, which is information only; run by CI |
| `configure-repo` | Prints the planned protection of `main`. `--apply` sets it and is an owner decision |

`sync-backlog --seed` creates issues from `orchestration/backlog.json` that do not exist yet. CI runs it.

### Quotes in Windows PowerShell

Windows PowerShell 5.1 mangles double quotes inside arguments to native programs. The wrappers in `scripts/*.ps1` escape
them, but `python scripts/uf.py ...` typed directly is affected. For long text, or quotes without a wrapper, write a UTF-8 file outside the worktree and use the file option:

| Command | File options |
| --- | --- |
| `renew-claim` | `--progress-file` |
| `create-task` | `--goal-file` |
| `request-review` | `--summary-file`, `--tests-file` |
| `review-pr` | `--findings-file` |

Other options have no file form. Keep them short.

## Unattended runs

Nothing is scheduled to start an agent. The only scheduled job is the `Sync backlog` workflow, which repairs
labels and creates missing seed tasks. Someone must start each worker.

Set the identity, then give the worker its prompt from the main clone. Unattended runs also need tool permissions,
which the owner chooses.

### Claude

Claude Code has a non-interactive print mode, `claude -p`. Its presence was checked locally with version 2.1.341.

```powershell
$env:UNDERFORGE_AGENT = 'claude'
Get-Content -Raw docs/orchestration/prompts/claude-worker.md | claude -p
```

### Astra

The documented non-interactive interface of the Codex CLI is `codex exec`. The CLI was not installed on the
bootstrap machine, so **no unattended Astra run has been tested**.

```powershell
$env:UNDERFORGE_AGENT = 'astra'
Get-Content -Raw docs/orchestration/prompts/astra-worker.md | codex exec -
```

This command is untested; check it against `codex exec --help`. On 2026-12-24 the local model cache of the Codex desktop
app listed `gpt-6.3-astra`, `gpt-6.2-astra` and `gpt-6-astra`. Access depends on the account and the CLI version.

Run one worker per identity at a time. See [PROTOCOL.md](PROTOCOL.md#limits).

## What cannot be automated

- Logging in to GitHub, Claude Code or Codex.
- Choosing the project's licence.
- Granting permissions and approving changes to repository protection.
- Publishing a release: CI prepares a draft, a person publishes it.
