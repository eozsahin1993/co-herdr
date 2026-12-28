#!/usr/bin/env bash
# What the user said about a topic that decides whether it may be merged, kept with its branch in
# their own words. For coordinators and leads, from inside the repo.
#
#   topic.sh <branch>                     what is written down about it
#   topic.sh <branch> review '<words>'    the user wants to review it: the words they asked for that in
#   topic.sh <branch> merge '<words>'     they say it can be merged: the words they said it in. Ends their review
#   topic.sh <branch> unreview            it's marked for their review, but they never asked for that
#   topic.sh <branch> hold ['<why>']      they are talking with its lead, or it's to be kept: no merge, no cleanup
#   topic.sh <branch> release             that is over
#
# may-merge.sh, quiet.sh, the report and the cleanup read it. It's in git's config, as
# branch.<branch>.coordReview (you), coordReviewWords, coordMergeWords, coordHold (true) and
# coordHoldWhy, and goes when the branch is deleted.
set -euo pipefail

usage() { sed -n '5,10p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//' >&2; exit 2; }
die() { echo "topic.sh: $*" >&2; exit 1; }
[[ $# -ge 1 && $# -le 3 && -n $1 && $1 != -* ]] || usage
branch=$1 what=${2:-} words=$(printf '%s' "${3:-}" | tr '\r\n\t' '   ' | cut -c1-300)
settings_sh="$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)/../coh-settings/settings.sh"
git show-ref --verify --quiet "refs/heads/$branch" || die "there is no branch $branch here"

get() { git config --get "branch.$branch.$1" || true; }
put() { git config "branch.$branch.$1" "$2"; }
drop() { local key; for key in "$@"; do git config --unset-all "branch.$branch.$key" || [[ $? -eq 5 ]]; done; }  # 5: it wasn't set
# Not the example from a manual, such as '<their words>'.
has_words() { [[ $words == *[[:alnum:]]* && ! $words =~ ^\<.*\>$ ]]; }

case $what in
  "")
    [[ $# -eq 1 ]] || usage
    said=false
    if [[ $(get coordReview) == you ]]; then said=true; echo "the user reviews it: $(get coordReviewWords | grep . || echo "nobody wrote down where they asked for that")"; fi
    if [[ -n $(get coordMergeWords) ]]; then said=true; echo "the user says it can be merged: $(get coordMergeWords)"; fi
    if [[ $(get coordHold) == true ]]; then said=true; echo "on hold: $(get coordHoldWhy | grep . || echo "the user talks with its lead")"; fi
    $said || echo "nothing: the project's Merge setting decides" ;;
  review)
    merge=$("$settings_sh" get Merge) || die "can't read the project's settings, so nothing was written down"
    if ! has_words; then
      [[ $merge != me ]] || die "Merge is me in this project: the coordinator merges, and doesn't wait for the user. Only they can take a topic out of that. If they did, give the words they asked to review it in: topic.sh $branch review '<their words>'. A rule to show them something, or a text they may like to see, isn't that: show it, and go on"
      words=""
    fi
    drop coordMergeWords coordReviewWords
    [[ -z $words ]] || put coordReviewWords "$words"
    put coordReview you
    echo "$branch waits for the user's review${words:+: $words}" ;;
  merge)
    has_words || die "give the words the user said it can be merged in: topic.sh $branch merge '<their words>'"
    put coordMergeWords "$words"
    drop coordReview coordReviewWords
    echo "$branch can be merged, says the user: $words" ;;
  unreview)
    [[ $# -eq 2 ]] || usage
    [[ -z $(get coordReviewWords) ]] || die "the user asked for it: $(get coordReviewWords). Wait for their word, then: topic.sh $branch merge '<their words>'"
    drop coordReview
    echo "$branch isn't marked for the user's review" ;;
  hold)
    drop coordHoldWhy
    ! has_words || put coordHoldWhy "$words"
    put coordHold true
    echo "$branch is on hold" ;;
  release)
    [[ $# -eq 2 ]] || usage
    drop coordHold coordHoldWhy
    echo "$branch isn't on hold" ;;
  *) usage ;;
esac
