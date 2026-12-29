#!/usr/bin/env bash
# The topics that wait for a place, as the project's limit on leads and workers at once (Busy at once) is reached:
# the whole brief of each and how to start it, in the order they came. start-lead.sh puts them here by itself, and
# takes one off once its lead has the brief. The report shows them as queued.
#
#   queue.sh                   each of them: whether it can start now, or what it waits for
#   queue.sh --next            only those that can start now
#   queue.sh brief <branch>    its brief
#   queue.sh first <branch>    it goes before the others: the user wants it first
#   queue.sh drop <branch>     the user doesn't want it any more
#
# They are in one file per project, on this computer alone: two that share their settings would start a topic twice.
# start-agent.sh sources this for its functions. They need $common, $repo, $data and $settings_sh.

# started <pid>: when that process started, as a pid alone is used again later. As in sweep-loop.sh.
started() {
  if [[ -r /proc/$1/stat ]]; then sed 's/.*) //' "/proc/$1/stat" 2>/dev/null | cut -d' ' -f20
  else TZ=UTC LC_ALL=C ps -o lstart= -p "$1" 2>/dev/null | sed 's/ *$//'; fi
}

# topics [<path>]: the herdr workspaces of this repo's topics, as a JSON list of
# ids, without the one at that path. Other coordinators and the general session
# aren't topics; their labels tell.
topics() {
  herdr workspace list | jq -c --arg common "$common" --arg but "${1:-}" '
    [.result.workspaces[] | select(.worktree.is_linked_worktree == true and .worktree.repo_key == $common
      and .worktree.checkout_path != $but and ((.label // "") | (endswith("-coord") or . == "coordinator" or . == "general") | not)) | .workspace_id]'
}

# busy_limit: how many leads and workers may be busy at once, or nothing without a limit.
busy_limit() {
  local max
  max=$("$settings_sh" --project "$repo" get Workers) || die "can't read Workers in the settings of $repo"
  [[ ! $max =~ ^[0-9]+$ || $max -eq 0 ]] || echo "$max"
}

# read_queue: a JSON list of {branch, at, brief, base, setup, model, effort, by}, the first one first. `by` is the
# process that starts it now, with when that began. One that is gone counts for nothing.
read_queue() {
  queue_file="$data/state/$repo.queue.json"
  if [[ ! -s $queue_file ]]; then echo '[]'; return; fi
  jq -ce 'arrays' "$queue_file" 2>/dev/null || die "can't read the queued topics in $queue_file"
}

# change_queue <options and filter of jq>: only under the lock, see locked. All at once, so that nobody reads half of it.
change_queue() {
  local old new temp
  old=$(read_queue) && new=$(jq -c "$@" <<<"$old") || return 1
  queue_file="$data/state/$repo.queue.json"
  if [[ $new == "$old" ]]; then return 0; fi
  if [[ $new == '[]' ]]; then rm -f "$queue_file"; return; fi
  temp=$(mktemp "$queue_file.XXXXXX") && printf '%s\n' "$new" >"$temp" && mv -f "$temp" "$queue_file"
}

# locked <command>...: runs it while no other process changes the queue. The lock names its process, so one left
# by a process that was killed doesn't count. That is this subshell: it goes on for a moment if only its script is killed.
locked() (
  lock="$data/state/$repo.queue.lock" tries=0
  mkdir -p "$data/state" || exit 1
  # shellcheck disable=SC2016  # the $PPID is sh's
  holder=$(exec sh -c 'echo "$PPID"') && holder="$holder $(started "$holder")"
  until ln -s "$holder" "$lock" 2>/dev/null; do
    owner=$(readlink "$lock" || true)
    # Several can see that the owner is gone. One of them alone removes the lock, and only if it's still that one's: by
    # now it can be a live one's.
    if [[ -n $owner && $(started "${owner%% *}") != "${owner#* }" ]] && ln -s "$holder" "$lock.${owner%% *}" 2>/dev/null; then
      [[ $(readlink "$lock" || true) != "$owner" ]] || rm -f "$lock"
      rm -f "$lock.${owner%% *}"
    fi
    (( ++tries < 100 )) || die "another process has been changing the queued topics for 10 seconds. If none is: rm $lock"
    sleep 0.1
  done
  trap 'rm -f "$lock"' EXIT
  "$@"
)

# starting: from a queue on stdin, the names of the leads that another process starts right now, as a JSON list.
starting() {
  local name by
  while IFS=$'\t' read -r name by; do
    [[ -z $by || ${by%% *} == "$$" || $(started "${by%% *}") != "${by#* }" ]] || echo "$name"
  done < <(jq -r '.[] | [(.branch | gsub("/"; "-")), .by // ""] | @tsv') | jq -Rnc '[inputs]'
}

# busy_now <topics>: how many leads and workers of those are busy. Working or blocked ones hold a task, and one that is
# being started is about to.
busy_now() {
  local starting
  starting=$(read_queue | starting) || return 1
  herdr agent list | jq --argjson ours "$1" --argjson starting "$starting" '
    [.result.agents[] | select((.workspace_id as $w | $ours | index($w)) and (.agent_status == "working" or .agent_status == "blocked"))
      | .name // .pane_id] + $starting | unique | length'
}

# our_agents: the agents in the worktrees of this repo's topics, as a JSON list. herdr's names count for all projects, and
# another one can have a topic of the same name.
our_agents() {
  local ours
  ours=$(topics) && herdr agent list | jq -c --argjson ours "$ours" '[.result.agents[] | select(.workspace_id as $w | $ours | index($w))]'
}

# tidy_queue: takes off those that run all the same, such as one started by hand, or whose start was killed after the
# brief: their lead works, or something is committed on their branch. A blocked one can be at a question at its start,
# without its brief. Under the lock.
tidy_queue() {
  local queue agents now branch gone='[]'
  queue=$(read_queue) && [[ $queue != '[]' ]] || return 0
  agents=$(our_agents) && now=$(starting <<<"$queue") || return 0
  while IFS= read -r branch; do
    if jq -e --arg name "${branch//\//-}" 'any(.[]; .name == $name and .agent_status == "working")' <<<"$agents" >/dev/null \
      || [[ $'\n'$(git reflog show --format=%gs "refs/heads/$branch" -- 2>/dev/null) == *$'\ncommit'* ]]; then
      gone=$(jq -c --arg branch "$branch" '. + [$branch]' <<<"$gone")
    fi
  done < <(jq -r --argjson now "$now" '.[].branch | select(gsub("/"; "-") as $name | $now | index($name) | not)' <<<"$queue")
  # shellcheck disable=SC2016  # the $names are jq's
  change_queue --argjson gone "$gone" 'map(select(.branch as $branch | $gone | index($branch) | not))'
}

# half_started <branch>: whether its start began, and was cut off: its worktree is there.
half_started() { [[ -e $HOME/.herdr/worktrees/$repo/${1//\//-} ]]; }

# list_queue [--next]: see above.
list_queue() {
  local queue now max="" busy=0 free=0 place=0 branch told todo why
  [[ -s $data/state/$repo.queue.json ]] || return 0
  locked tidy_queue || true
  queue=$(read_queue) && now=$(starting <<<"$queue") && max=$(busy_limit) || return 1
  if [[ -n $max ]]; then
    busy=$(topics) && busy=$(busy_now "$busy") || return 1
    free=$((max - busy))
  fi
  while IFS=$'\t' read -r branch told; do
    [[ -n $branch ]] || continue
    if jq -e --arg name "${branch//\//-}" 'index($name)' <<<"$now" >/dev/null; then todo="queue" why="it's being started now"
    elif [[ -n $max ]] && (( place >= free )); then
      todo="queue" why="limited by Busy at once ($max)"
      [[ $told == true ]] || why+=", and its brief isn't kept yet: start-lead.sh $branch --brief <file>"
    elif half_started "$branch"; then todo="start" why="its start was cut off: start-lead.sh $branch goes on with it"
    elif [[ $told == true ]]; then todo="start" why="there's a place for it now: start-lead.sh $branch, which has its brief"
    else todo="start" why="there's a place for it now, but its brief was never kept: write it, or ask the user again, then start-lead.sh $branch --brief <file>"; fi
    [[ $why == "it's being"* ]] || place=$((place + 1))
    [[ ${1:-} == --next && $todo != "start" ]] || printf '%-5s %-32s %s\n' "$todo" "$branch" "$why"
  done < <(jq -r '.[] | [.branch, (.brief // "") != ""] | @tsv' <<<"$queue")
}

[[ ${BASH_SOURCE[0]} == "$0" ]] || return 0
set -euo pipefail
usage() { sed -n '6,10p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//' >&2; exit 2; }
die() { echo "queue.sh: $*" >&2; exit 1; }
# shellcheck source=bin/installed.sh
source "$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)/../../bin/installed.sh"
common=$(git rev-parse --path-format=absolute --git-common-dir)
repo=$(basename "$(dirname "$common")")

case $#:${1:-} in
  0:) list_queue; exit ;;
  1:--next) list_queue --next; exit ;;
  2:brief|2:first|2:drop) ;;
  *) usage ;;
esac
found=$(read_queue | jq -c --arg branch "$2" '.[] | select(.branch == $branch)')
[[ -n $found ]] || die "$2 isn't queued"
# shellcheck disable=SC2016  # the $names are jq's
case $1 in
  brief) jq -er '.brief // "" | select(. != "")' <<<"$found" || die "$2 is queued without a brief" ;;
  first) locked change_queue --arg branch "$2" 'map(select(.branch == $branch)) + map(select(.branch != $branch))'; echo "$2 goes first" ;;
  drop) locked change_queue --arg branch "$2" 'map(select(.branch != $branch))'; echo "$2 isn't queued any more" ;;
esac
