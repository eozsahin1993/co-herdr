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
- If a decision belongs to the user, stop and say so: don't guess.

## When you're done

Send your report to the coordinator, the Claude session named <coordinator>:
find it with ListAgents and send it with SendMessage. Don't type into its
pane with herdr. The report is a few lines:
- what changed, and the commits;
- what you ran, with the results;
- what you didn't run;
- anything the user should decide or look at.
