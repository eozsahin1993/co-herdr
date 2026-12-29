#!/usr/bin/env bash
# Wait, with herdr's own event-based wait and no polling, until an agent has finished
# its turn: blocked on a question, or done/idle with no background shell of its
# own still running. With --commit, also say whether it has made a new commit
# and left a clean tree, for one whose job ends in a commit.
#
#   wait-agent.sh <agent> [--commit] [--next]
#
# --next is for one that waits on an answer: it first waits, however long,
# for it to go on, whoever answers it. Without it, one still blocked
# returns "blocked" again at once.
#
# Prints "<agent> blocked", "<agent> settled" or, with --commit,
# "<agent> done" and the new commits. Run it in the background and act when it returns.
# For a coordinator, the settings in force are below that, as it decides next what to do with
# the topic, and what it read at its start may be long ago, or have changed since. And so is what else can go on
# or start now: see waiting.sh. That also after "<agent> gone": its place is free.
#
# The agent is a lead or a lead's worker. wait-worker.sh is this script's old name,
# which sessions from before the change still use.
set -euo pipefail
# shellcheck source=skills/coh-watch/background-job.sh
source "$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)/background-job.sh"

usage() { echo "usage: wait-agent.sh <agent> [--commit] [--next]" >&2; exit 2; }
[[ $# -ge 1 && $1 != -* ]] || usage
agent=$1; shift
commit=false next=false
for flag in "$@"; do
  case $flag in
    --commit) commit=true ;;
    --next) next=true ;;
    *) usage ;;
  esac
done

status() { herdr agent get "$agent" 2>/dev/null | jq -r '.result.agent.agent_status // empty'; }
here=$(git rev-parse --show-toplevel 2>/dev/null || true)
can_go_on() { "$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)/waiting.sh" 2>/dev/null || true; }
found=$(herdr agent get "$agent" || true)
# One that is gone has left a place. A lead's own workers have its worktree's name.
cwd=$(jq -er '.result.agent.cwd' <<<"$found") || {
  echo "no live agent named $agent" >&2
  [[ -z $here || $agent == "${here##*/}"-* ]] || can_go_on
  exit 1
}
kind=$(jq -r '.result.agent.agent // empty' <<<"$found")
start=$(git -C "$cwd" rev-parse HEAD 2>/dev/null || true)

# in_force: not for a lead that waits for a worker in its own worktree.
in_force() {
  [[ -n $here && $(git -C "$cwd" rev-parse --show-toplevel 2>/dev/null) != "$here" ]] || return 0
  "$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)/../coh-settings/settings.sh" line 2>/dev/null \
    || echo "in force now: unknown, as the settings can't be read. The coh-settings skill's settings.sh show says why"
  can_go_on
}
gone() { echo "$agent gone"; in_force; exit 1; }
busy() { herdr agent read "$agent" --source visible 2>/dev/null | shows_background_job "$kind"; }

# herdr's own wait blocks until the agent's state changes, so nothing polls.
if $next; then
  # One that is blocked goes on by working, or by ending its turn there.
  states=(--until working --until blocked)
  [[ $(status) == blocked ]] && states=(--until working --until idle --until "done")
  herdr agent wait "$agent" "${states[@]}" >/dev/null || gone
fi
# A prompt just sent may not have started a turn yet: wait for it to. The same
# goes for a question just closed, with its answer still to be sent (answer.sh).
herdr agent wait "$agent" --until working --until blocked --timeout "${WAIT_START_MS:-30000}" >/dev/null 2>&1 || true
while :; do
  herdr agent wait "$agent" >/dev/null || gone   # idle, done or blocked
  s=$(status)
  [[ $s == blocked ]] && { echo "$agent blocked"; exit 0; }
  if busy; then
    # Idle, but a background job of its own still runs. It takes a new turn
    # when the job ends: wait for that turn to start, then for it to end.
    herdr agent wait "$agent" --until working --until blocked >/dev/null || gone
    continue
  fi
  if ! $commit; then echo "$agent settled"; in_force; exit 0; fi
  head=$(git -C "$cwd" rev-parse HEAD)
  if [[ $head != "$start" && -z $(git -C "$cwd" status --porcelain) ]]; then
    echo "$agent done"
    git -C "$cwd" log --oneline "$start..$head"
    in_force; exit 0
  fi
  # Its turn is over without one: it may have ended with a question, and this
  # wait is the only signal.
  echo "$agent settled, without a new commit and a clean tree"; in_force; exit 0
done
