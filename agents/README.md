# Agents

What co-herdr's scripts know about one kind of agent is in one file here, `<kind>.sh`,
named as herdr's `agent start --kind` calls it. `load.sh` picks the file. The rest of the
scripts only know herdr, git and GitHub.

Only Claude Code (`claude`) works today, and no other agent has been tried. The tests use a
made-up second one (`tests/test-agents.sh`), which shows that the scripts go by these files. It
says nothing about any real agent. Another agent could run leads and workers, but not the
coordinator: see [what else is Claude Code's](#what-else-is-claude-codes).

## Adding one, for leads and workers

Write `<kind>.sh` with these, and look at `claude.sh` for how:

| Name | What it's for |
|---|---|
| `agent_name` | what messages call it |
| `agent_topic_args <lead or worker> <permission mode> <model, or nothing> <effort, or nothing> <folder> <message color, or nothing> <the file for its turns>` | sets `agent_args`, what it's started with. The modes are `auto`, `manual` and `acceptEdits`. If it has no such mode, `die` and say so: never start it with fewer checks than asked for. The model and the effort are the agent's own words, as the user wrote them: pass them on as they are, and leave out what is nothing, so that its own default counts. A worker shouldn't notify the user or ask them anything. The color is the project's `Message color`: ignore it if the agent has nothing like it. The last one is for its hooks, if it has any: see [Hooks](#hooks) |
| `agent_check_model <model, or nothing> <effort, or nothing>` | prints what the user should know about them, such as that the model has no effort levels. Fails, and prints why, if the agent has no such effort: nothing is started or set then. Ask the agent itself, without a prompt, rather than keep a list here. `:` if it says so itself where the user sees it |
| `agent_models`, `agent_efforts` | the models and the efforts that the table of `coh settings` offers, with spaces between: the short names that stay current. Any other model can be typed there. Without them it offers only the default |
| `agent_runs_as <model, or nothing>` | prints what it would run as now, with that model or with none of its own, as the user has set the agent up: the model, a tab and the effort. What it doesn't say stays empty. The table shows it after `default`. It can be left out |
| `agent_clean_env` | takes out of the environment what is only meant for the coordinator. `:` if nothing |
| `agent_shows_background_job` | succeeds if the screen on stdin shows a background job still running. In doubt, succeed: a missed one can get its worktree removed |
| `agent_question` | prints the question that the screen on stdin shows, or fails if it's anything else, such as an approval |
| `agent_was_told <folder> <since> <text>` | succeeds if a session in that folder was given that text at that time, in seconds, or later, by the agent's own record of its conversations. A start that was killed right after it sent the brief goes by this. Without it, or in doubt, the brief is sent again |
| `agent_close_question` | the key that closes a question without an answer |
| `agent_pulls <conversation>` | prints the pull requests that were opened or worked with in it, a line each: `owner/repo` and the number. Nothing if the agent doesn't note them |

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
what still runs in the background and the last message: `skills/coh-watch/turn.sh` says in which form. An agent with
hooks of its own can have a script beside `hook.sh` that writes the same. With none, all works in a plainer way: the end
of a turn is what herdr sees on the screen, a lead's handover comes from `handover.sh` alone, nobody sends it back if
it forgets that, and one that was killed can look done. After a restart, herdr starts it again as it knows how, and nothing has it go on.

### Whose model it is

A model or an effort belongs to the agent it was written for, and never goes to another one. In the settings files, a line
that names no agent is Claude Code's: `- Worker model: sonnet`. One for another agent ends with its name:
`- Worker model: big (other)`. `settings.sh set` adds that name in a project whose leads and workers run on another agent, and
`settings.sh get` gives the value without it. Where the role runs on something else, it gives nothing and says so, and so does the
table. Only an agent with a file here counts as a name.

`Agent` is one setting for leads and workers together. The files leave room for a line like `Worker tool:` beside
`Worker model:` and `Worker effort:`, so that each role can have its own. What people have by then keeps its meaning.

## What else is Claude Code's

- **The coordinator and the general session** run only on Claude Code: they need Remote
  Control, a role as system prompt, and, if the project asks, compaction at a set size. How they
  are started and continued is in `claude.sh` too, and what it asks the user the first time (`agent_meet`). `coh` always uses
  that file.
- **The usage pane** shows Claude Code's numbers only. The tokens come from its logs
  (`claude.rs`), the plan limits from its status line (`dashboard/status-line.sh`).
- **`install.sh`** links the skills and the themes into `~/.claude`. The settings are in `~/.config/heel`, for any agent.
