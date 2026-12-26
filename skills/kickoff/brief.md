You are a worker on <project>, on branch <type>/<slug> in this worktree.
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
  `feat:`, `test:` and so on). <Push and open the pull request yourself. /
  Don't push: the coordinator does.> Never merge, and never push to the
  default branch.
- Run only the tests your change touches; CI runs the rest.
- <The project's limits on heavy work: what counts as heavy, and how to check
  that nothing else heavy runs first.>
- Never put secrets, keys or private data into commits, logs or messages.
- If a decision belongs to the user, stop and ask: don't guess. End your turn
  with the question as your last message, complete enough to answer without
  other context. The user reads and answers it here, in your pane.
- When the user answers or instructs you here directly, follow it, and note the
  decision in the pull request description, so nobody undoes it or asks again.

## When you're done

Put what matters for good in the pull request description: what changed and why,
and any decision the user made. Then end your turn with your report as your last
message, and don't message anyone: the coordinator is waiting for your turn to
end, and reads it here, as the user can. The report is a few lines:
- what changed, with the pull request link or the commits;
- what you ran, with the results;
- what you didn't run;
- anything the user should decide or look at.
