---
name: coord-settings
description: "Show and change how the coordinator works in this project: how much review, who merges, single or stacked pull requests, which model workers use, and the user's own lines. Use when the user types /coord-settings, or asks to see or change the coordinator's settings."
---

# Coordinator settings

Each project's settings are one short file,
`~/.claude/herdr-coord/projects/<project>.md`, with one line per setting. The
coordinator reads it at each start and before each review, merge or split.
`settings.sh` in this skill's folder reads and writes it. Run it from inside
the project.

## Show them

```bash
<skill dir>/settings.sh show
```

Show the user a short table: each setting, its value, and the default. List
any line of their own below it.

| Setting | Values | Default |
|---|---|---|
| Review | `skim`: a fresh reviewer, major problems only · `thorough`: a full code review · `none`: the user reviews | `skim` |
| Merge | `you`: the user merges · `me`: the coordinator merges once review and CI pass | `you` |
| PRs | `single`: one per task · `stacked`: small ones, each built on the last; a GitHub stack where the repo allows it | `single` |
| Permissions | `auto`: ordinary steps run, risky ones are checked · `manual`: a human approves each step · `acceptEdits`: file edits run, commands ask. For the coordinator and its workers; counts from their next start | `auto` |
| Workers | how many workers, leads and their helpers together, may be busy at once (working or blocked); more are queued. Speed against tokens: lower it near a usage limit | none |
| Worker model | `auto`: the coordinator picks for each topic, Sonnet for clear, mechanical work and Opus for the rest · or one model for every worker: `sonnet`, `opus`, or a full model id. An alias stays current; an id doesn't. Counts for workers started from then on | not set: Claude Code's default |

## Change them

- **A specific change** ("stack my PRs here", "you can merge"): make that one
  change and confirm it in a sentence. Don't ask about the rest.
- **"Show my settings", or `/coord-settings` with nothing else:** show them,
  then ask with the AskUserQuestion tool. Ask one question per setting, with
  the current value first and marked "(current)". Change only what they
  picked differently. Their own lines (a worker limit, a setup command) come
  in through "Other".

```bash
<skill dir>/settings.sh set Review thorough        # replaces the old line
<skill dir>/settings.sh add 'Setup: npm ci'        # a line of the user's own
<skill dir>/settings.sh remove Merge               # back to the default
```

Then say in one sentence what changed. It counts from the coordinator's next
decision, with no restart needed; `Permissions` waits for the next start
of the coordinator, or of each worker, and
`Worker model` for the next worker.

The same settings can be given when starting a coordinator:
`coordinator <name> [dir] --review … --merge … --prs … --permissions … --workers … --worker-model …`.
