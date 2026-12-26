#!/usr/bin/env bash
# Whether a coordinator may merge a topic's pull request now. Run it from inside
# the repo right before every merge, with the commit you did the final check on.
#
#   may-merge.sh <branch> <checked commit>
#
# It prints one line per finding, and exits 1 if any of them is a "no":
#   no   why it may not be merged
#   if   something only you know: merge only if it's so
#   yes  the pull request, and the option that merges that commit and no later one
# It can't see whether the user wrote to the lead since its report: read that first.
set -euo pipefail

[[ $# -eq 2 ]] || { echo "usage: may-merge.sh <branch> <checked commit>" >&2; exit 2; }
branch=$1
die() { echo "no   $*"; exit 1; }
checked=$(git rev-parse --verify --quiet "$2^{commit}") || die "$2 is no commit here: fetch, and check the branch again"
settings_sh="$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)/../coord-settings/settings.sh"

may=true
no() { echo "no   $*"; may=false; }

[[ $(git config --get "branch.$branch.coordReview") != you ]] || no "the user reviews it: wait for their word, then unset coordReview"
[[ $(git config --get "branch.$branch.coordHold") != true ]] || no "on hold: the user is talking with its lead"
merge=$("$settings_sh" get Merge) || die "can't read the project's settings"
[[ $merge == me ]] || echo "if   the user told you to merge this one: the project's Merge setting is you"

# A fork's branch can have the same name: that's not this topic's.
pull=$(gh pr list --state open --head "$branch" --json number,headRefOid,isDraft,isCrossRepository \
  --jq 'map(select(.isCrossRepository != true))[0] // empty | "\(.number) \(.headRefOid) \(.isDraft // false)"') || die "can't read the pull requests"
[[ -n $pull ]] || die "no open pull request from $branch"
read -r number head draft <<<"$pull"
[[ $draft != true ]] || no "pull request #$number is a draft"
[[ $head == "$checked" ]] || no "pull request #$number is at ${head:0:7}, not at ${checked:0:7}, which you checked: check what's new"

# The latest run of each workflow on that commit, as watch-ci.sh returns for the first.
runs=$(gh run list --commit "$head" --limit 100 --json workflowName,event,status,conclusion,databaseId \
  --jq 'group_by([.workflowName, .event])[] | max_by(.databaseId) | "\(if .status == "completed" then .conclusion else .status end) \(.workflowName)"') \
  || die "can't read the CI runs"
[[ -n $runs ]] || echo "if   the repo has no CI for this change: no run on ${head:0:7}"
while read -r result workflow; do
  case $result in ""|success|skipped|neutral) ;; *) no "CI isn't green: $workflow is $result" ;; esac
done <<<"$runs"

$may || exit 1
echo "yes  pull request #$number, with --match-head-commit $head"
