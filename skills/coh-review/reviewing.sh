#!/usr/bin/env bash
# Have a topic's row in the report say "reviewing", from `start` to `end`, and then its review step
# as done:
#
#   reviewing.sh start|end [<lead>]
#
# A lead runs it for itself, around its reviewer, and a coordinator with the lead's name, around its
# final check. It's a label on the lead's pane, as herdr can't tell a review from other work. herdr
# drops it after half an hour, should `end` never come. For a longer review, `start` it again.
#
# `end` keeps the commit that was the branch's last one at `start`, or for a coordinator the last one
# that was pushed, in the setting branch.<branch>.coordReviewed of the repo. So it's no longer true
# once there's a new commit, and git drops it with the branch. Not with `Review: none`: then the
# review is the user's alone.
#
# A review never waits for this: without herdr it says so, and that's all.
set -euo pipefail
minutes=30

[[ $# -ge 1 && $# -le 2 && ( $1 == start || $1 == end ) ]] || { echo "usage: reviewing.sh start|end [<lead>]" >&2; exit 2; }
lead=${2:-}
settings_sh="$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)/../coh-settings/settings.sh"
skip() { echo "note: the report won't show this review, as $*. Go on without it."; exit 0; }

if [[ -n $lead ]]; then
  found=$(herdr agent get "$lead" 2>/dev/null | jq -c '.result.agent') || true
  [[ -n $found && $found != null ]] || skip "herdr has no agent named $lead"
else
  [[ -n ${HERDR_PANE_ID:-} ]] || skip "this isn't a herdr pane"
  found=$(herdr pane get "$HERDR_PANE_ID" 2>/dev/null | jq -c '.result.pane') || true
  [[ -n $found && $found != null ]] || skip "herdr doesn't know this pane"
fi
pane=$(jq -r .pane_id <<<"$found")
# The lead's worktree, wherever this shell is now.
path=$(jq -r '.cwd // empty' <<<"$found")
in_tree() { git -C "$path" "$@" 2>/dev/null; }
branch=""
[[ -z $path ]] || branch=$(in_tree branch --show-current) || true

if [[ -n $branch ]]; then
  if [[ $1 == start ]]; then
    # A coordinator looks at the pull request, which doesn't have what the lead didn't push.
    commit=""
    [[ -z $lead ]] || commit=$(in_tree rev-parse --verify --quiet "refs/remotes/origin/$branch") || true
    in_tree config "branch.$branch.coordReviewing" "${commit:-$(in_tree rev-parse HEAD)}" || true
  elif commit=$(in_tree config --get "branch.$branch.coordReviewing"); then
    in_tree config --unset "branch.$branch.coordReviewing" || true
    [[ $(cd "$path" && "$settings_sh" get Review 2>/dev/null) == none ]] || in_tree config "branch.$branch.coordReviewed" "$commit" || true
  fi
fi

# herdr keeps a pane's labels by name. The report's own there are need, first, working and role: see
# dashboard/src/sidebar.rs. This one is the review's alone, and the report only reads it.
label=(--clear-token stage)
[[ $1 == end ]] || label=(--token stage=reviewing --ttl-ms $((minutes * 60000)))
herdr pane report-metadata "$pane" --source co-herdr-review "${label[@]}" >/dev/null 2>&1 || skip "herdr didn't take the label"

if [[ $1 == end ]]; then echo "the report no longer says reviewing"
else echo "the report says reviewing, for $minutes minutes at most. As soon as you have the answer: $0 end${lead:+ $lead}"; fi
