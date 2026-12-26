---
name: watch
description: "Wait for a herdr worker to finish its turn, or for a branch's CI run to finish, in the background and without polling. Use as a coordinator after briefing a worker or pushing a branch."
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

## Tuning

`WAIT_FIRST` (seconds before the first look, default 30) and `WAIT_EVERY`
(between looks, 60 for workers, 90 for CI) can be set in the environment.

Requires `herdr`, `jq`, `git` and, for CI, `gh`.
