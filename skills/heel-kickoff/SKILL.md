---
name: heel-kickoff
description: "Start the lead of a topic: its own herdr worktree and branch, the project's setup, Claude in its first tab, and a complete brief. Or, as a lead, open a worker in a tab of your worktree. Use as a coordinator whenever work should be handed over, and as a lead for each part of the topic that can run beside the others."
user-invocable: false
---

# Kickoff

One topic gets one worktree and one lead, the agent in its first tab, which owns
it from plan to green pull request. A lead can open workers in more tabs, for parts
of the topic. The brief is the only context each has, so it decides how well they do.

Steps 1 to 3 are for a coordinator. A lead needs only "Workers", at the end.

## 1. Name the work

Name it after its conventional-commit type: the branch is `<type>/<slug>`
(`fix/login-timeout`, `test/token-refresh`), and the lead's name,
folder and workspace are `<type>-<slug>`. Keep the slug to about 15
characters: herdr's sidebar is narrow, and its names stop at 32.

## 2. Write the brief

Fill in `brief.md` from this skill's folder, as a file in a temporary folder. Keep it short: the goal, the
user's words, what's decided, what done looks like. How a lead works is in `lead.md`,
which the brief has it read: don't repeat that.

A good brief:
- **Quotes the user exactly.** They may have dictated it. Don't retell it.
- **Says what is known and ruled out,** so the lead doesn't redo it.
- **Says what done looks like:** behaviour, tests, numbers, screenshots.
- **States what this topic adds to the rules:** the `Review:` setting, limits on heavy
  work, what not to touch.
- **Stays narrow:** one topic. What's unrelated gets a lead of its own. More on the
  same topic goes to the lead it has.

## 3. Start the lead

From inside the repo:

```bash
<skill dir>/start-lead.sh <type>/<slug> --brief <filled brief> [--base <branch>] [--setup '<command>'] [--model <model>] [--effort <effort>]
```

It does these steps:
1. Fetches the repo.
2. Creates the worktree in `~/.herdr/worktrees/<repo>/<type>-<slug>`, from
   the latest default branch.
3. Runs the project's setup there: dependencies, a venv, copied env files.
   New worktrees have none of the untracked files.
4. Starts Claude, the lead, in its first tab, `lead`.
5. Sends it the brief, and waits until it works.

Take the setup command from the project's CLAUDE.md, or the user's rules in
`settings.sh show` (the heel-settings skill). What it prints is kept only if it fails, in a file the script names.

Then have the heel-watch skill's `listen.sh` running: it is what tells you that the lead is
done or blocked. One that runs already listens for this one too. The lead sends no message. It asks the user with the
AskUserQuestion tool, which shows it as blocked, and ends its turn with its report
as its last message.

### When there's no place for it

The user's limit `Busy at once` counts leads and workers that work or are blocked. When it's reached, or others
were queued before, the script says `queued` and starts nothing: the topic is kept in a file, with its whole brief and
its options, and is a gray row in the user's report. So it's safe to forget. The heel-watch skill's `listen.sh` and
`quiet.sh`, and `sweep.sh`, print it as `start` once there's a place. Then:

```bash
<skill dir>/start-lead.sh <type>/<slug>        # it has the brief and the options. It starts from the latest default branch
<skill dir>/queue.sh                           # all that are queued, in their order
<skill dir>/queue.sh brief <type>/<slug>       # the brief of one
<skill dir>/queue.sh first <type>/<slug>       # the user wants this one next
<skill dir>/queue.sh drop <type>/<slug>        # they don't want it any more
```

To change its brief, run `start-lead.sh` with `--brief` again: it keeps its place. A start that was cut off, or whose setup
failed, goes on with the same command. It never sends a brief twice.

### When it starts without its brief

A question at its start, such as whether to trust the folder, stops the lead before it has the brief. The script says so, and
with which command it gets it. For a queued one that is `start-lead.sh <type>/<slug>` again. For any other, once it's ready:

```bash
~/.claude/skills/heel-watch/tell-agent.sh <type>-<slug> - < <filled brief>
```

### Which model and effort

The project's `Lead model:` and `Lead effort:` decide for leads, `Worker model:` and
`Worker effort:` for workers:
- **Not set:** leave `--model` and `--effort` out. It gets the agent's own default.
- **Set, such as `sonnet` or `high`:** leave them out too. The script passes them on.
- **The model is `auto`:** you pick for each topic, or as a lead for each worker, with
  `--model`, and with `--effort` if it matters. Use `sonnet` for clear, mechanical work,
  and `opus` for design, debugging or unclear scope. Say which one you used in your report.

`--model` and `--effort` each beat their setting, for when the user asks for one on this
topic. `default` there is the agent's own. The script starts nothing with an effort the agent doesn't
have. If it says anything else about them, such as that the model has no effort levels, tell the user.

With `auto`, if a lead on Sonnet struggles (it goes in circles, or its work
keeps failing review), move it to Opus in the same worktree. Once it's idle,
end its session with `herdr agent prompt <name> "/exit"`, then continue the
same conversation in the same pane, and prompt it to go on:

```bash
<skill dir>/start-lead.sh <type>/<slug> --again <its pane> --model opus    # and --effort, if it matters
```

Don't start it with `herdr agent start` yourself: a restart of herdr would bring back the old model and permission
mode. Don't switch with `/model` either: it also changes the user's own default model.

### Where it runs

A lead never goes in a pane beside your own worktree, or in the main
checkout.

## Without a code repository

For a coordinator that was started in place, in a folder without a code repository. One other
session makes all changes there. It gets a herdr workspace of its own, and no Remote Control:

```bash
herdr workspace create --cwd "$PWD" --label <project>-work --no-focus   # prints its root_pane's pane_id
herdr agent start <project>-work --kind claude --pane <pane id> -- --permission-mode <the project's Permissions, or auto>
~/.claude/skills/heel-watch/tell-agent.sh <project>-work - <<'END'
<the task, with the user's words, what's decided and what done looks like>
END
```

Add `--model` and `--effort` if `Lead model:` and `Lead effort:` name them. Wait for it with
`wait-agent.sh <project>-work`, and check its report. Keep it for the
next tasks: `herdr agent list` shows whether it still runs. Start another beside it only for
work in a separate subfolder that can run at the same time.

## Workers

For a lead. Do a simple topic alone, without workers. When a topic has separate parts
that share no files and are worth running side by side, give each its own worker in its
own tab, named after its task: implementing a module, writing tests, research, a long
test run to dig into. These are examples, not roles: a worker can do any such part.
Parts that would touch the same files stay with you, and a subagent does for anything
short.

```bash
<skill dir>/start-worker.sh <tab name> [--model <model>] [--effort <effort>]     # exporter, tests, research
~/.claude/skills/heel-watch/tell-agent.sh <lead>-<tab name> - < <filled worker-brief.md>
~/.claude/skills/heel-watch/wait-agent.sh <lead>-<tab name>     # with run_in_background
```

The worker's name is cut to fit when the lead's is long: use the one the script
prints. The script opens the tab in your worktree and starts Claude in it, with the
project's permission mode, `Worker model:` and `Worker effort:`. It refuses when the project's
limit `Busy at once` (`Workers:`), which counts leads too, is reached: then do that part yourself.
Workers send no notifications, can't ask the user, and can't start workers.

- **Fill in `worker-brief.md`** from this skill's folder. Give it a part, with the
  files that are its own, or none. One that implements commits its own files on your
  branch; you review them, and push.
- **Tell it more with the heel-watch skill's `tell-agent.sh <worker> '<text>'`.** It says whether it was read, and puts
  "From your lead:" before it, as its brief has it. Whatever else was typed in its
  tab is then the user's: nothing is merged until the coordinator has asked you about it. And after a restart it only goes
  on by itself with what you asked for.
- **Always have a wait running** in the background for each busy worker. It wakes
  you when the worker is done, and until then it keeps your own turn from looking
  finished to the coordinator.
- **`blocked` is an approval** in the worker's tab: ask the user for it with
  AskUserQuestion, naming the tab. A question for you is its last message: answer
  with `tell-agent.sh`, or ask the user if it's theirs.
- **Its report is a claim:** check the work. Then close its tab with the command
  the script printed.


Requires `herdr`, `jq`, `git` and `claude`.
