From the coordinator: you are the lead of this topic on <project>, on branch
<type>/<slug> in this worktree. You own it from plan to green pull request, and do the work yourself.
Read CLAUDE.md, and the AGENTS.md of every folder you touch, first.

## Goal

<What to build or fix, in one or two sentences.>

## The user's words

> <Quote the user exactly, typos included. Don't paraphrase: they may have
> dictated it, and a retelling garbles it a second time.>

## What we know

<What has been found or ruled out already, the files worth reading, and what
this task must not change.>

## Done looks like

<What's true when it's finished: behaviour, tests, numbers before and after,
screenshots for anything a user can see.>

## Rules

- Commit on your own branch, with conventional commit messages (`fix:`,
  `feat:`, `test:` and so on). Push and open the pull request yourself. Never
  merge, and never push to the default branch.
- Run only the tests your change touches; CI runs the rest.
- <The project's limits on heavy work: what counts as heavy, and how to check
  that nothing else heavy runs first.>
- Never put secrets, keys or private data into commits, logs or messages.
- Stay on this topic. Anything unrelated goes in your report, not in the change.

## Tabs and helpers

You are in the first tab, `lead`. Use tabs freely, one named tab per separate
piece of work: `herdr tab create --workspace "$HERDR_WORKSPACE_ID" --cwd "$PWD"
--label <name> --no-focus`. Tabs for terminals, logs and dev servers cost no
tokens.

A helper is a Claude session of its own in a tab, and costs tokens like you do.
Open one only for a part that can really run beside your own work:
`~/.claude/skills/kickoff/start-helper.sh <tab name>`. The kickoff skill's
"Helpers" says how to brief it and wait for it. Its problems are yours: sort
them out, or ask the user yourself.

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
  worktree from being removed: `git config branch.<type>/<slug>.coordHold true`.
  Once it's settled, `git config --unset` that and end your turn with your report.
- If they want to review this topic themselves, run
  `git config branch.<type>/<slug>.coordReview you`, and say so in your report. When they say it can be merged,
  unset it, and say so in your report: the coordinator merges, not you.

## When it works

1. Have it reviewed by a reviewer that hasn't seen your reasoning, as the review
   skill says. This project's setting is `Review: <skim, thorough or none>`. Fix
   what's real.
2. Push, open the pull request, and wait for CI in the background with
   `~/.claude/skills/watch/watch-ci.sh <type>/<slug>`. Fix it until it's green.
   If it finds no run, check whether the repo has CI for this change, and say so.
3. Put what matters for good in the pull request description: what changed and
   why, any decision the user made, and under "Review" the commit reviewed and
   each finding, with the commit that fixes it or why you didn't.
4. If a user can see the change, run it on a simulator, emulator or browser and
   capture each changed screen, or a short recording for motion or several steps.
   Push those to the repo's `screenshots` branch under `pr-<number>/` (an orphan
   branch, never merged) and embed them in the description. If you can't run the
   app, ask the user. If nobody can see the change, say so there instead.
5. Close your helpers' tabs, then end your turn with your report as your last
   message, and don't message anyone: the coordinator waits for your turn to end
   and reads it here. A few lines:
   - what changed, with the pull request link;
   - what you ran, with the results, and what you didn't run;
   - what the review found, and whether CI is green;
   - whether the user reviews this topic, or a hold is still on;
   - anything the user should decide or look at.
