---
name: cleanup
description: "Remove the herdr worker worktrees of a repo once nothing is open in them, so they don't pile up. Use as a coordinator after each merge, when a worker finishes, at start, after a restart or compaction, and when reporting to the user."
---

# Cleanup

A worker's worktree stays only while something is open in it:

- a pull request it shepherds;
- a worker still working;
- uncommitted files;
- a question, review or decision that waits on the user.

Once nothing is open, remove it without asking. The user should never have to
clean up after the agents.

## How

From inside the repo (your own worktree is fine):

```bash
<skill dir>/sweep.sh
```

It lists each worker worktree with a verdict:

| verdict | meaning | what to do |
|---|---|---|
| `done` | everything is in the default branch, or in its merged pull request | remove it, unless something from it still waits on the user |
| `keep` | an open pull request, a working worker or its background job, uncommitted files, or a branch with nothing committed yet | leave it |
| `ask` | commits in no merged pull request, like a pull request closed without merging | ask the user before removing it |

Then remove the `done` ones that wait on nothing:

```bash
<skill dir>/sweep.sh --remove <workspace id> [<workspace id>...]
```

It checks each one again first, and removes only those still `done`. Removing
one closes its workspace, every tab in it and its workers. It also deletes the
local branch (`git branch -d`, which refuses unmerged work) and the remote one.

The script only knows what git, GitHub and herdr know. Whether a worker's
question, design or report still waits on the user is your call: name only the
worktrees that wait on nothing.

## When

Check after each merge, each time a worker finishes, at each start, after a
restart or a compaction, and whenever you report to the user. That way it
happens on its own, often enough.

Never touch the main checkout, your own worktree, another coordinator's or the
general session's (labelled `general`), or another repo's worktrees.
The script never lists them.

Requires `herdr`, `jq`, `git` and `gh`.
