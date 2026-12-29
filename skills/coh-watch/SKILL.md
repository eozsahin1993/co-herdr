---
name: coh-watch
description: "Wait for a lead or a worker to finish its turn, or for a branch's CI run to finish, in the background and without polling, pass the user's answer on to a blocked lead, write down that the user wants to review a topic or says it can be merged, check that a topic may be merged, and list the leads to read or wait for again. Use as a coordinator after briefing a lead, when one is blocked, when the user says who reviews or merges a topic, right before each merge, and at each start, restart or compaction; and as a lead after briefing a worker or pushing a branch."
user-invocable: false
---

# Watch

Don't poll. After each prompt to an agent and each push, start one background
wait and act when it returns. A coordinator waits for its leads, and a lead for its
own workers and its branch's CI. The scripts are in this skill's folder; run the two
waits with the Bash tool's `run_in_background`.

## A lead or a worker

```bash
<skill dir>/wait-agent.sh <agent>            # its turn is over
<skill dir>/wait-agent.sh <agent> --commit   # ...and whether it has committed, with a clean tree
<skill dir>/wait-agent.sh <agent> --next     # it was blocked: it has gone on, and that turn is over
```

It returns on:

- `blocked`: it waits on an approval or a question. As a coordinator, tell the user
  which lead is blocked, in one line and a push notification, but not what it asks:
  they read and answer it in its pane. Don't answer it yourself.
- `settled` or `done`: it is done or idle, and no background shell of its own
  still runs. One that says "I'll be notified when the run ends" isn't
  finished, and this waits past that.

When a lead's turn is over, it also prints the settings in force, for its coordinator. Go by that line
for the settings, not by what you remember of them.

Then read its last message with
`herdr agent read <agent> --source recent-unwrapped --lines 40`, and more lines only
if its start is cut off. A report is a claim: verify it. Leads ask with the AskUserQuestion tool, so a question shows as
blocked. If a lead still ended its turn with one in plain text, tell it to ask with
that tool. A worker has no such tool: its question is for its lead.

After `blocked`, wait again at once with `--next`, before any answer is passed on. It returns only once the agent has gone
on and ended that turn, whether the user answered it in its pane or had you
pass the answer on. The wait is the only signal: agents don't message you.

## Passing an answer on

Only when the user asks you to, for example from the phone:

```bash
<skill dir>/answer.sh <lead> '<their answer, in their words>'
```

`herdr agent prompt` refuses a blocked agent, so this closes the question first,
then sends the answer. A `--next` wait already running stays right. It refuses an
approval: the user answers that in the lead's pane. It looks again before each key,
and stops if the lead shows anything but that question.

## Before a merge

```bash
<skill dir>/may-merge.sh <branch> <the commit you checked>
```

It looks at the project's `Merge:` setting, what the user said about this topic, a hold, the open pull
request, that its head is the commit you checked, and CI on that commit. Each
`no` rules the merge out. Each `if` is for you to judge, and so are the user's rules, which it prints first. `yes` comes with the
option for `gh pr merge` that takes that commit and no later one. It can't see
whether the user wrote to the lead since its report: read that yourself.

## What the user said about a topic

```bash
<skill dir>/topic.sh <branch> review '<their words>'   # they want to review this one: no merge until they say so
<skill dir>/topic.sh <branch> merge '<their words>'    # they say it can be merged
<skill dir>/topic.sh <branch> hold ['<why>']           # they're talking with its lead, or it's to be kept
<skill dir>/topic.sh <branch> release                  # that is over
<skill dir>/topic.sh <branch> waits <other branch>     # it needs that topic's work: it waits until that is merged
<skill dir>/topic.sh <branch> go                       # it needn't wait any more
<skill dir>/topic.sh <branch>                          # what is written down
```

For coordinators and leads: whoever they said it to runs it. An apostrophe in their words is written `'\''`.

- **`review`**: quote what they said, or their rule that wants to be asked about this kind of topic. No words of
  theirs, no review: with `Merge: me` it refuses.
- **`merge`**: quote what they said about merging this pull request, or their rule that says to merge its kind,
  never a broad one such as "don't wait for me". With `Merge: you`, `may-merge.sh` says `no` until that is there.
  It also says if there were commits since.
- **`unreview`** takes off a review without words of theirs. If the words that are there don't ask for one, tell
  the user in a line, and ask.

## A topic that waits for another

`topic.sh <branch> waits <other branch>` is for two topics of this project, one deep: not for one that waits itself.
The user's report then says `waiting` for it, and `may-merge.sh` says `no`. Whether the other one is merged comes from
GitHub and git each time, also if its branch was renamed or removed. `waiting.sh` prints what can go on, and what is
queued and has a place now. You needn't run it: `wait-agent.sh` (also when it says `gone`), `quiet.sh` and the coh-cleanup
skill's `sweep.sh` do. Its lines begin with:

- `go`: the other one is merged. Tell the lead to merge the default branch in and to go on. The line is gone
  once its branch has that work.
- `ask`: the other one was closed or dropped without a merge. Ask the user what becomes of this one, then
  `topic.sh <branch> go`, or `waits` for another.
- `start`: a queued topic has a place. Run the `start-lead.sh` that it names.
- `still`, `queue`: nothing to do. Only `quiet.sh` and `waiting.sh --all` print those.

## A branch's CI

```bash
<skill dir>/watch-ci.sh <branch> [<branch>...]
```

It prints `<branch> <sha> <conclusion> <run id>` once every run of the branch's
head commit has completed. The conclusion is `success` only if none went wrong. Else
the line is about one that did, with its workflow's name at the end: `cancelled` can also
mean that no runner ever came, so start that one again with `gh run rerun <run id>`. It
prints `no CI run` with exit status 1 if none has shown up
after a few looks: the repo may have no CI for that change, or the pull request a
conflict. For the failing jobs and their logs, which are long, so search the file:

```bash
gh run view <run id> --json jobs --jq '.jobs[] | "\(.name) \(.conclusion)"'
gh api repos/<owner>/<repo>/actions/jobs/<job id>/logs >"${TMPDIR:-/tmp}/ci.log"
grep -nEi 'error|fail' "${TMPDIR:-/tmp}/ci.log" | tail -n 20
```

`wait-agent.sh` is built on `herdr agent wait`, which blocks until the
agent's state changes. It costs no tokens and returns at once. Asking an agent
whether it's done would cost a turn on both sides, and interrupt it.

## Quiet leads

```bash
<skill dir>/quiet.sh
```

The backup for a wait that was lost: run it at each start, restart and
compaction. Each line is one lead, with its herdr status and its open pull
request, and starts with what to do:

- `read`: its turn is over, it's blocked, or herdr can't tell. Read it, and take
  the next step.
- `wait`: it's working, or a background job of its own is. Start a wait again,
  unless one still runs.

A topic on hold, for the user to review, or that they said can be merged, says so at the end of its line,
in their words. The first two are listed even when the lead is gone. Below the leads are the topics that wait
for another one, and the queued ones.

## Tuning

For CI, `WAIT_FIRST` (seconds before the first look, default 30),
`WAIT_EVERY` (between looks, default 90) and `WAIT_LOOKS` (looks that find no run
before it gives up, default 5) can be set in the environment.
`WAIT_START_MS` (default 30000) is how long `wait-agent.sh` gives a prompt
just sent to start a turn.

`wait-agent.sh`, `quiet.sh` and the coh-cleanup skill's `sweep.sh` share
`background-job.sh`, which finds a running background job on an agent's screen. How each
kind of agent shows one is in `agents/`: for Claude Code in the footer, and nowhere else.

Requires `herdr`, `jq`, `git` and, for CI, `gh`.
