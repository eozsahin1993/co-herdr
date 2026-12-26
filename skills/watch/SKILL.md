---
name: watch
description: "Wait for a herdr worker to finish its turn, or for a branch's CI run to finish, in the background and without polling, and list workers that have gone quiet. Use as a coordinator after briefing a worker or pushing a branch, and at each hourly check-in."
---

# Watch

A coordinator doesn't poll. After each prompt to a worker and each push, it
starts one background wait and acts when that returns. Both scripts are in this
skill's folder; run them with the Bash tool's `run_in_background`.

## A worker

```bash
<skill dir>/wait-worker.sh <agent>            # its turn is over
<skill dir>/wait-worker.sh <agent> --commit   # ...and it has committed, with a clean tree
```

It returns on:

- `blocked`: the worker waits on an approval or a question. Read it with
  `herdr agent read <agent> --source recent-unwrapped --lines 80`. Don't
  answer it yourself: put it to the user.
- `settled` or `done`: it is done or idle, and no background shell of its own
  still runs. A worker that says "I'll be notified when the run ends" isn't
  finished, and this waits past that.

Then read what it reported. A worker saying it's done is a claim: verify it.

## A branch's CI

```bash
<skill dir>/watch-ci.sh <branch> [<branch>...]
```

It prints `<branch> <sha> <conclusion> <run id>` once the run of the branch's
head commit has completed. For the failing jobs and their logs:

```bash
gh run view <run id> --json jobs --jq '.jobs[] | "\(.name) \(.conclusion)"'
gh api repos/<owner>/<repo>/actions/jobs/<job id>/logs
```

`wait-worker.sh` is built on `herdr agent wait`, which blocks until the
worker's state changes. It costs no tokens and returns at once. Asking a worker
whether it's done would cost a turn on both sides, and interrupt it.

## Quiet workers

```bash
<skill dir>/quiet.sh               # idle, done or unknown for 60+ min with no background job, and every blocked one
<skill dir>/quiet.sh --minutes 30  # a shorter limit
<skill dir>/quiet.sh --all         # every worker, with its status and minutes in it
```

Each line shows the worker, its status, the minutes in it, and its open pull
request. herdr reports no times, so the script keeps when it first saw each
status in `~/.claude/herdr-coord/state/<project>.tsv`. The first run starts
the clock. Run it at each hourly check-in; the role says what to do with what
it shows.

## A worker's own report

Tell workers in the brief to send their report to you when they're done, with
Claude Code's session messaging, and keep the wait as the backup. Don't have
them use `herdr agent prompt` on you: that types into your input as if the
user had typed it, so a worker's words would pass for the user's.

## Tuning

For CI, `WAIT_FIRST` (seconds before the first look, default 30) and
`WAIT_EVERY` (between looks, default 90) can be set in the environment.
`WAIT_START_MS` (default 30000) is how long `wait-worker.sh` gives a prompt
just sent to start a turn.

Requires `herdr`, `jq`, `git` and, for CI, `gh`.
