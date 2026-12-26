---
name: coh
description: "Start this project's coordinator, or bring it back, from any Claude session in herdr. With report, usage or terminal: that pane of its dashboard. With settings: the project's settings. With kickoff and a topic: a lead for it. Only the user starts it, by typing /coh."
argument-hint: "[report | usage | terminal | settings | kickoff <topic>]"
disable-model-invocation: true
allowed-tools: Bash("${CLAUDE_SKILL_DIR}/start.sh"), Bash("${CLAUDE_SKILL_DIR}/start.sh" report), Bash("${CLAUDE_SKILL_DIR}/start.sh" usage), Bash("${CLAUDE_SKILL_DIR}/start.sh" terminal), Skill(coh-settings), Skill(coh-settings *), Skill(coh-kickoff), Skill(coh-kickoff *)
---

# Coordinator

What the user typed after `/coh`: "$ARGUMENTS"

- **Nothing:** follow "Start it".
- **`report`, `usage` or `terminal`:** follow "Show a pane".
- **`settings`, alone or with a change to make:** use the coh-settings skill, with what came after
  `settings`.
- **`kickoff` and a topic:** use the coh-kickoff skill, with what came after `kickoff` as the topic, in
  the user's words. Without a topic, ask for it first.
- **Anything else:** run nothing. Say that in Claude they can type `/coh` to start the
  coordinator, or `/coh report`, `/coh usage`, `/coh terminal`, `/coh settings` or
  `/coh kickoff <topic>`.

## Show a pane

```bash
"${CLAUDE_SKILL_DIR}/start.sh" report      # or usage, or terminal
```

It opens that pane of the coordinator's dashboard again if it was closed, and prints what
the pane shows as a list. Post that list as it is, without the `layout:` lines and without
reading anything else up: the user may be on the phone, where panes can't be seen. Add one
line only if a `layout:` line says that a pane was opened, or why it wasn't. No push
notification. `terminal` has no list: just say what happened.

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
