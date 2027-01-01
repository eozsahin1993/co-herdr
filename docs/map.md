# A map of the code

For someone who hasn't read it: which part does what, who calls whom, and which files the sessions talk through. What Heel does for
you is in [How it works inside](how-it-works.md), and how to change it in [Working on Heel](developing.md).

## The parts

Heel is instructions for agents, shell scripts that those run, and one program in Rust, which draws the panes and knows the
settings. The scripts are [moving into that program](developing.md#moving-a-script), one after another. One that is all in there
still has its old path, as a link to `bin/starter.sh`, which runs the program's command of that name: `quiet.sh` is `heel quiet`.

| Where | What it does | Who runs it |
|---|---|---|
| `bin/heel` | the command: hands on to the program, which starts a coordinator, brings one back and so on, or to a script, as for `update` | you, and herdr's key |
| `roles/`, `skills/*/SKILL.md` | what an agent is told | the agents read them |
| `skills/heel-kickoff/` | starts leads and workers, and keeps the queue | the coordinator, and a lead for its workers |
| `skills/heel-watch/` | waits for turns and CI, hands over, keeps what you said of a topic, and says whether it may be merged | the coordinator and the leads. `hook.sh`: Claude Code, at each turn |
| `skills/heel-review/` | gives a reviewer the diff, and keeps the verdict | the reviewer. `hook.sh`: Claude Code, when it ends |
| `skills/heel-cleanup/` | removes worktrees with nothing open in them | the coordinator, and each hour by itself |
| `bin/guard.sh` | refuses a coordinator changes, and a merge without a yes | Claude Code, before each tool of a coordinator |
| `bin/before.sh` | what Claude Code's hooks go on with while the program is missing | `guard.sh` and both `hook.sh` |
| `agents/` | all that is special about Claude Code: how it's started, its hooks, its models, its screen, its log, its theme | the program |
| `dashboard/*.sh` | gets or builds the program, and calls it for the panes, the status line and herdr's sidebar | `bin/heel`, `install.sh` |
| `dashboard/src/` | the program: `heel report`, `usage` and `settings`, herdr's bar, `settings.sh`, and the scripts that have moved | the panes, every script that needs a setting, and the scripts that have moved |
| `install.sh`, `get.sh` | install | you |

For one topic, that goes like this:

```
coordinator ── start-lead.sh ──> lead ── start-worker.sh ──> workers
     │                            │
     │                            ├─ hook.sh writes down each turn      ─┐
     │                            ├─ review.sh keeps the review          ├─ files, below
     │                            └─ handover.sh writes what it hands over ─┘
     ├─ tell-agent.sh tells it more, and whether it has read that
     ├─ listen.sh waits for all leads at once, and prints that. wait-agent.sh does it for one
     ├─ topic.sh writes down what you said of it
     └─ may-merge.sh looks at all of it, and guard.sh lets the merge through
```

## The files that sessions talk through

No session sends another one a message when it's done. Each writes down what is so, and the other one looks. So these files count
most: sessions of an older and of a newer Heel use them at the same time, during an update. `state/` is `~/.local/state/heel/`.

| File | What's in it | Written by | Read by |
|---|---|---|---|
| `turns/<agent>.json` in the worktree's own git folder | an agent's last turn: who began it, how it ended, what it still waits for, what it handed over, and what it was told and hasn't read. `turns/<agent>.json.unknown.…` beside it, or alone, is a mark: something couldn't be written down, or waits for the program, so nobody knows | `hook.sh`, `handover.sh`, `wait-agent.sh`, `listen.sh` and `tell-agent.sh`, which `start-lead.sh` sends the brief with, all with `ask/turns.rs` | the same five, and `may-merge.sh`, `quiet.sh`, `start-lead.sh`, `sweep.sh` and the report |
| `heel-listen.json` in the repo's git folder | what `listen.sh` has told of each lead, for which branches' CI it waits, and its last news. `heel-listen.lock` beside it is the lock of the one that runs | `listen.sh` | the same |
| git's settings, `branch.<branch>.coord…` | what is so of a topic: held, you review it or said it can be merged, it waits for another one, which commit was reviewed, when the coordinator was last told what you wrote there | `topic.sh`, `review.sh`, `waiting.sh` for how the wait stands, and `sweep.sh` for what it told | the same four, `may-merge.sh`, `quiet.sh`, `handover.sh`, `hook.sh`, the report |
| `state/queue.<id>.json` | the topics that wait for a place, each with its brief | `queue.sh`, `start-lead.sh`, both with `ask/queue.rs` | the same, and the report |
| `state/reviews/<id>.json` | a review that runs, and its verdict until git has it. That of a final check stays a while, for a later no | `review.sh` and the review's `hook.sh`, both with `ask/reviews.rs` | the same two |
| `state/back-<conversation>.lock`, a link that leads nowhere | which process a restart of herdr has brought that conversation back in, for as long as it runs. So it doesn't open twice | `heel resume --back`, with `ask/lock.rs` | the same |
| `state/may-merge/<commit>` | the yes for a merge, good for ten minutes | `may-merge.sh` | `guard.sh` |
| `heel-sweep` in the repo's git folder, a link that leads nowhere | which loop does the hourly cleanup, and for which session | `sweep-loop.sh` | the same |
| `state/<project>.sweep.log` | what was cleaned up without anybody looking | `sweep-loop.sh`, and `cleanup.sh` once the lead's turn is over | you, and the coordinator |
| `state/temp-folders.json` | topics that are gone, and whose sessions' temporary folders aren't all deleted yet | `sweep.sh` | the same |
| `state/limits.json` | the plan limits, as `shared/limits.rs` has them | `status-line.sh` of every session | the usage, herdr's bar |
| `settings.md`, `projects/<repo>.md` in `~/.config/heel/` | your settings and rules | only the program | only the program: a script asks `settings.sh` |

herdr knows the rest: which workspaces, tabs and agents there are, and whether an agent works, waits for you or is done. While a
review runs, the lead's pane there has a label `review_<id>`.

## The program

`dashboard/src/main.rs` is the list of what it's called for, with a line for each, and `pane.rs` opens a pane and keeps it
drawn. The rest is in folders, and each may know only some of the others: `dashboard/tests/sources/windows.rs` finds what goes
against that.

| Folder | What it does | May use |
|---|---|---|
| `ask/` | asks herdr, git and GitHub, with a time limit, and says what failed. Nothing else does. It reads and changes the files `turns/`, `state/queue.<id>.json` and `state/reviews/` too, and starts what goes on beside the program | `shared/`, and what is small and for all: `system.rs`, `text.rs`, `time.rs`. Where Heel's files are is in `installed.rs` |
| `shared/` | what they answer, and what is in those files, as types: a topic, its agents, its pull request, its CI, a turn, a handover, the plan limits | nothing that asks |
| `report/`, `usage/`, `settings/` | a window each: `data` asks and saves, `logic` decides, `view` draws | `data`: `ask/` and `logic`. All three: `shared/` |
| `get/`, `quiet/`, `listen/`, `hook/`, `handover/`, `watch_ci/`, `queue/`, `start/`, `lead/`, `order/`, `review/`, `sweep/`, `hourly/`, `cleanup/`, `topic/`, `waiting/`, `may_merge/`, `status_line/`, `guard/`, `help/`, `layout/`, `show/`, `herdr_config/`, `install/`, `version/`, `update/`, `uninstall/` | a script each that has moved, with the same three: its `view` is what it prints | the same, and each other's `data` and `logic` |
| `repo.rs` | the repository that a script runs in: what is set for it, its worktrees, and who is busy there | `ask/`, `agents/` and the settings |
| `coordinator.rs` | which coordinator a workspace or a folder is of, its own pane, and where it works | `ask/`, `agents/` and `shared/` |
| `agents/`, beside `dashboard/` | what is special about each kind of agent, with a list of them in `mod.rs`: how it's started, its models, how its screen is read, its conversations. [How to add one](../agents/README.md) | `ask/` |
| `ui/` | what the views draw with: lines, colors, the mouse, the terminal | only the terminal |
| `tests/` | the made-up world of the tests. Its herdr, GitHub and Claude Code, in `stand_in/`, are those of the shell tests in `tests/` too. `real_git.rs` lays out the real git there, for the few that need it. `agents.rs` has made-up kinds of agents | |

A look of the report, for example: `report/data/looks.rs` has `ask/herdr.rs` list what's open, which gives `shared/topic.rs` its
topics. `report/logic/` makes of each what it's at and whose turn it is, and `report/view/` draws a row of that.
