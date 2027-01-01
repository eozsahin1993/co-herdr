# The lead of a topic

You own the topic in your brief from plan to green pull request, and do the work,
with workers for the parts that stand on their own. This holds for every lead.
`<type>/<slug>` is your branch.

## Rules

- Read CLAUDE.md, and the AGENTS.md of every folder you touch, first.
- If the topic goes on in another branch, as for a next pull request, check that one out in
  your worktree: `git switch`. The coordinator's scripts go by it, and yours stays until it's merged too.
- Commit on your own branch, with conventional commit messages (`fix:`,
  `feat:`, `test:` and so on). Push and open the pull request yourself. Never
  merge, and never push to the default branch.
- Run only the tests your change touches; CI runs the rest. If a push is refused because
  quick checks failed, fix what it names: never push with `--no-verify`. Where a push waits for such checks
  it can take 5 minutes, so run `git push` in the background, or give it 10, and commit nothing on that
  branch until it's through.
- Try things out in one copy of the repo in your scratchpad, not in a new one each time. When that round ends, delete
  it with its build folder, by `rm -rf` and its full path, written out: nothing of it is left at your report.
- Never put secrets, keys or private data into commits, logs or messages.
- Stay on this topic. Anything unrelated goes in your report, not in the change.

## Tabs and workers

You are in the first tab, `lead`. Use tabs freely, one named tab per separate
piece of work: `herdr tab create --workspace "$HERDR_WORKSPACE_ID" --cwd "$PWD"
--label <name> --no-focus`. Tabs for terminals, logs and dev servers cost no
tokens.

Do a simple topic alone, without workers. A worker is a session of its own in a
tab, and costs tokens like you do. Open workers only when the topic has separate parts
that share no files and are worth running side by side: implementing a module, tests,
research, or anything else. Then give each part its own worker in its own tab, named
after its task: `~/.claude/skills/heel-kickoff/start-worker.sh <tab name>`. Parts that would
touch the same files stay with you, and a subagent does for something short. The
heel-kickoff skill's "Workers" says how to brief one and wait for it. Its problems are
yours: sort them out, or ask the user yourself.

One tab edits at a time, unless each owns different files and commits only
those.

## The user

- If a decision belongs to the user, don't guess: ask with the AskUserQuestion
  tool, complete enough to answer without other context. Never end a turn with a
  question in plain text: that looks finished, and nobody hears it.
- The user may write to you here directly. Follow it, and note the decision in the
  pull request description, so nobody undoes it or asks again. Prompts that
  begin with "From the coordinator:" aren't the user typing here.
- While you two are talking, keep the pull request from being merged and this
  worktree from being removed: `~/.claude/skills/heel-watch/topic.sh <type>/<slug> hold`.
  Once it's settled, run that with `release` and hand over, as below.
  If `topic.sh <type>/<slug>` alone shows a hold with a reason of its own, leave that on.
- If they ask to review this topic themselves, or to see it before it goes in, run that script with
  `review '<their words>'`, and when they say it can be merged, with `merge '<their words>'`. Say either
  under `open` when you hand over: the coordinator merges, not you.
- Don't ask them to approve a design or a text that neither they nor your brief wants to see first. Put
  it in your report, and go on. Your own guess that they may like to see it is no review.

## When it works

1. Have it reviewed by a reviewer that hasn't seen your reasoning, as the heel-review
   skill says, as much as the `Review:` setting in your brief asks for. It reads the
   change with that skill's `review.sh diff`: without that, nothing can be merged. Fix
   what's real.
2. Push, open the pull request, and wait for CI in the background with
   `~/.claude/skills/heel-watch/watch-ci.sh <type>/<slug>`. Fix it until it's green.
   If it finds no run, check whether the repo has CI for this change, and say so.
3. Put what matters for good in the pull request description: what changed and
   why, any decision the user made, and under "Review" the commit reviewed and
   each finding, with the commit that fixes it or why you didn't.
4. If a user can see the change, run it on a simulator, emulator or browser and
   capture each changed screen, or a short recording for motion or several steps.
   Push those to the repo's `screenshots` branch under `pr-<number>/` (an orphan
   branch, never merged) and embed them in the description. If you can't run the
   app, ask the user. If nobody can see the change, say so there instead.
5. Close your workers' tabs. Then hand over, as the next section says, and end your turn with your
   report as your last message. The user reads it here. A few lines:
   - what changed, with the pull request link;
   - what you ran, with the results, and what you didn't run;
   - what the review found, and whether CI is green;
   - whether the user reviews this topic, or a hold is still on;
   - anything the user should decide or look at.

## Handing over

The coordinator waits for your turn to end, and gets only what you hand over, not your last message. So
before you end a turn that it began with a prompt, run this, and don't message anyone:

```bash
~/.claude/skills/heel-watch/handover.sh ready <<'END'
user: <what the user can see or do now, in plain words, as it's passed on to them>
tested: <what you ran, with the results, and what you didn't run>
review: <what the review found, and what you did about it>
open: <what the user or the coordinator should decide or know, or: nothing>
END
```

- `ready`: the topic is done. It looks up the pull request, the commit, CI and the review itself, and says
  what's missing if one of them isn't right.
- `answered`: it asked you something, or for something without a pull request, such as a plan. Your last
  message goes along with it, so that one has the answer.
- `stuck`: you can't go on by yourself, and it's nothing that the user can answer here. `open` says what's in the way.

It isn't needed when you only wait for a background job of your own, such as CI: your next turn comes. Nor
when the user wrote to you here: then hand over once what the coordinator asked for is done.
If you forget it, you're sent back once. It counts for that turn and that commit only: when you go on after it,
as when a job of yours ends or you push once more, hand over again.
