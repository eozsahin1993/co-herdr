---
name: coord
description: "Old name of /coh. Only the user starts it, by typing /coord."
argument-hint: "[report|usage|terminal]"
disable-model-invocation: true
allowed-tools: Bash("${CLAUDE_SKILL_DIR}/start.sh"), Bash("${CLAUDE_SKILL_DIR}/start.sh" report), Bash("${CLAUDE_SKILL_DIR}/start.sh" usage), Bash("${CLAUDE_SKILL_DIR}/start.sh" terminal)
---

# The old name of /coh

What the user typed after `/coord`: "$ARGUMENTS". If that is nothing, or `report`, `usage` or
`terminal`, run this once with that word, if any, and a timeout of 10 minutes. For anything
else, run nothing, and name those four.

```bash
"${CLAUDE_SKILL_DIR}/start.sh"
```

- With `report` or `usage`, post the list it prints as it is, without its `layout:` lines.
- Otherwise say in a line or two what it printed: where the coordinator runs and its name on
  the phone, or what is in the way. Don't work around that, and don't take on the
  coordinator's role here.

End with: `/coord` is now `/coh`, and still works for the time being.
