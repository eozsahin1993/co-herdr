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
| `agent_topic_args <lead or worker> <permission mode> <model, or nothing> <folder> <message color, or nothing>` | sets `agent_args`, what it's started with. The modes are `auto`, `manual` and `acceptEdits`. If it has no such mode, `die` and say so: never start it with fewer checks than asked for. A worker shouldn't notify the user or ask them anything. The color is the project's `Message color`: ignore it if the agent has nothing like it |
| `agent_clean_env` | takes out of the environment what is only meant for the coordinator. `:` if nothing |
| `agent_shows_background_job` | succeeds if the screen on stdin shows a background job still running. In doubt, succeed: a missed one can get its worktree removed |
| `agent_question` | prints the question that the screen on stdin shows, or fails if it's anything else, such as an approval |
| `agent_close_question` | the key that closes a question without an answer |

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

## What else is Claude Code's

- **The coordinator and the general session** run only on Claude Code: they need Remote
  Control, a role as system prompt, and, if the project asks, compaction at a set size. How they
  are started and continued is in `claude.sh` too, and `coh` always uses that file.
- **The usage pane** shows Claude Code's numbers only. The tokens come from its logs
  (`claude.rs`), the plan limits from its status line (`dashboard/status-line.sh`).
- **`install.sh`** links the skills into `~/.claude`, where the settings are too.
