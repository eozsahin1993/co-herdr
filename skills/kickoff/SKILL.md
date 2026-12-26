---
name: kickoff
description: "Start a herdr worker on one task: its own worktree and branch, the project's setup, a Claude worker in it, and a complete brief. Use as a coordinator whenever work should be handed to a worker."
---

# Kickoff

One task gets one worker in one new worktree. The brief is the only context
the worker has, so the brief decides how well it does.

## 1. Name the work

Name it after its conventional-commit type: the branch is `<type>/<slug>`
(`fix/login-timeout`, `test/token-refresh`), and the worker's name, label and
folder are `<type>-<slug>`. A herdr name can't hold a slash and stops at 32
characters.

## 2. Start the worker

From inside the repo:

```bash
<skill dir>/start-worker.sh <type>/<slug> [--base <branch>] [--setup '<command>']
```

It does these steps:
1. Fetches the repo.
2. Creates the worktree in `~/.herdr/worktrees/<repo>/<type>-<slug>`, from
   the latest default branch.
3. Runs the project's setup there: dependencies, a venv, copied env files.
   New worktrees have none of the untracked files.
4. Starts a Claude worker in it.

Take the setup command from the project's CLAUDE.md, or the project's settings
file.

A worker never goes in a pane beside your own worktree, or in the main
checkout.

## 3. Brief it

Fill in `brief.md` from this skill's folder and send it:

```bash
herdr agent prompt <type>-<slug> "$(cat <filled brief>)"
```

A good brief:
- **Quotes the user exactly.** They may have dictated it. Don't retell it.
- **Says what is known and ruled out,** so the worker doesn't redo it.
- **Says what done looks like:** behaviour, tests, numbers, screenshots.
- **States the project's rules:** who pushes, the limits on heavy work, what
  not to touch.
- **Stays narrow:** one task. Spin off what's unrelated into another worker.

The brief asks the worker to send you its report when it's done, with
Claude Code's session messaging. That's one message, and you hear at once.
Start a wait with the `watch` skill anyway, as the backup for a worker that
forgets or gets stuck.

## Steps in parallel

By default one worker does the whole task; it can use subagents of its own.
Split it only when the steps are large, can run at the same time, and agree
up front on what joins them.

- **Same branch, different files:** give each step a tab in the task's
  workspace, with
  `herdr tab create --workspace <ws> --cwd <worktree> --label <step> --no-focus`.
  Start a worker in the tab's root pane, named `<type>-<slug>-<step>`. Tell
  each worker:
  - which files are its own;
  - to commit only those files, with `git add <paths>` and never `git add -A`;
  - to run tests only on its own files until all the steps are in;
  - which one of them opens the single pull request.
- **The same files, or a pull request each:** use a worktree per step instead.

Requires `herdr`, `jq`, `git` and `claude`.
