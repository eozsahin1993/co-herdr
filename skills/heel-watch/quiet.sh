#!/usr/bin/env bash
# List the leads of the repo you run it in, for when a wait on one may have
# been lost: at a start, a restart or a compaction. Each line: what to do, the
# lead, its herdr status, its open pull request, if any, and whether it's held or
# the user reviews it, in their words (topic.sh), or wrote to its lead since the coordinator did. Such a topic is listed
# even when its lead is gone.
# One that has handed over (handover.sh) says as what.
#   read  its turn is over, or it's blocked, or herdr can't tell: read it, with wait-agent.sh <lead> --now
#   wait  it's working, or a background job of its own is: wait for it again
# Below them, what waits for another topic or for a place, and what of that can go on: see waiting.sh.
# Coordinators and the general session are left out, and so are a lead's workers:
# they are its own to watch. Without a live lead, all in its worktree are listed.
#
#   quiet.sh
set -euo pipefail
# shellcheck source=skills/heel-watch/background-job.sh
source "$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)/background-job.sh"
# shellcheck source=skills/heel-watch/turn.sh
source "$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)/turn.sh"

[[ $# -eq 0 ]] || { echo "usage: quiet.sh" >&2; exit 2; }

common=$(git rev-parse --path-format=absolute --git-common-dir)
here=$(git rev-parse --show-toplevel)

workspaces=$(herdr workspace list | jq -r --arg common "$common" --arg here "$here" '
  .result.workspaces[]
  | select(.worktree.is_linked_worktree == true and .worktree.repo_key == $common and .worktree.checkout_path != $here and ((.label // "") | (endswith("-coord") or . == "coordinator" or . == "general") | not))
  | [.workspace_id, .worktree.checkout_path] | @tsv')
agents=$(herdr agent list | jq -r '.result.agents[] | [.workspace_id, .pane_id, (.name // "-"), .agent_status, (.agent // "-")] | @tsv')

talks=$(turn_talks)
# wrote_to <branch>: that the user wrote to a lead that has had it, and hasn't said since that it can be merged.
wrote_to() {
  local word had name when line
  word=$(git config --get "branch.$1.coordMergeWhen" || true); [[ $word =~ ^[0-9]+$ ]] || word=0
  while IFS=$'\t' read -r had name when line; do
    if [[ " $had " == *" $1 "* ]] && (( when > word )); then printf ' %s' "$line"; fi
  done <<<"$talks"
}
# marks <branch>: what keeps that branch from being merged.
marks() {
  local words
  wrote_to "$1"
  if [[ $(git config --get "branch.$1.coordHold") == true ]]; then
    words=$(git config --get "branch.$1.coordHoldWhy" || true)
    printf ' on hold: %s' "${words:-the user talks with its lead}"
  fi
  if [[ $(git config --get "branch.$1.coordReview") == you ]]; then
    words=$(git config --get "branch.$1.coordReviewWords" || true)
    if [[ -n $words ]]; then printf ' the user reviews it, as they said: "%s"' "$words"
    else printf ' the user reviews it, but nobody wrote down where they asked for that'; fi
  fi
  words=$(git config --get "branch.$1.coordMergeWords" || true)
  [[ -z $words ]] || printf ' the user says it can be merged: "%s"' "$words"
  words=$(git config --get "branch.$1.coordWaits" || true)
  [[ -z $words ]] || printf ' waits for %s: see below' "$words"
}
listed=$'\n' live=$'\n'

while IFS=$'\t' read -r ws path; do
  [[ -n $ws ]] || continue
  # A lead is named after its worktree's folder.
  lead=$(basename "$path")
  [[ -n $(awk -F'\t' -v ws="$ws" -v lead="$lead" '$1 == ws && $3 == lead' <<<"$agents") ]] || lead=""
  while IFS=$'\t' read -r aws pane name status kind; do
    [[ $aws == "$ws" && ( -z $lead || $name == "$lead" ) ]] || continue
    todo="read" file=$(turn_file "$name" "$path")
    gave=$(turn_now "$file" 'if given then .handover.state else empty end')
    case $status in
      working) todo="wait" ;;
      blocked) ;;
      *) if turn_hooks "$file"; then
          if [[ -z $gave && $(turn_read "$file" '.turn.how == "done" and holds') == true ]]; then todo="wait"; fi
        elif herdr pane read "$pane" --source visible 2>/dev/null | shows_background_job "$kind"; then todo="wait"; fi ;;
    esac
    branch=$(git -C "$path" branch --show-current 2>/dev/null || true)
    pr=""
    [[ -n $branch ]] && pr=$(gh pr list --state open --head "$branch" --json number --jq '.[0].number // empty' 2>/dev/null || true)
    printf '%-5s %-32s %-8s %s\n' "$todo" "$name" "$status" "${pr:+#$pr}${gave:+ handed over: $gave}$(marks "$branch")"
    listed+="$branch"$'\n' live+="$name"$'\n'
  done <<<"$agents"
done <<<"$workspaces"

# git gives the setting's name in lower case.
{ { git config --name-only --get-regexp '^branch\..*\.coord(hold|review)$' || true; } | sed -E 's/^branch\.//; s/\.coord(hold|review)$//' |
    while IFS= read -r branch; do if git show-ref --verify --quiet "refs/heads/$branch"; then echo "$branch"; fi; done
  while IFS=$'\t' read -r had name _; do if [[ -n $name && $live != *$'\n'"$name"$'\n'* ]]; then
    # The first of its branches that isn't cleared.
    for branch in $had; do if [[ -n $(wrote_to "$branch") ]]; then echo "$branch"; break; fi; done
  fi; done <<<"$talks"; } | sort -u | while IFS= read -r branch; do
  [[ $listed != *$'\n'"$branch"$'\n'* ]] || continue
  mark=$(marks "$branch")
  if [[ -n $mark ]]; then printf '%-5s %-32s %-8s%s\n' read "$branch" gone "$mark"; fi
done

"$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)/waiting.sh" --all
