#!/usr/bin/env bash
# The topics that stand still on purpose, and what of them can go on now: those that wait until another topic is
# merged (topic.sh <branch> waits <other>), and those queued because of the limit Busy at once (the heel-kickoff
# skill's queue.sh). Each line: what to do, the topic, and why.
#   go     what it waited for is merged: have its lead go on
#   ask    what it waits for won't be merged any more, as it was closed or is gone: ask the user
#   start  a queued one that there's a place for: start its lead
#   still, queue   nothing to do yet. Only with --all
# It asks GitHub, git and herdr each time, so nobody has to remember that a wait is over.
#
#   waiting.sh              what can go on; nothing if nothing can
#   waiting.sh --all        the others too
#   waiting.sh --facts      for the report: a line for each that waits, "<branch> <other> <state>", with tabs. Changes nothing
#   waiting.sh --of <branch>   the state of one that a topic is to wait for
#
# The states: open, merged, closed (its pull request was, without a merge), gone (so is its branch), unknown (GitHub can't
# be read), and over: it's merged, and the one that waited has that commit. --of also knows default: that branch is never merged.
#
# What waits for what is in git's config, as branch.<branch>.coordWaits (the other's name), coordWaitsAt (since when) and,
# once that is known, coordWaitsDone (the commit that has the other's work). Only topic.sh and this write it. The other has
# its own name as branch.<other>.coordName: git takes that along when the branch is renamed. All goes with the branch.
set -euo pipefail

usage() { sed -n '11,15p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//' >&2; exit 2; }
mode=next one=""
case $#:${1:-} in
  0:) ;;
  1:--all) mode=all ;;
  1:--facts) mode=facts ;;
  2:--of) mode=of one=$2 ;;
  *) usage ;;
esac
skill=$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)

# git gives the setting's name in lower case.
marks=$(git config --get-regexp '^branch\..*\.coord(waits|name)$' || true)
of() { git config --get "branch.$1.$2" || true; }
here() { git show-ref --verify --quiet "refs/heads/$1"; }

# name_now <name>: what the branch is called now that had that name when something began to wait for it.
name_now() {
  local at name found=$1
  while read -r at name; do
    at=${at#branch.} at=${at%.coordname}
    [[ $name == "$1" ]] || continue
    if [[ $at == "$1" ]]; then echo "$1"; return; fi
    if here "$at"; then found=$at; fi
  done < <(grep '\.coordname ' <<<"$marks")
  echo "$found"
}

# off_github: whether gh fails as the repo isn't on GitHub, rather than out of reach.
off_github() {
  local urls
  urls=$(git config --get-regexp '^remote\..*\.url$' | cut -d' ' -f2- | grep -vE '^(/|\.|~|file:)' || true)
  [[ -z $urls ]] || [[ $(gh pr list --limit 1 2>&1 || true) == *"point to a known GitHub host"* ]]
}

# made_on <branch>: the commits that were made on it, by its reflog. A new branch is in the default one as well.
made_on() {
  git reflog show --format='%H %gs' "refs/heads/$1" -- 2>/dev/null \
    | awk '$2 ~ /^(commit|cherry-pick|revert|am)/ || (/\(finish\)/ && $NF != $1) { print $1 }' || true
}

# default_branch: as git has noted it down from the remote, or else as GitHub says. Without a remote, what the main checkout is
# on. Nothing if it can't be told: what is checked out there may be any topic.
default_branch() {
  local ref
  if ref=$(git symbolic-ref --quiet --short refs/remotes/origin/HEAD 2>/dev/null); then echo "${ref#origin/}"; return; fi
  if [[ -z $(git remote) ]]; then git worktree list --porcelain | sed -n '/^$/q; s/^branch refs\/heads\///p'; return; fi
  ref=$(gh repo view --json defaultBranchRef --jq '.defaultBranchRef.name // empty' 2>/dev/null) || ref=""
  if [[ -n $ref ]]; then echo "$ref"
  elif git show-ref --verify --quiet refs/remotes/origin/main; then echo main
  elif git show-ref --verify --quiet refs/remotes/origin/master; then echo master; fi
}

# in_default <branch>: whether the default branch, on the remote or here, has all of it, and there was something.
in_default() {
  local default into made head
  head=$(git rev-parse --verify --quiet "refs/heads/$1") || return 1
  default=$(default_branch)
  [[ -n $default && $default != "$1" ]] || return 1
  for into in "refs/remotes/origin/$default" "refs/heads/$default"; do
    git merge-base --is-ancestor "$head" "$into" 2>/dev/null || continue
    while read -r made; do
      # One that is no longer on it was thrown away.
      if [[ -n $made ]] && git merge-base --is-ancestor "$made" "$head" 2>/dev/null; then return 0; fi
    done < <(made_on "$1")
  done
  return 1
}

# has_all <commit> <its commit here> <when> <made>: whether a pull request that ended then, at that commit, was about the
# branch as it is here: it had all that is here, or more, such as from GitHub's "Update branch". <made> is when the branch
# was made here: one that ended earlier was about another branch of that name.
has_all() {
  [[ $1 != "$2" ]] || return 0
  [[ -n $2 && -n $4 ]] && (( $3 >= $4 )) || return 1
  if git cat-file -e "$1^{commit}" 2>/dev/null || git fetch --quiet --no-write-fetch-head origin "$1" 2>/dev/null; then
    git merge-base --is-ancestor "$2" "$1" 2>/dev/null
  # That one can't be had: then nothing newer may be here.
  else (( $(git log -1 --format=%ct "$2" --) <= $3 )); fi
}

# on_github <branch> <since> [<its commit here> <made>]: what its pull requests say: nothing, open, closed, or merged with
# the commit, when, and into which branch. A branch's name can be used again. So one that ended before <since> counts only if
# it was about the branch as it is here: then nothing more comes of that.
# shellcheck disable=SC2016  # the $names are jq's
on_github() {
  local pulls commit at same=""
  pulls=$(gh pr list --state all --head "$1" --limit 30 \
    --json number,headRefOid,isCrossRepository,mergedAt,closedAt,mergeCommit,baseRefName 2>/dev/null) || return 1
  while read -r commit at; do
    if [[ -n $commit ]] && has_all "$commit" "${3:-}" "$at" "${4:-}"; then same+=" $commit"; fi
  done < <(jq -r --argjson since "${2:-0}" '.[] | select(.isCrossRepository != true) | (.mergedAt // .closedAt // empty | fromdateiso8601) as $at
    | select($at < $since) | "\(.headRefOid) \($at)"' <<<"$pulls")
  jq -r --argjson since "${2:-0}" --arg same "$same" '
    def at: if . then fromdateiso8601 else 0 end;
    def counts($at): $at >= $since or (.headRefOid as $head | $same | split(" ") | index($head) != null);
    map(select(.isCrossRepository != true)) | [.[] | select(.mergedAt and counts(.mergedAt | at))] as $merged
    | if any(.[]; (.mergedAt or .closedAt) | not) and ($merged | length) == 0 then "open"
      elif ($merged | length) > 0 then $merged | max_by(.mergedAt) | "merged \(.mergeCommit.oid // .headRefOid) \(.mergedAt | at) \(.baseRefName // "")"
      elif any(.[]; (.mergedAt | not) and counts(.closedAt | at)) then "closed" else "" end' <<<"$pulls"
}

# landed <commit> <when> <into>: the state of one whose pull request was merged. In a stack that can be into another topic's
# branch: then it's merged only once that is, into the default one.
landed() {
  local commit=$1 at=$2 into=$3 default said tries=0
  default=$(default_branch)
  [[ -n $default ]] || { echo unknown; return; }
  while [[ -n $into && $into != "$default" ]] && (( ++tries < 20 )); do
    if git merge-base --is-ancestor "$commit" "refs/remotes/origin/$default" 2>/dev/null; then break; fi
    said=$(on_github "$into" "$at") || { echo unknown; return; }
    case $said in
      merged*) read -r _ commit at into <<<"$said" ;;
      *) echo "${said:-open}"; return ;;
    esac
  done
  echo "merged $commit"
}

# state_of <name at that time> <branch> <since>: its state, and for merged the commit that has its work.
state_of() {
  local name head made said found="" other=$2 commit at into
  head=$(git rev-parse --verify --quiet "refs/heads/$other" || true)
  made=$(git reflog show --date=unix --format=%gd "refs/heads/$other" -- 2>/dev/null | tail -n 1 | sed 's/.*{//; s/}.*//') || true
  while read -r name; do
    if ! said=$(on_github "$name" "$3" "${head:-$(git rev-parse --verify --quiet "refs/remotes/origin/$name" || true)}" "$made"); then
      off_github || { echo unknown; return; }
      break
    fi
    case $said in
      merged*) read -r _ commit at into <<<"$said"; landed "$commit" "$at" "$into"; return ;;
      "") ;;
      *) found=$said ;;
    esac
  done < <(printf '%s\n' "$other" "$1" | sort -u)
  if in_default "$other"; then echo "merged $head"
  elif [[ -n $found ]]; then echo "$found"
  elif [[ -n $head ]]; then echo open
  elif found=$(git ls-remote origin "refs/heads/$other" 2>/dev/null); then echo "${found:+open}" | grep . || echo gone
  # Without a remote there is nothing else to ask.
  elif [[ -z $(git remote) ]]; then echo gone
  else echo unknown; fi
}

if [[ $mode == of && -n $one && $one == "$(default_branch)" ]]; then echo default; exit; fi
if [[ $mode == of ]]; then state=$(state_of "$one" "$one" "$(date +%s)"); echo "${state%% *}"; exit; fi

# over <branch>: it waits no longer, and nothing is left of that.
over() {
  local key name
  name=$(of "$1" coordWaits)
  for key in coordWaits coordWaitsAt coordWaitsDone; do git config --unset-all "branch.$1.$key" 2>/dev/null || true; done
  [[ -n $(git config --get-regexp '^branch\..*\.coordwaits$' | awk -v name="$name" '$2 == name') ]] \
    || git config --unset-all "branch.$name.coordName" 2>/dev/null || true
}
line() { printf '%-5s %-32s %s\n' "$@"; }

while read -r branch name; do
  [[ $branch == *.coordwaits ]] || continue
  branch=${branch#branch.} branch=${branch%.coordwaits}
  here "$branch" || continue
  other=$(name_now "$name")
  # Kept as soon as it's known: the other branch goes soon after its merge, and without GitHub nothing else tells.
  commit=$(of "$branch" coordWaitsDone)
  if [[ -n $commit ]]; then state=merged
  else
    state=$(state_of "$name" "$other" "$(of "$branch" coordWaitsAt)")
    [[ $state != merged* ]] || commit=${state#merged }
    state=${state%% *}
    if [[ $mode != facts ]]; then
      if [[ -n $commit ]]; then git config "branch.$branch.coordWaitsDone" "$commit"; fi
      if [[ $other != "$name" ]]; then git config "branch.$branch.coordWaits" "$other"; git config "branch.$other.coordName" "$other"; fi
    fi
  fi
  if [[ $state == merged ]] && git merge-base --is-ancestor "$commit" "refs/heads/$branch" 2>/dev/null; then state=over; fi
  if [[ $mode == facts ]]; then printf '%s\t%s\t%s\n' "$branch" "$other" "$state"; continue; fi
  no_longer="if it needs to wait no longer: topic.sh $branch go"
  case $state in
    over) over "$branch" ;;
    merged) line go "$branch" "it waited for $other, which is merged now: have its lead take in the latest default branch and go on. Or $no_longer" ;;
    closed) line ask "$branch" "it waits for $other, whose pull request was closed without a merge: ask the user what to do with it. And $no_longer" ;;
    gone) line ask "$branch" "it waits for $other, whose branch is gone without a merge: ask the user what to do with it. And $no_longer" ;;
    *) [[ $mode != all ]] || line still "$branch" "it waits until $other is merged" ;;
  esac
done <<<"$marks"

[[ $mode != facts ]] || exit 0
queue="$skill/../heel-kickoff/queue.sh"
if [[ $mode == all ]]; then "$queue"; else "$queue" --next; fi
