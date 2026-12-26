---
name: coordinator
description: "Start this project's coordinator, or bring it back, from any Claude session in herdr. Only the user starts it, by typing /coordinator."
disable-model-invocation: true
allowed-tools: Bash("${CLAUDE_SKILL_DIR}/start.sh")
---

# Coordinator

The user wants this project's coordinator. The script does all of it through the
`coordinator` command: the first time it sets the project up, later it brings the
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
- **It isn't:** what it said is in the way, and the command it gave, if any. Don't
  work around it, create a repository or start a coordinator another way, unless
  the user then asks for it.

Don't take on the coordinator's role or its work here.
