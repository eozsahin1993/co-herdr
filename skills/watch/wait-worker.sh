#!/usr/bin/env bash
# Wait, without polling from the conversation, until a herdr worker has finished
# its turn: blocked on a question, or done/idle with no background shell of its
# own still running. With --commit, also wait for a new commit and a clean tree,
# for a worker whose job ends in a commit.
#
#   wait-worker.sh <agent> [--commit]
#
# Prints "<agent> blocked", "<agent> settled" or "<agent> done" and, with
# --commit, the new commits. Run it in the background and act when it returns.
set -euo pipefail

usage() { echo "usage: wait-worker.sh <agent> [--commit]" >&2; exit 2; }
[[ $# -ge 1 && $# -le 2 ]] || usage
agent=$1
commit=false
[[ ${2:-} == --commit ]] && commit=true
[[ $# -eq 2 && $commit == false ]] && usage

status() { herdr agent get "$agent" 2>/dev/null | jq -r '.result.agent.agent_status // empty'; }
cwd=$(herdr agent get "$agent" | jq -er '.result.agent.cwd') || { echo "no live agent named $agent" >&2; exit 1; }
start=$(git -C "$cwd" rev-parse HEAD 2>/dev/null || true)

sleep "${WAIT_FIRST:-30}"  # give a prompt just sent time to start a turn
while :; do
  s=$(status)
  [[ -z $s ]] && { echo "$agent gone"; exit 1; }
  [[ $s == blocked ]] && { echo "$agent blocked"; exit 0; }
  if [[ $s == done || $s == idle ]] \
     && ! herdr agent read "$agent" --source visible 2>/dev/null | grep -qE 'shells? still running|[0-9]+ shells?( ·|$)'; then
    if ! $commit; then echo "$agent settled"; exit 0; fi
    head=$(git -C "$cwd" rev-parse HEAD)
    if [[ $head != "$start" && -z $(git -C "$cwd" status --porcelain) ]]; then
      echo "$agent done"
      git -C "$cwd" log --oneline "$start..$head"
      exit 0
    fi
  fi
  sleep "${WAIT_EVERY:-60}"
done
