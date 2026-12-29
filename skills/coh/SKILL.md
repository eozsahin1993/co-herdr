---
name: coh
description: "The old name of /heel, which does the same."
argument-hint: "[report | usage | settings | kickoff <topic> | cleanup [topic] | yourself <task>]"
disable-model-invocation: true
allowed-tools: Bash("${CLAUDE_SKILL_DIR}/heel.sh"), Bash("${CLAUDE_SKILL_DIR}/start.sh"), Bash("${CLAUDE_SKILL_DIR}/start.sh" report), Bash("${CLAUDE_SKILL_DIR}/start.sh" usage), Bash("${CLAUDE_SKILL_DIR}/start.sh" settings), Bash("${CLAUDE_SKILL_DIR}/cleanup.sh"), Skill(heel-settings), Skill(heel-settings *), Skill(heel-kickoff), Skill(heel-kickoff *), Skill(heel-cleanup)
---

What the user typed after `/coh`: "$ARGUMENTS"

!`"${CLAUDE_SKILL_DIR}/heel.sh"`
