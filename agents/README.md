# Agents

What Heel knows about one kind of agent is in files here that begin with its name, and that is what herdr's
`agent start --kind` calls it. All the rest only knows herdr, git and GitHub.

Heel is moving from shell scripts into its program, so for now a kind has two files:

- **`<kind>.rs`** is for the program: its models, and how to read its screen. `mod.rs` has the list of kinds, and says for each
  thing what it's for.
- **`<kind>.sh`** is for the scripts that haven't moved yet: how it's started, its conversations, and what of the above they need
  too. `load.sh` picks the file. It goes with the last of those scripts.

Only Claude Code (`claude`) works today, and no other agent has been tried. The tests use made-up ones (`tests/test-agents.sh`, and
`dashboard/src/tests/agents.rs`), which show that Heel goes by these files. They say nothing about any real agent. Another agent
could run leads and workers, but not the coordinator: see [what else is Claude Code's](#what-else-is-claude-codes).

## Adding one, for leads and workers

It takes its two files and two lines in `mod.rs`, and nothing else in Heel has to change. As the program knows the kinds, it has to
be built again: `dashboard/build.sh` does that in a clone of yours, and CI for everyone once it's on `main`. Two files dropped into
an installed Heel are not enough: `settings.sh set Agent <kind>` and the start of a lead refuse a kind that the program doesn't know,
and `quiet.sh` says so of a lead that already runs on one.

### In the program

Write `<kind>.rs` with a type that is an `Agent`, and look at `claude.rs` for how. In `mod.rs` it needs its line `mod <kind>;` and its
place in the list `ALL`. The compiler says what is missing. What has an answer in `mod.rs` can be left out.

| Name | What it's for |
|---|---|
| `kind` | what herdr and the setting `Agent` call it |
| `name` | what messages call it |
| `starts` | what it's started with for a lead or a worker, and what the user should know about that. The modes are `auto`, `manual` and `acceptEdits`. If it has no such mode, fail and say so: never start it with fewer checks than asked for. The model and the effort are the agent's own words, as the user wrote them: pass them on as they are, and leave out what is nothing, so that its own default counts. A worker shouldn't notify the user or ask them anything. The color is the project's `Message color`: ignore it if the agent has nothing like it. The file for its turns is for its hooks, if it has any: see [Hooks](#hooks) |
| `resumes` | what comes before that to go on with a conversation. It can be left out if the agent can't |
| `not_for_others` | the names in the environment that are only meant for a coordinator that runs on it, and are taken out before one starts another. It can be left out |
| `check` | what becomes of a model and an effort: `Runs::Yes` with what the user should know about them, such as that the model has no effort levels, or `Runs::No` with the reason if the agent has no such effort. Nothing is set then. Ask the agent itself, without a prompt, rather than keep a list here. `Runs::Yes` with nothing if it says so itself where the user sees it |
| `models`, `efforts` | those that the table of `heel settings` offers: the short names that stay current. Any other model can be typed there. Without them it offers only the default |
| `runs_as` | the model and the effort that it would run with now, given that model or none of its own, as the user has set the agent up. What it doesn't say stays empty. The table shows it after `default`. It can be left out |
| `shows_job` | whether that screen shows a background job still running. In doubt, yes: a missed one can get its worktree removed |
| `question` | the question that the screen shows, or none if it's anything else, such as an approval |
| `closes_question` | the key that closes a question without an answer |
| `was_told` | whether a session in that folder was given that text at that time, in seconds, or later, by the agent's own record of its conversations. A start that was killed right after it sent the brief goes by this. It can be left out: then, as in doubt, the brief is sent again |
| `pulls` | the pull requests that were opened or worked with in a conversation. If that can't be told, as when the conversation isn't there, fail: then its worktree stays. It can be left out if the agent doesn't note them |
| `least_compact` | only for what a coordinator runs on: the fewest tokens to compact at |

It asks the agent with what `dashboard/src/ask/` has, which ends it after a while.

### For the scripts

Write `<kind>.sh` with these, and look at `claude.sh`. What is in both files has to say the same: the tests in `claude.rs` run both.

| Name | What it's for |
|---|---|
| `agent_name` | as `name` |
| `agent_topic_args <lead or worker> <permission mode> <model, or nothing> <effort, or nothing> <folder> <message color, or nothing> <the file for its turns>` | as `starts`: sets `agent_args`. If it has no such mode, `die` and say so |
| `agent_check_model <model, or nothing> <effort, or nothing>` | as `check`: prints what the user should know, and fails with the reason if the agent has no such effort. Nothing is started then |
| `agent_clean_env` | as `not_for_others`: takes them out. `:` if nothing |
| `agent_shows_background_job` | as `shows_job`: succeeds if the screen on stdin shows one |
| `agent_question` | as `question`: prints the question that the screen on stdin shows, or fails |
| `agent_close_question` | as `closes_question` |
| `agent_was_told <folder> <since> <text>` | as `was_told`: succeeds if it was |
| `agent_pulls <conversation>` | as `pulls`: prints them, a line each: `owner/repo` and the number |

### With the real one

Then a project's leads and workers run on it with the setting `Agent`
(`settings.sh set Agent <kind>`, or `--shared set` for all projects). Agents already running aren't affected: each is
read by the kind herdr says it is.

Find out with the real agent, as the scripts can't make up for these:
- **Waiting.** Leads and workers wait for CI and each other with a background command
  whose end wakes them. An agent that isn't woken has to wait inside its turn.
- **Questions.** herdr has to show it as blocked while a question to the user is open.
- **Sandbox.** A lead commits in a linked worktree, whose git folder is outside it, pushes,
  uses `gh`, and reaches herdr's socket.
- **Instructions.** The skills are installed in `~/.claude/skills`, and `lead.md` and the
  briefs name Claude Code's tools, such as AskUserQuestion, and the repo's CLAUDE.md.

### Hooks

Claude Code runs a hook when a turn begins and ends. For leads and workers it writes down who began the turn, how it ended,
what still runs in the background and the last message: `skills/heel-watch/turn.sh` says in which form. An agent with
hooks of its own can have a script beside `hook.sh` that writes the same. With none, all works in a plainer way: the end
of a turn is what herdr sees on the screen, a lead's handover comes from `handover.sh` alone, nobody sends it back if
it forgets that, and one that was killed can look done. After a restart, herdr starts it again as it knows how, and nothing has it go on.

### Whose model it is

A model or an effort belongs to the agent it was written for, and never goes to another one. In the settings files, a line
that names no agent is Claude Code's: `- Worker model: sonnet`. One for another agent ends with its name:
`- Worker model: big (other)`. `settings.sh set` adds that name in a project whose leads and workers run on another agent, and
`settings.sh get` gives the value without it. Where the role runs on something else, it gives nothing and says so, and so does the
table. Only a kind that the program knows counts as a name, or the one that `Agent` already
says, as from an older Heel.

`Agent` is one setting for leads and workers together. The files leave room for a line like `Worker tool:` beside
`Worker model:` and `Worker effort:`, so that each role can have its own. What people have by then keeps its meaning.

## What else is Claude Code's

- **The coordinator and the general session** run only on Claude Code: they need Remote
  Control, a role as system prompt, and, if the project asks, compaction at a set size. How they
  are started and continued is in `claude.sh` too, and what it asks the user the first time (`agent_meet`). `heel` always uses
  that file. For the program, `claude-starts.rs` has how all of Claude Code's are started, `claude-meets.rs` what it asks the user the first
  time, and `claude-talks.rs` finds their conversations, and the sessions that have them open.
- **The usage pane** shows Claude Code's numbers only. The tokens come from its logs
  (`claude-logs.rs`), the plan limits from its status line (`dashboard/status-line.sh`).
- **`install.sh`** links the skills into `~/.claude`. The settings are in `~/.config/heel`, for any agent.
