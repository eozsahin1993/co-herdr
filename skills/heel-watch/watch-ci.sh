#!/usr/bin/env bash
# Wait until every CI run of the head commit of any of the given branches has finished, and
# print one line for each such branch: "<branch> <sha> <conclusion> <run id>". It's success only if
# no run went wrong. Else it's the conclusion and the id of one that did, a failure before a run that
# was cancelled or never got a runner, with the name of its workflow at the end.
# It goes through `gh run list`, which works with tokens that can't read
# `gh pr checks`. If none of them gets a run at all, it says "no CI run" and exits
# 1 after WAIT_LOOKS looks, rather than wait for ever. Run it from inside the repo, in the background.
#
#   watch-ci.sh <branch>...
set -euo pipefail

[[ $# -ge 1 ]] || { echo "usage: watch-ci.sh <branch>..." >&2; exit 2; }
repo=$(gh repo view --json nameWithOwner --jq .nameWithOwner)

# The latest run of each workflow and event, as may-merge.sh takes them: "running" while one of them
# is, else the conclusion, the id and, if it isn't good, the workflow. Nothing without a run.
# shellcheck disable=SC2016  # the $names are jq's
verdict='def good: .conclusion | IN("success", "skipped", "neutral");
  [group_by([.workflowName, .event])[] | max_by(.databaseId)]
  | if . == [] then empty
    elif any(.[]; .status != "completed") then "running"
    else ((map(select(good | not)) | sort_by(.conclusion != "failure", .conclusion == "cancelled")[0])
        // (map(select(.conclusion == "success")) | max_by(.databaseId))
        // max_by(.databaseId))
      | "\(.conclusion) \(.databaseId)\(if good then "" else " \(.workflowName)" end)" end'

sleep "${WAIT_FIRST:-30}"  # a push takes a moment to start its runs
misses=0
while :; do
  out="" any=false
  for b in "$@"; do
    sha=$(git ls-remote origin "refs/heads/$b" | cut -f1)
    [[ -z $sha ]] && continue
    found=$(gh run list -R "$repo" --branch "$b" --commit "$sha" --limit 100 \
      --json workflowName,event,status,conclusion,databaseId --jq "$verdict" 2>/dev/null || true)
    [[ -n $found ]] || continue
    any=true
    [[ $found == running ]] || out+="$b ${sha:0:7} $found"$'\n'
  done
  [[ -n $out ]] && { printf '%s' "$out"; exit 0; }
  if $any; then misses=0; else misses=$((misses + 1)); fi
  (( misses < ${WAIT_LOOKS:-5} )) || { echo "no CI run for $*"; exit 1; }
  sleep "${WAIT_EVERY:-90}"
done
