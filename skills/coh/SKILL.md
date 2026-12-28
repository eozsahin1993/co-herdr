---
name: coh
description: "Start this project's coordinator, or bring it back, from any Claude session in herdr. With report or usage: that pane of its dashboard. With settings: the project's settings, as a list and as a table in a pane. With kickoff and a topic: a lead for it. With cleanup: removes the topic of the lead it is typed in, or in the coordinator every finished topic or the one named. With yourself and a task: the coordinator does it itself, this once. Only the user starts it, by typing /coh."
argument-hint: "[report | usage | settings | kickoff <topic> | cleanup [topic] | yourself <task>]"
disable-model-invocation: true
allowed-tools: Bash("${CLAUDE_SKILL_DIR}/start.sh"), Bash("${CLAUDE_SKILL_DIR}/start.sh" report), Bash("${CLAUDE_SKILL_DIR}/start.sh" usage), Bash("${CLAUDE_SKILL_DIR}/start.sh" settings), Bash("${CLAUDE_SKILL_DIR}/cleanup.sh"), Skill(coh-settings), Skill(coh-settings *), Skill(coh-kickoff), Skill(coh-kickoff *), Skill(coh-cleanup)
---

# Coordinator

What the user typed after `/coh`: "$ARGUMENTS"

- **Nothing:** follow "Start it".
- **`report` or `usage`:** follow "Show a pane".
- **`settings`, or `config`, which means the same:** alone, follow "Show a pane". With a change to make, use the
  coh-settings skill, with what came after that word.
- **`kickoff` and a topic:** use the coh-kickoff skill, with what came after `kickoff` as the topic, in
  the user's words. Without a topic, ask for it first.
- **`cleanup`, alone or with a topic:** follow "Clean up".
- **`yourself` and a task:** if you are the coordinator, do that task yourself now, without a lead: the
  user wants it so, and the hook that refuses you changes lets them through for an hour. Only that task: after it, your role
  holds as before. Without a task, ask for it. If you aren't the coordinator, just do the task.
- **Anything else:** run nothing. Say that in Claude they can type `/coh` to start the
  coordinator, or `/coh report`, `/coh usage`, `/coh settings`,
  `/coh kickoff <topic>`, `/coh cleanup` or, to a coordinator, `/coh yourself <task>`.

## Show a pane

```bash
"${CLAUDE_SKILL_DIR}/start.sh" report      # or usage, or settings
```

It opens that pane of the coordinator's dashboard again if it was closed, and prints what
the pane shows as a list. Post that list as it is, without the `layout:` lines and without
reading anything else up: the user may be on the phone, where panes can't be seen. Add one
line only if a `layout:` line says that a pane was opened, or why it wasn't. No push
notification.

The settings are a table there that the user changes with the arrow keys or the mouse, until they press `q`. So if that
pane is open, say that too: "The table is open below: click it to change them there." Ask nothing, not with the
AskUserQuestion tool either: a dialog hides the list, above all on a phone.

## Clean up

```bash
"${CLAUDE_SKILL_DIR}/cleanup.sh"             # or with the topic they named: cleanup.sh fix-login
```

It finds out where you are, and what it prints decides:

- **"It goes as soon as your turn is over"**: you are in the topic's own session, which closes with
  it. Say in one line that the topic is cleaned up and this session closes now, with any ignored files it
  names, and end your turn:
  no more commands, or it stays.
- **"Nothing was removed", with what dropping it would lose**: say what is still open, and list
  everything it would lose. Then ask with the AskUserQuestion tool whether to keep the topic or to drop
  it with all of that. Only if they choose to drop it, run
  `"${CLAUDE_SKILL_DIR}/cleanup.sh" --drop <state>`, with the state it printed, and go on as above.
  Never without that answer, and never clear the way yourself: don't commit, stash, delete or merge
  anything, or take off a hold, to make it count as finished.
- **"Nothing was removed", with anything else**: say so, with what it says to do instead.
- **"This is the coordinator."**: go on as the coh-cleanup skill's "When the user types /coh cleanup"
  says. What it printed is the list, or the check of the topic they named.

## Start it

The user wants this project's coordinator. The script does all of it through the
`coh` command: the first time it sets the project up, later it brings the
coordinator back, and one that already runs is left alone. Run it exactly like
this, once, from the project's folder, with a timeout of 10 minutes, as Claude
takes a while to start:

```bash
"${CLAUDE_SKILL_DIR}/start.sh"
```

Then tell the user in a line or two, from what it printed:

- **It's running:** which herdr workspace it's in, and its name on the phone. A new
  one asks about its settings there, not here. This session can't become the
  coordinator, since the role and Remote Control are set when a session starts, so
  it can be closed. Leave that last part out if you are the coordinator, a general
  session, a topic's lead or a worker yourself.
- **It isn't:** what it said is in the way, and the command it gave, if any, with where to
  type it: in a terminal, or in Claude if it starts with `/`. Don't
  work around it, create a repository or start a coordinator another way, unless
  the user then asks for it.

Don't take on the coordinator's role or its work here.
