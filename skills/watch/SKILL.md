---
name: watch
description: "Wait for a herdr worker to finish its turn, or for a branch's CI run to finish, in the background and without polling, and list the workers to read or wait for again. Use as a coordinator after briefing a worker or pushing a branch, when a worker is blocked, and at each start, restart or compaction."
---

# Watch

A coordinator doesn't poll. After each prompt to a worker and each push, it
starts one background wait and acts when that returns. Both scripts are in this
skill's folder; run them with the Bash tool's `run_in_background`.

## A worker

```bash
<skill dir>/wait-worker.sh <agent>            # its turn is over
<skill dir>/wait-worker.sh <agent> --commit   # ...and whether it has committed, with a clean tree
<skill dir>/wait-worker.sh <agent> --next     # it was blocked: it has gone on, and that turn is over
```

It returns on:

- `blocked`: the worker waits on an approval or a question. Tell the user which
  worker is blocked, in one line and a push notification, but not what it asks:
  they read and answer it in the worker's pane. Don't answer it yourself.
- `settled` or `done`: it is done or idle, and no background shell of its own
  still runs. A worker that says "I'll be notified when the run ends" isn't
  finished, and this waits past that.

Then read its last message with
`herdr agent read <agent> --source recent-unwrapped --lines 80`. A report is a
claim: verify it. A question means it is blocked too, though herdr calls it
idle: treat it the same.

After either kind of blocked, wait again with `--next`. It returns only once the
worker has gone on and ended that turn, whether the user answered it in its pane
or had you relay the answer. The wait is the only signal: workers don't message
you.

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
<skill dir>/quiet.sh
```

The backup for a wait that was lost: run it at each start, restart and
compaction. Each line is one worker, with its herdr status and its open pull
request, and starts with what to do:

- `read`: its turn is over, it's blocked, or herdr can't tell. Read it, and take
  the next step.
- `wait`: it's working, or a background job of its own is. Start a wait again,
  unless one still runs.

## Tuning

For CI, `WAIT_FIRST` (seconds before the first look, default 30) and
`WAIT_EVERY` (between looks, default 90) can be set in the environment.
`WAIT_START_MS` (default 30000) is how long `wait-worker.sh` gives a prompt
just sent to start a turn.

`wait-worker.sh`, `quiet.sh` and the cleanup skill's `sweep.sh` share
`background-job.sh`, which finds a running background job in the footer of Claude
Code's screen, and nowhere else on it.

Requires `herdr`, `jq`, `git` and, for CI, `gh`.
