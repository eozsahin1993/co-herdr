---
name: coh-cleanup
description: "Remove the worktrees of a repo's topics once nothing is open in them, so they don't pile up. Use as a coordinator after each merge, and at each start, restart or compaction, where it also starts the hourly cleanup."
user-invocable: false
---

# Cleanup

A topic's worktree stays only while something is open in it:

- its pull request;
- a tab whose agent, the lead or a worker, still works or is blocked;
- uncommitted files;
- a talk between the user and its lead, or anything else that waits on the user.

Once nothing is open, remove it without asking. The user should never have to
clean up after the agents.

## How

From inside the repo (your own worktree is fine):

```bash
<skill dir>/sweep.sh
```

It lists each topic's worktree with a verdict:

| verdict | meaning | what to do |
|---|---|---|
| `done` | everything is in the default branch, or in its merged pull request | remove it, unless something from it still waits on the user |
| `keep` | an open pull request, a working or blocked agent, a background job, uncommitted files, a hold, or a branch with nothing committed yet | leave it |
| `ask` | commits in no merged pull request, like a pull request closed without merging | ask the user before removing it |

Then remove the `done` ones that wait on nothing:

```bash
<skill dir>/sweep.sh --remove <workspace id> [<workspace id>...]
```

It checks each one again first, and removes only those still `done`. Removing
one closes its workspace, every tab in it and its agents. It also deletes the
local branch (`git branch -d`, which refuses unmerged work) and the remote one,
unless an open pull request is based on it.

The script only knows what git, GitHub and herdr know. Whether something still
waits on the user is your call: read the lead's last messages, and name only the
worktrees that wait on nothing.

## When

```bash
<skill dir>/sweep-loop.sh
```

Run this at each start, restart and compaction, in the foreground: it returns at
once. From then on it removes what's `done` every hour, without waking you or
costing tokens, until your session ends. Starting it again is harmless: only
one sweeps per repo, and a second coordinator's stands by and takes over when the
first session ends. It leaves alone any worktree with an agent that is working,
blocked or in a state herdr can't tell, and everything marked `ask`. A failed
round is tried again at the next. What it did is in
`~/.claude/co-herdr/state/<project>.sweep.log`.

Don't replace it with a scheduled prompt, and don't run it with
`run_in_background`: on some accounts, Claude Code wakes the model to check on a
background command that stays silent.

A lead that asked something shows as blocked, so its worktree stays. The loop
can't see a talk where the user has the next word. Leads put a hold on their
branch for that, and take it off after. Set one yourself for anything else worth
keeping, and take off one that was left behind:

```bash
git config branch.<branch>.coordHold true
git config --unset branch.<branch>.coordHold
```

Sweep yourself after each merge, and at each start, restart and compaction.

Never touch the main checkout, your own worktree, another coordinator's or the
general session's (labelled `general`), or another repo's worktrees.
The script never lists them.

Requires `herdr`, `jq`, `git` and `gh`.
