#!/usr/bin/env bash
# What the user said about a topic that decides whether it may be merged, kept with its branch in
# their own words. For coordinators and leads, from inside the repo.
#
#   topic.sh <branch>                     what is written down about it
#   topic.sh <branch> review '<words>'    the user wants to review it: the words they asked for that in
#   topic.sh <branch> merge '<words>'     they say it can be merged: the words they said it in. Ends their review
#   topic.sh <branch> unreview            it's marked for their review, but they never asked for that
#   topic.sh <branch> hold ['<why>']      they are talking with its lead, or it's to be kept: no merge, no cleanup. Keeps an earlier why
#   topic.sh <branch> release             that is over
#   topic.sh <branch> waits <other>       it's to go on only once that other branch is merged. The coordinator says so
#   topic.sh <branch> go                  it waits for no other any more. Its merge ends that by itself: see waiting.sh
#
# may-merge.sh, quiet.sh, the report and the cleanup read it. It's in git's config, as
# branch.<branch>.coordReview (you), coordReviewWords, coordMergeWords, coordMergeAt (the commit
# it was at then), coordMergeWhen (the time, in seconds since 1970), coordHold (true) and coordHoldWhy, and goes when the branch
# is deleted. What waits for what is there too: see waiting.sh. The branch
# can also be one that is only on GitHub, such as a colleague's: then it stays.
set -euo pipefail

usage() { sed -n '5,12p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//' >&2; exit 2; }
die() { echo "topic.sh: $*" >&2; exit 1; }
[[ $# -ge 1 && $# -le 3 && -n $1 && $1 != -* ]] || usage
branch=$1 what=${2:-} words=${3:-}
words=${words//[$'\r\n\t']/ }
# Cut in bytes, as awk and cut differ in what they count, but never within a character.
words=$(LC_ALL=C awk 'length($0) <= 600 { print; exit } { cut = 600; while (substr($0, cut + 1, 1) ~ /[\200-\277]/) cut--; print substr($0, 1, cut) "..." }' <<<"$words")
settings_sh="$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)/../heel-settings/settings.sh"
here=$(git rev-parse --verify --quiet "refs/heads/$branch" || true)
pushed=$(git rev-parse --verify --quiet "refs/remotes/origin/$branch" || true)
if [[ -z $here$pushed ]]; then pushed=$(git ls-remote origin "refs/heads/$branch" 2>/dev/null | cut -f1) || true; fi
[[ -n $here$pushed ]] || die "there is no branch $branch, here or on GitHub"

get() { git config --get "branch.$branch.$1" || true; }
put() { git config "branch.$branch.$1" "$2"; }
drop() { local key; for key in "$@"; do git config --unset-all "branch.$branch.$key" || [[ $? -eq 5 ]]; done; }  # 5: it wasn't set
# Anything but blanks and punctuation, in any alphabet, or a thumbs-up. Not the example from a manual, such as '<their words>'.
has_words() { [[ -n $(LC_ALL=C tr -d '[:space:][:punct:]' <<<"$words") && ! $words =~ ^\<.*\>$ ]]; }

# wait_for <other>: one step only: no chains, and so no two that wait for each other. Under a lock, as two of these at once
# would each find nothing.
wait_for() {
  local other
  other=$(git config --get "branch.$1.coordWaits" || true)
  [[ -z $other ]] || die "$1 itself waits for $other, and only one can wait for another: see to $branch once $1 goes on"
  # By the name it had when the other began to wait, too.
  other=$({ git config --get-regexp '^branch\..*\.coordwaits$' || true; } | awk -v name="$branch" -v old="$(get coordName)" \
    '$2 == name || (old != "" && $2 == old) { sub(/^branch\./, "", $1); sub(/\.coordwaits$/, "", $1); print $1; exit }')
  [[ -z $other ]] || die "$other waits for $branch, and only one can wait for another: see to $other once $branch goes on"
  drop coordWaitsDone
  put coordWaitsAt "$(date +%s)"
  put coordWaits "$1"
  git config "branch.$1.coordName" "$1"
}

case $what in
  "")
    [[ $# -eq 1 ]] || usage
    said=false
    if [[ $(get coordReview) == you ]]; then said=true; echo "the user reviews it: $(get coordReviewWords | grep . || echo "nobody wrote down where they asked for that")"; fi
    if [[ -n $(get coordMergeWords) ]]; then said=true; echo "the user says it can be merged: $(get coordMergeWords)"; fi
    if [[ $(get coordHold) == true ]]; then said=true; echo "on hold: $(get coordHoldWhy | grep . || echo "the user talks with its lead")"; fi
    if [[ -n $(get coordWaits) ]]; then said=true; echo "it waits until $(get coordWaits) is merged"; fi
    $said || echo "nothing: the project's Merge setting decides" ;;
  review)
    merge=$("$settings_sh" get Merge) || die "can't read the project's settings, so nothing was written down"
    if ! has_words; then
      [[ $merge != me ]] || die "Merge is me in this project: the coordinator merges, and doesn't wait for the user. Only they can take a topic out of that. If they did, give the words they asked to review it in: topic.sh $branch review '<their words>'. To show them a design or a text isn't that, unless they or a rule want to see it before it goes in: show it, and go on"
      words=""
    fi
    drop coordMergeWords coordMergeAt coordMergeWhen coordReviewWords
    [[ -z $words ]] || put coordReviewWords "$words"
    put coordReview you
    echo "$branch waits for the user's review${words:+: $words}" ;;
  merge)
    has_words || die "give the words the user said it can be merged in: topic.sh $branch merge '<their words>'"
    put coordMergeWords "$words"
    # As pushed: what its lead has only here, they can't have seen.
    put coordMergeAt "${pushed:-$here}"
    put coordMergeWhen "$(date +%s)"
    drop coordReview coordReviewWords
    echo "$branch can be merged, says the user: $words" ;;
  unreview)
    [[ $# -eq 2 ]] || usage
    [[ -z $(get coordReviewWords) ]] || die "the user asked for it: $(get coordReviewWords). Wait for their word, then: topic.sh $branch merge '<their words>'"
    drop coordReview
    echo "$branch isn't marked for the user's review" ;;
  hold)
    # One that is there for another reason isn't only about a talk: that stays.
    if has_words; then put coordHoldWhy "$words"; elif [[ $(get coordHold) != true ]]; then drop coordHoldWhy; fi
    put coordHold true
    why=$(get coordHoldWhy)
    echo "$branch is on hold${why:+: $why}" ;;
  release)
    [[ $# -eq 2 ]] || usage
    why=$(get coordHoldWhy)
    drop coordHold coordHoldWhy
    echo "$branch isn't on hold any more${why:+. It was: $why}" ;;
  waits)
    [[ $# -eq 3 && -n $words && $words != "$branch" ]] || usage
    [[ -n $here ]] || die "there is no branch $branch here, so nothing of it can wait"
    # Before the lock, as GitHub takes a moment.
    case $("$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)/waiting.sh" --of "$words") in
      default) die "$words is the default branch, which is never merged. Name the topic's branch that $branch is to wait for" ;;
      gone) die "there is no branch $words, here or on GitHub" ;;
      merged) die "$words is merged already, so there is nothing to wait for. If its lead goes on with more, wait for it once that is committed" ;;
      closed) die "the pull request of $words was closed without a merge, so $branch would wait for good: ask the user what to do with it. If $words goes on, wait for it once its pull request is open again, or more is committed" ;;
    esac
    # shellcheck source=bin/installed.sh
    source "$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)/../../bin/installed.sh"
    # shellcheck source=bin/lock.sh
    source "$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)/../../bin/lock.sh"
    locked "waits.$(repo_number)" wait_for "$words"
    echo "$branch waits until $words is merged" ;;
  go)
    [[ $# -eq 2 ]] || usage
    other=$(get coordWaits)
    drop coordWaits coordWaitsAt coordWaitsDone
    echo "$branch waits for no other branch${other:+ any more. It was: $other}" ;;
  *) usage ;;
esac
