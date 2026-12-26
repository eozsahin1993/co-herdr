---
name: review
description: "Get a fresh, unanchored skim of a worker's diff before it is pushed or merged, from a reviewer subagent that reports only major problems. Use as a coordinator on every branch a worker says is done."
---

# Review

A worker saying it's done is a claim. You check it yourself (the diff, CI, the
screenshots), and before that a fresh reviewer skims the diff. The reviewer
hasn't seen your reasoning, so it isn't anchored on your conclusion.

## How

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
