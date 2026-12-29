---
name: heel-settings
description: "Show and change how the coordinator works, in all of the user's projects or in this one: how much review, who merges, single or stacked pull requests, the model and effort of the coordinator, of leads and of workers, when it compacts, whether the panes are animated, the color of the user's messages, and the user's own rules. Also keeps the 'Next up' list of ideas and open questions. Use when the user types /heel settings, or asks to see or change the coordinator's settings or what's next up."
user-invocable: false
---

# Coordinator settings

Settings and rules for all of the user's projects are in one file,
`~/.config/heel/settings.md`. A project only has a setting of its own where it differs,
in `projects/<project>.md` there. Its own rules and its "Next up" list are in
`projects/notes/<project>.md`. For each setting, the project's own value counts, else the shared one, else
the default. Only `Merge` never comes from the shared file: each project says for itself who merges.

The coordinator reads them at each start, and before it briefs a lead or splits a topic. The
scripts that it runs when a lead is done and before a merge print those in force.
`settings.sh` in this skill's folder reads and writes them. Run it from inside
the project.

## Show them

For "show my settings", as for `/heel settings` with nothing else:

```bash
<skill dir>/../heel/start.sh settings
```

Your reply is what it prints, as it is but without the `layout:` line: the table, the rules and the line on how to change
something. The user can't see the output of your commands, so without that reply they see nothing. In a coordinator's
session it also opens a pane with a table that the user can change them in: if the `layout:` line says it's open, add
"The table is open below: click it to change them there." Then end the turn. Ask nothing, not with the AskUserQuestion tool either: a dialog hides the table, above all on
a phone. The user says in words what to change.

For yourself, `settings.sh show` prints more: the defaults, "Next up" and the files.

What each setting can be. The user knows two things by other names than the files have, in the table, the help and the
docs. Say those to them, `settings.sh` takes both: **Busy at once** is `Workers`, and with `Merge`, **the coordinator** is
`me`.

| Setting | Values | Default |
|---|---|---|
| Review | `skim`: a fresh reviewer, major problems only · `thorough`: a full code review · `none`: the user reviews | `skim` |
| Merge | `you`: the user merges · `the coordinator`: it merges once review and CI pass | `you` |
| PRs | `single`: one per task · `stacked`: small ones, each built on the last; a GitHub stack where the repo allows it | `single` |
| Permissions | `auto`: ordinary steps run, risky ones are checked · `manual`: a human approves each step · `acceptEdits`: file edits run, commands ask. For the coordinator, the leads and their workers; counts from their next start | `auto` |
| Busy at once | how many leads and their workers together may be busy at once (working or blocked); more are queued. Speed against tokens: lower it near a usage limit | none |
| Coordinator model, Coordinator effort | the coordinator's own. The model: `sonnet`, `opus`, or a full model id; an alias stays current, an id doesn't. The effort: a level of Claude Code, such as `low`, `medium`, `high`, `xhigh` or `max`. They need a restart of the coordinator | not set: Claude Code's own default for each, which the user picks with `/model` |
| Lead model, Lead effort | the same for leads · the model can also be `auto`: the coordinator picks for each topic, Sonnet for clear, mechanical work and Opus for the rest. For leads started from then on | not set: as above |
| Worker model, Worker effort | the same for workers, and for them alone. With `auto` their lead picks | not set: as above |
| Compact at | the size, in tokens, that the coordinator's chat is summarized at: `100k`, the lowest Claude Code takes, or more, such as `200k`. It starts a little before that size. Lower costs fewer tokens; higher remembers more. Only for the coordinator, never the leads, their workers or the general session. It overrides the user's own `/autocompact` there, which then does nothing, and needs a restart of the coordinator to take effect, also when it's changed or removed | not set: the user's own `/autocompact` decides |
| Resume | `on`: when herdr has restarted, as after a reboot, everyone comes back by themselves: the coordinator and the general session with their role and on the phone, leads and workers with their settings. Each coordinator then does its start routine, which is one turn, and a lead or a worker that was cut off in the middle of its work goes on · `off`: the user runs `heel resume` in a terminal for the coordinator, and leads and workers come back but wait for a prompt | `on` |
| Animations | `on`: in the report and usage panes, what works moves · `off`: they stand still, which costs the computer a little less. No tokens either way. Open panes follow within seconds; anything but `off` counts as `on` | `on` |
| Message color | a background for the user's own messages in every chat of the project, with replies wrapped at 90 columns: `theme`, the one to suggest: a tint that fits herdr's theme, and follows it by itself when the user changes that · a fixed one: `blue`, `teal`, `purple` or `amber` for a dark terminal, `blue-light`, `teal-light`, `purple-light` or `amber-light` for a light one · `off`. With a color, those sessions use Claude Code's plain dark or light theme with it, instead of the user's own Claude Code theme. Turning it on or off or picking another value needs a restart of each session | `off` |

There is also `Agent`, the kind of agent that leads and workers run on. `claude`, the
default, is the only one so far, so don't ask about it. `agents/README.md` in Heel's
repo says what another one needs.

## Change them

- **A specific change** ("review more thoroughly", "stack my PRs in this project"): make
  that one change and confirm it in a sentence. Don't ask about the rest.
- **For all projects, or for this one:** all, with `--shared`, unless the user says "in
  this project" or "here". If the project has its own value, the script says that this one still
  counts here: then also take that out with `remove`, as the user wants the new one here too.
  A value that is the same as the shared one gets no line of its own: the project then follows the
  shared one, also when that changes. `Merge` is always for this project alone, and the script refuses it with `--shared`.
- **A model or an effort** ("leads on opus xhigh"): the two are settings of their own, and each stays
  as it is if the user doesn't mention it. `set 'Lead model' 'opus xhigh'` sets both at once, `set 'Lead effort' xhigh`
  only the effort, and `default` is Claude Code's own. "All agents" or "everything" is all three roles. Write what the user
  says, without translating it. The script asks Claude Code about it: if it refuses, or says that something won't work as asked,
  tell the user. An empty `Lead model:` line in a file belongs there: it keeps `Worker model` from being for leads too. The table shows both in one row, and so does a flag of `heel`.
- **Busy at once** raised or lifted: the script prints as `start` which queued topics have a place now. Start them at once
  (heel-kickoff).
- **A rule of their own** (a setup command, a habit): add it with `add`, as one short line. A rule is what
  holds from now on. An idea, a wish for some day or an open question goes on "Next up", also when they say it
  in the same breath: `add` refuses what is plainly one. If one is among the rules already, move it once the user
  agrees: `next add`, then `remove` with the rule's whole line.

```bash
<skill dir>/settings.sh --shared set Review thorough    # for all projects
<skill dir>/settings.sh set Review thorough             # for this project alone
<skill dir>/settings.sh --shared set 'Lead model' 'opus xhigh'    # model and effort of leads
<skill dir>/settings.sh remove Review                   # this project follows the shared one again
<skill dir>/settings.sh --shared add 'Write PR texts in English'   # a rule, for all projects
<skill dir>/settings.sh add 'Setup: npm ci'             # a rule, for this project
<skill dir>/settings.sh --shared remove 'Write PR texts in English'   # and out again
```

Then say in one sentence what changed, and whether it's for all projects or this one:
"All your projects are reviewed thoroughly from now on." It counts from the coordinator's next
decision, with no restart needed; `Permissions` waits for the next start
of the coordinator, or of each lead or worker, `Compact at` for the next start of the
coordinator, overriding `/autocompact` from then on, `Message color` for the next start of each session, and the models and efforts of leads and workers for the next one started. Those of the
coordinator wait for its restart: say so, and how: close its Claude, and run `heel resume` in a terminal. Never use `/model` for
it: that changes the user's own default.

The same settings can be given, for that project alone, when the user starts a coordinator in a terminal:
`heel <name> [dir] --review … --merge … --prs … --permissions … --busy-at-once … --coordinator-model … --lead-model … --worker-model … --compact-at … --animations … --message-color …`.

## Next up

Ideas and open questions that have no topic yet, a list for each project, so that they outlive
the chat. One short line each:

```bash
<skill dir>/settings.sh next                       # the list, numbered
<skill dir>/settings.sh next add 'Dark mode: wait for the new icons?'
<skill dir>/settings.sh next remove 2              # started, answered or dropped
```

The numbers move up after each removal, so list again before the next one.

What the user still has to do after a merge goes here too, starting with `After merge:`.
The report for the chat (`heel report --chat`) lists those apart, as theirs:

```bash
<skill dir>/settings.sh next add 'After merge: in a terminal, git pull in ~/code/app and run ./install.sh (#42)'
```
