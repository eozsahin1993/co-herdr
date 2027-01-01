---
name: heel-cleanup
description: "Remove the worktrees of a repo's topics once nothing is open in them, so they don't pile up. Use as a coordinator after each merge, and at each start, restart or compaction, where it also starts the hourly cleanup."
user-invocable: false
---

# Cleanup

A topic's worktree stays only while something is open in it:

- its pull request;
- a tab whose agent, the lead or a worker, still works or is blocked;
- uncommitted files;
- another branch that its lead has gone on with, until that is merged too;
- something that its lead waits for from you, or was in the middle of;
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
| `keep` | an open pull request, or one based on its branch, a working or blocked agent, a background job, a pane that shows nothing, uncommitted files, a hold, a branch with nothing committed yet, a pull request that its lead has open from another branch, or what a worker's hook had to write down is missing or can't be read. Or it's a `read` with two things at once: its conversation names an open pull request, and the lead isn't through or the user has the last word | leave it. The last two go once they are settled, as the line says. Look at a pane that shows nothing, and close it if nothing runs there |
| `read` | its branch is merged, but its lead waits for you or was cut off, the user wrote to it or a worker since you did, it has commits in another branch that isn't merged, or its conversation names an open pull request from another branch | read the whole line, and what the lead says, with `wait-agent.sh <lead> --now` of the heel-watch skill. That says nothing of what the user wrote to a worker: the line does. If it has more to do, tell it, and leave it. If all is settled, remove it by its name. Its other branches stay |
| `ask` | commits in no merged pull request, like a pull request closed without merging. Or nobody can tell whether its lead has another one open, as when its conversation is gone. Or a commit or a changed file that is only in a temporary folder of its sessions, such as a clone they tried something in | ask the user before removing it: only `--drop` does that, as below |

Below the list, and after a removal, it prints the topics that can go on or start now (`go`, `ask`, `start`): the
heel-watch skill says what to do with those.

Then remove the `done` ones that wait on nothing:

```bash
<skill dir>/sweep.sh --remove <topic> [<topic>...]      # its workspace id, its label or its branch
```

It checks each one again first, and removes only those still `done` or `read`. Naming one that is `read`
says that you have read it. If the user wrote there after the list or `--check` last told you, it stays, and the
result says what is new: settle that, then name it again. Removing
one closes its workspace, every tab in it and its agents. It also deletes the
local branch and the remote one, and the temporary folders of its sessions, and says how much that freed. One of these
that is in use stays and is named, and a later round takes it. For one that stays for another reason, ask the
user, and only if they say so, delete it with `rm -rf` and its full path.

The script only knows what git, GitHub and herdr know. Whether something still
waits on the user is your call: read the lead's last messages, and name only the
worktrees that wait on nothing.

## When the user types /heel cleanup

In your chat, it means every finished topic, or the one they name:

1. Without a name, take the list and remove the `done` ones that wait on nothing, as above. With a
   name, `sweep.sh --check <topic>` says whether it's `done`. If so, remove it the same way. If it adds a
   "but", that is a `read`: tell them what it says, and ask first.
2. Say in a few lines what was removed, and what you left with the reason for each. Without a name, don't
   ask about the others.
3. If the one they named isn't finished, `--check` also says what dropping it would lose. Show all of that,
   and ask with the AskUserQuestion tool whether to keep it or drop it. Only if they choose to
   drop it, run this with the state that `--check` printed:

```bash
<skill dir>/sweep.sh --drop <topic> <state>
```

It leaves the topic alone if anything changed since, or if it's still in use: an agent in it works or is
blocked, or another pull request is based on its branch. Then say so. If the user wrote to an agent there and nobody has dealt with that,
a line of the result says it: tell them. `--drop` is only for a topic whose loss
the user has just agreed to.

In a lead's chat, `/heel cleanup` cleans up that topic without you. Its name is then gone from the
list, and a wait on it ends with `gone`.

## When

```bash
<skill dir>/sweep-loop.sh
```

Run this at each start, restart and compaction, in the foreground: it returns at
once. From then on it removes what's `done` every hour, without waking you or
costing tokens, until your session ends. Starting it again is harmless: only
one sweeps per repo, and a second coordinator's stands by and takes over when the
first session ends. It leaves alone any worktree with an agent that is working,
blocked or in a state herdr can't tell, and everything marked `read` or `ask`. A failed
round is tried again at the next. What it did is in
`~/.config/heel/state/<project>.sweep.log`.

Don't replace it with a scheduled prompt, and don't run it with
`run_in_background`: on some accounts, Claude Code wakes the model to check on a
background command that stays silent.

A lead that asked something shows as blocked, so its worktree stays. So does one that
handed over as answered or stuck, until you name it. The loop
can't see every talk where the user has the next word. Leads put a hold on their
branch for that, and take it off after. Set one yourself for anything else worth
keeping, and take off one that was left behind:

```bash
~/.claude/skills/heel-watch/topic.sh <branch> hold '<why>'
~/.claude/skills/heel-watch/topic.sh <branch> release
```

Sweep yourself after each merge, and at each start, restart and compaction.

Never touch the main checkout, your own worktree, another coordinator's or the
general session's (labelled `general`), or another repo's worktrees.
The script never lists them.

Requires `herdr`, `jq`, `git` and `gh`.
