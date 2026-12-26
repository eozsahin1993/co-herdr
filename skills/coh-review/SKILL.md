---
name: coh-review
description: "Have a topic's diff reviewed before its pull request is reported as done, as much as the project asks for: a fresh reviewer's skim for major problems (the default), a thorough code review, or none. Use as a lead once your change works."
user-invocable: false
---

# Review

The lead has its own change reviewed, and deals with what comes back. The reviewer
is fresh: a new subagent or a worker, never a fork of you. It hasn't seen your
reasoning, so it isn't anchored on your conclusion. The coordinator checks
afterwards that this was done.

## How much

The project's settings file (`~/.claude/co-herdr/projects/<repo>.md`) says
how much, in its `Review:` line, and your brief repeats it:

| `Review:` | what happens |
|---|---|
| `skim` (the default) | one fresh reviewer, major problems only, as below |
| `thorough` | a full code review by a fresh subagent or a worker: the `code-review` skill at high effort if this Claude Code has it, or briefed as below but asked for every real bug, with file and line, and for gaps in the tests |
| `none` | no agent review: the user reviews it. Say in your report that no agent did |

## Skim

Start one reviewer with the Agent tool: a quick model is enough, in
the background, with no tests and no edits. Give it the code, not your
verdict:

```
Skim a git diff for major flaws only. Run
`git -C <worktree> diff origin/<default>...HEAD` (branch <branch>: <n> commits).
Do not run tests or change files.

Context: <what the project is, in a sentence>. <What the branch is meant to do,
in two or three sentences, from your brief, not from what you did.>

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

- **A real flaw:** fix it. After a large fix, have the new part reviewed too.
- **Doubtful:** check it yourself in the diff. A reviewer's mistakes sound
  just as confident as its findings.
- **Real but outside this topic:** put it in your report. Don't grow the pull
  request.

Then write it down in the pull request description, under "Review": the kind of
review, the commit reviewed, and each finding with the commit that fixes it, or
why you didn't. The coordinator checks the diff against that list.

Requires `git` and a Claude Code session with the Agent tool.
