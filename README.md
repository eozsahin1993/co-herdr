# herdr-coord

**Run a team of coding agents from your phone.** You talk to one coordinator per
project. It briefs workers in their own git worktrees, waits for them, has
their work reviewed, watches CI, and brings you only what needs you.

Built on [herdr](https://herdr.dev) and
[Claude Code](https://claude.com/claude-code).

```mermaid
flowchart LR
    you(["📱 You"]) -- "Remote Control" --> coord["Coordinator<br/><sub>one per project</sub>"]
    coord -- "kickoff" --> w1["Worker<br/><sub>fix/login-timeout</sub>"]
    coord -- "kickoff" --> w2["Worker<br/><sub>feat/export-csv</sub>"]
    coord -- "kickoff" --> w3["Worker<br/><sub>test/token-refresh</sub>"]
    w1 & w2 & w3 -- "branch + PR" --> gh[("GitHub")]
    coord -. "review · watch · cleanup" .-> gh
    coord -- "done · blocked · failed" --> you
```

## What it feels like

- **You say what you want,** in your own words, from anywhere. Typos and
  dictation are fine.
- **The coordinator never writes code.** It starts a worker per task, each in
  its own worktree and branch, so they never trip over each other.
- **Nothing reaches you unchecked.** Every branch gets a fresh reviewer's skim,
  the coordinator's own look at the diff, and green CI first.
- **You hear about three things only:** done (with the pull request), blocked
  (which worker waits on you) and failed.
- **Questions stay with their task.** You read and answer a worker's question
  in its own pane in herdr. Away from the computer, ask the coordinator what it
  is, and have it pass your answer on.
- **It tidies up after itself.** Finished worktrees and branches go away on
  their own.

## Before you start

| You need | Why | Get it |
|---|---|---|
| [herdr](https://herdr.dev) | the workspaces, worktrees and agents | `brew install herdr` |
| herdr's skill | teaches agents the herdr CLI | `install.sh` adds it, from `herdr --skill` |
| [Claude Code](https://claude.com/claude-code) | the coordinator and the workers, and Remote Control for your phone | see its docs |
| GitHub CLI, logged in | pull requests, CI runs, merges | `brew install gh`, then `gh auth login` |
| `gh stack`, optional | GitHub's own stacked pull requests, for `--prs stacked` | `gh extension install github/gh-stack` |
| `python3`, 3.8 or later | the report and usage panes beside a coordinator | `brew install python`, if `python3` isn't there |
| `git` and `jq` | worktrees, and reading herdr's JSON | `brew install git jq` |

Start coordinators from inside a herdr pane, so they can reach herdr.

## Quick start

```bash
git clone https://github.com/eozsahin1993/herdr-coord ~/herdr-coord
~/herdr-coord/install.sh            # links the command, the role and the skills
```

Then, from any herdr pane:

```bash
coordinator init ~/code/website     # a new project: opens it in herdr, with a coordinator and a general session
coordinator init ~/code/website --no-general   # just the coordinator
coordinator web ~/code/website      # a coordinator with a name you pick: web-coord in herdr, web on your phone
coordinator api ~/code/api --review thorough --merge me
coordinator work ~/code/app --review none --merge you --prs stacked
coordinator --no-repo desk ~/Desk   # one for everything else: research, ideas, odd jobs
coordinator layout                  # in a coordinator's workspace: opens closed dashboard panes again
```

`init` gives a project two phone sessions, like a chat app's default
channels:
- **`website`**, the coordinator: tasks, workers, pull requests.
- **`website-general`**: questions and research, about the project or not.
  It doesn't change the repo, and passes anything to build to the
  coordinator.

In herdr, each has its own worktree under the project, labelled `coordinator`
and `general`. In a folder with no repository, both run in the folder itself,
labelled `website-coord` and `website-general`.

The coordinator gets to work without waiting for you: it asks for any settings
it's missing, starts the hourly cleanup, and picks up any workers already there.

Open the Claude app on your phone. The coordinator is in your Remote Control
sessions under the name you gave it. Tell it what you want.

`install.sh --dry-run` shows what it would link. It keeps anything already in
the way as `<name>.before-herdr-coord`. Because everything is a link, a
`git pull` in the clone updates the role and skills on that machine.

## The dashboard

Every new coordinator opens with three panes beside it:

```
┌───────────────────────────┬──────────────────┐
│                           │ terminal         │
│                           │                  │
│                           ├──────────────────┤
│ Claude, the coordinator   │ report           │
│                           │                  │
│                           │                  │
│                           ├──────────────────┤
│                           │ usage            │
└───────────────────────────┴──────────────────┘
```

- **terminal**: a shell in the coordinator's folder, for you.
- **report**: one row per topic, with its status, how far it is (work, pull request,
  CI, review, merged), the time in that status, its pull request and `+2` for two
  helpers. Topics that wait on you come first: blocked ones in red, then a yellow
  `YOUR REVIEW` for a pull request that waits on your own review. That's every
  one with `Merge: you`, or just the branches with
  `git config branch.<branch>.coordReview you`. The last ten merged pull requests are
  below, as far as there's room.
  The time counts from when the report first saw the status.
- **usage**: how much of your plan's 5-hour and weekly limits is used, and the
  tokens each topic used today.

Topics that don't fit in a pane are counted in a last line.

```
website 13:22:21 · 3 open   1 NEEDS YOU

                                     work    PR      CI      review  merged
▌ ! fix-login-timeout   NEEDS YOU    ◉───────○───────○───────○───────○  4m
▌ ⠸ feat-export-csv     WORKING      ◉━━━━━━━○───────○───────○───────○  12m  +2
▌ ✓ test-token-refresh  YOUR REVIEW  ●━━━━━━━●━━━━━━━●━━━━━━━◉───────○  1h 35m  #42
```

```
Claude limits 13:22:21 · updated 2m ago

 5 hours ███████████▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒  37%  resets in 2h 29m

 week    ███████████████████▒▒▒▒▒▒▒▒▒▒▒  64%  resets in 2d 7h

tokens today

● feat-export-csv     ██████████████████████████████   5.7M
  fix-login-timeout   ████████████                     2.3M
```

It's all plain scripts, so it costs no tokens: herdr is asked every 5 seconds,
GitHub every 2 minutes, and the tokens are counted from Claude Code's logs on
this computer. Only the counts are taken from those.

Claude Code gives the plan limits only to a status line, and only on a Claude
subscription. So coordinators and workers start with a small one, passed
with `claude --settings`, that saves the numbers. Your settings files aren't
changed, and if you have a status line of your own, it still shows.

If you closed a pane, herdr's server restarted, or your coordinator is older than
the dashboard, run this in any pane of the coordinator's workspace:

```bash
coordinator layout
```

It opens the panes that are missing, and starts the report and the usage again
where they fell back to a shell. It goes by the panes' names, so keep those. Panes
of your own, and any pane that runs something else, stay as they are. If you moved
things so that a missing pane has no clear place, it says so and opens none. The
coordinator runs it too, at each start, restart and compaction.

After a restart of its server, herdr brings the coordinator's conversation back
without its role, its status line and Remote Control, as it doesn't keep the
options Claude was started with. For those, remove the coordinator's worktree and
branch, and start a new one with `coordinator`.

After an update from a version without the dashboard, run `install.sh` once more.

## The skills

Each skill is a folder with a `SKILL.md`, plus scripts for the parts that must
be exact. Claude Code loads the skill when the task calls for it. The
coordinator role tells it when.

| Skill | What it's for | The exact part |
|---|---|---|
| [**kickoff**](skills/kickoff/SKILL.md) | Start a worker on one task, and brief it well | `start-worker.sh`, `brief.md` |
| [**watch**](skills/watch/SKILL.md) | Wait for a worker or a CI run without polling, and pick lost waits up again | `wait-worker.sh`, `watch-ci.sh`, `quiet.sh` |
| [**review**](skills/review/SKILL.md) | Review every diff, as much as you set: a skim, a full review, or none | the reviewer brief |
| [**cleanup**](skills/cleanup/SKILL.md) | Remove worktrees once nothing is open in them | `sweep.sh`, `sweep-loop.sh` |
| [**coord-settings**](skills/coord-settings/SKILL.md) | See and change how the coordinator works in a project | `settings.sh` |

### kickoff

```bash
start-worker.sh fix/login-timeout --setup 'npm ci'
herdr agent prompt fix-login-timeout "$(cat brief.md)"
```

`start-worker.sh` does four things:
1. Fetches the repo.
2. Creates a worktree on `fix/login-timeout` from the latest default branch.
3. Runs your setup in it. A new worktree has no `node_modules`, `.venv` or
   `.env`.
4. Starts a Claude worker named `fix-login-timeout`, on the project's worker
   model if you set one. `--model opus` picks one for this task.

`brief.md` is the template for the brief. It quotes you word for word, says
what's known, what done looks like, and the rules.

For large steps that can run at the same time, the skill explains when to
give each step its own tab in one worktree, and when to give each its own
worktree.

### watch

```bash
wait-worker.sh fix-login-timeout            # returns: blocked, or settled
wait-worker.sh fix-login-timeout --commit   # ...and whether it has committed, with a clean tree
wait-worker.sh fix-login-timeout --next     # ...it was blocked, and has gone on since
watch-ci.sh fix/login-timeout               # returns: fix/login-timeout 3f2a1c9 success 812345
quiet.sh                                    # every worker: read it, or wait for it
```

The waits run in the background, and the coordinator acts when they return. They
are the only signal: workers send no messages. A worker ends its turn with its
report or its question, and puts what matters for good in the pull request.
`wait-worker.sh` also waits out a worker's own background jobs, so "I'll let
you know when the run ends" doesn't count as finished. `watch-ci.sh` goes
through `gh run list`, which works even with tokens that can't read
`gh pr checks`.

A wait can get lost when the coordinator restarts or its conversation is
compacted. So at those moments it runs `quiet.sh`, reads the workers whose turn is
over, and waits again for the others.

### review

By default (`--review skim`), before a branch goes up, a reviewer subagent skims the diff. It hasn't seen the
coordinator's reasoning, so it isn't anchored on it. It reports only major
flaws, security problems, private data leaking into the repo, and docs that
contradict the code, in under 150 words. `thorough` runs a full code review
instead, and `none` leaves the review to you. The skill holds the briefs, and
how to act on what comes back.

### cleanup

```bash
sweep.sh                       # every worker worktree of this repo, with a verdict
sweep.sh --remove w4D w4E      # remove those still "done": worktree, worker, branches
sweep-loop.sh                  # remove what's "done" every hour, until the session ends
```

| verdict | meaning |
|---|---|
| `done` | everything is in the default branch, or in its merged pull request |
| `keep` | an open pull request, a working or blocked worker, a background job, uncommitted files, a hold, or a branch with nothing committed yet |
| `ask` | commits in no merged pull request, so only you can say they're abandoned |

The coordinator sweeps after every merge and at each start. In between,
`sweep-loop.sh` does it every hour. It's a plain script, so it costs no tokens. It
leaves alone any worktree whose worker is working or blocked. A worktree stays only while something in it is open, including
anything that waits on you.

## Your settings, per project

The first time a coordinator starts in a project, it asks you four things,
with the defaults marked. Or set them with flags when you start it, and it
won't ask:

| flag | values | default |
|---|---|---|
| `--review` | `skim`: a fresh reviewer, major problems only · `thorough`: a full code review · `none`: you review it yourself | `skim` |
| `--merge` | `you`: you review and merge on GitHub · `me`: the coordinator merges once review and CI pass | `you` |
| `--prs` | `single`: one pull request per task · `stacked`: small ones, each built on the last, for teams that review actively. A GitHub stack where the repo allows it, else a plain chain of bases | `single` |
| `--permissions` | `auto`: ordinary steps run, risky ones are checked · `manual`: you approve each step · `acceptEdits`: edits run, commands ask. The coordinator and its workers both get it | `auto` |
| `--workers` | how many workers may be busy at once; the coordinator queues the rest. Your dial between speed and tokens: lower it when you're near your usage limit | none |
| `--worker-model` | `auto`: the coordinator picks for each task, Sonnet for clear, mechanical work and Opus for the rest · or one model for every worker, such as `sonnet` or `opus`. It won't ask about this one | Claude Code's default |

Change any of them later: type `/coord-settings` to see them and pick new
values, tell the coordinator, start it again with a flag, or edit the file. Everything else, tell the coordinator once,
and it holds for that project from then on:
"merge it yourself after CI", "two workers at most", "run `make setup` in new
worktrees". It writes each one as a line in
`~/.claude/herdr-coord/projects/<repo>.md` and tells you what it added.
An instruction for one task ("skip the review here") counts for that task
only, and isn't written down.

You can read the file in a minute. Keep it in your own dotfiles if you like,
so every machine gets it. Rules for your whole team belong in the repo's
`CLAUDE.md` instead.

## What's in here

```
bin/coordinator          starts a coordinator: Remote Control, the role, its own worktree
roles/coordinator.md     the coordinator's role, loaded as its system prompt
dashboard/               the panes beside a coordinator, and the status line that saves the limits
skills/kickoff/          start and brief a worker
skills/watch/            wait for workers and CI
skills/review/           a fresh skim of every diff
skills/cleanup/          remove finished worktrees
skills/coord-settings/   see and change a project's settings
install.sh               links it all into ~/.local/bin and ~/.claude
```

Installed, it's linked into three places:
- `~/.claude/herdr-coord/`: the role, the dashboard, your settings per project
  in `projects/`, and what the scripts remember in `state/`;
- `~/.claude/skills/`: the skills;
- `~/.local/bin/coordinator`: the command.

## Permissions

Coordinators and workers run in Claude Code's `auto` permission mode by
default. Ordinary steps run without asking, and risky ones are checked or
blocked. `--permissions manual` suits a repo where a person must approve each
step. Skipping the checks altogether (`--dangerously-skip-permissions`) isn't
offered, on purpose. A coordinator reaches your phone, pushes and merges, and
reads untrusted text all day: pull request comments, web pages, worker
reports. Claude Code recommends skipping the checks only in sandboxes with no
internet access.

## Remote Control

Workers get no Remote Control, so they never reach your phone: their
coordinator does. Keep `remoteControlAtStartup` set to `false` in
`~/.claude/settings.json`. The `coordinator` command turns Remote Control on
for coordinators only.

## Checks

```bash
tests/run.sh          # ShellCheck, then the tests
tests/run.sh sweep    # one test file: tests/test-sweep.sh
```

It needs `git`, `jq`, `python3` and `shellcheck`. The tests use a fake `herdr` and `gh`
and a temp home folder, so they touch nothing of yours. CI runs the same
command on every pull request and on `main`.

## License

MIT. See [LICENSE](LICENSE).
