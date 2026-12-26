#!/usr/bin/env bash
# Wait until the CI run of the head commit of any of the given branches has
# finished, and print "<branch> <sha> <conclusion> <run id>" for each that has.
# It goes through `gh run list`, which works with tokens that can't read
# `gh pr checks`. If none of them gets a run at all, it says "no CI run" and exits
# 1 after WAIT_LOOKS looks, rather than wait for ever. Run it from inside the repo, in the background.
#
#   watch-ci.sh <branch>...
set -euo pipefail

[[ $# -ge 1 ]] || { echo "usage: watch-ci.sh <branch>..." >&2; exit 2; }
repo=$(gh repo view --json nameWithOwner --jq .nameWithOwner)

sleep "${WAIT_FIRST:-30}"  # a push takes a moment to start its run
misses=0
while :; do
  out="" any=false
  for b in "$@"; do
    sha=$(git ls-remote origin "refs/heads/$b" | cut -f1)
    [[ -z $sha ]] && continue
    line=$(gh run list -R "$repo" --branch "$b" --commit "$sha" --limit 1 \
      --json status,conclusion,databaseId --jq '.[0] // empty | "\(.status) \(.conclusion) \(.databaseId)"' 2>/dev/null || true)
    [[ -n $line ]] && any=true
    if [[ $line == completed* ]]; then
      read -r _ conclusion id <<<"$line"
      out+="$b ${sha:0:7} $conclusion $id"$'\n'
    fi
  done
  [[ -n $out ]] && { printf '%s' "$out"; exit 0; }
  if $any; then misses=0; else misses=$((misses + 1)); fi
  (( misses < ${WAIT_LOOKS:-5} )) || { echo "no CI run for $*"; exit 1; }
  sleep "${WAIT_EVERY:-90}"
done
