---
name: review
description: "Review a worker's diff before it is pushed or merged, as much as the project asks for: a fresh reviewer's skim for major problems (the default), a thorough code review, or none. Use as a coordinator on every branch a worker says is done."
---

# Review

A worker saying it's done is a claim. You check it yourself (the diff, CI, the
screenshots), and before that a fresh reviewer skims the diff. The reviewer
hasn't seen your reasoning, so it isn't anchored on your conclusion.

## How much

The project's settings file (`~/.claude/coordinator/projects/<repo>.md`) says
how much, in its `Review:` line. It's set with `coordinator --review`, or when
the user tells you:

| `Review:` | what happens |
|---|---|
| `skim` (the default) | one fresh reviewer, major problems only, as below |
| `thorough` | a full code review: the `code-review` skill at high effort if this Claude Code has it, or a reviewer briefed as below but asked for every real bug, with file and line, and for gaps in the tests |
| `none` | no agent review: the user reviews it. Still check CI and the screenshots yourself, and say in your report that no agent reviewed it |

## Skim

Start one reviewer per branch with the Agent tool: a quick model is enough, in
the background, with no tests and no edits. Give it the code, not your
verdict:

```
Skim a git diff for major flaws only. Run
`git -C <worktree> diff origin/<default>...HEAD` (branch <branch>: <n> commits).
Do not run tests or change files.

Context: <what the project is, in a sentence>. <What the branch is meant to do,
in two or three sentences, from the brief, not from the worker's report.>

Report only:
1. major correctness flaws, e.g. <the one or two ways this change could
   plausibly be wrong>;
2. security problems;
3. private data leaking into the repo or its docs: <what counts as private in
   this project>;
4. glaring inconsistencies between docs and code.
Skip style and nits. Under 150 words; say "no major issues" if so.
```

Name the specific risks in point 1. "Find bugs" gets a generic list;
"could a clip play as a window though the gate didn't approve it" gets an
answer.

## Acting on it

- **No major issues:** go on with your own checks.
- **A real flaw:** send it back to the worker with `herdr agent prompt`, then
  wait again. The user hears about the fixed version, not the first draft.
- **Doubtful:** check it yourself in the diff. A reviewer's mistakes sound
  just as confident as its findings.
- **Real but outside this task:** note it for the user, or as its own task.
  Don't grow the pull request.

Requires `git` and a Claude Code session with the Agent tool.
