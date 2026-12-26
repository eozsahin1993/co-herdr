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
<skill dir>/start-worker.sh <type>/<slug> [--base <branch>] [--setup '<command>'] [--model <model>]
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

### Which model

The project's `Worker model:` setting decides:
- **Not set:** leave `--model` out. The worker gets Claude Code's default.
- **A model, such as `sonnet`:** leave `--model` out too. The script passes it on.
- **`auto`:** you pick for each task, with `--model`. Use `sonnet` for clear,
  mechanical work, and `opus` for design, debugging or unclear scope. Say
  which one you used in your report to the user.

`--model` beats the setting, for when the user asks for a model on one task.

With `auto`, if a Sonnet worker struggles (it goes in circles, or its work
keeps failing review), move it to Opus in the same worktree. Once it's idle,
end its session with `herdr agent prompt <name> "/exit"`, then continue the
same conversation in the same pane:

```bash
herdr agent start <name> --kind claude --pane <pane> -- \
  --continue --model opus --permission-mode <the project's Permissions, or auto>
```

If several workers share the worktree, use `--resume <session id>` instead of
`--continue`, which takes the folder's latest conversation. Don't switch with
`/model`: it also changes the user's own default model.

### Where it runs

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

Then start a wait with the `watch` skill: it is what tells you that the worker
is done or blocked. The worker sends no message. It ends its turn with its
report, or its question, as its last message, and puts what matters for good in
the pull request description.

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
