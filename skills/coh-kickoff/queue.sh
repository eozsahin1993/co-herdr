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
# They are in one file per repository, on this computer alone: two that share their settings would start a topic twice.
# Which file it is, the repository says itself, as coord.queue in its git config: another one can be in a folder of the
# same name, and a folder can be renamed.
# start-agent.sh sources this for its functions. They need $common, $repo, $data and $settings_sh.
# shellcheck source=bin/lock.sh
source "$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)/../../bin/lock.sh"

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

# queue_id: what the repository calls its queue, or nothing.
queue_id() { git config --local --get coord.queue 2>/dev/null | grep -xE '[0-9a-z]+' || true; }
# find_queue [make]: this repository's file in $queue_file, or nothing if it never had one. With make it gets one, or it fails.
find_queue() {
  local id
  id=$(queue_id)
  if [[ -z $id && ${1:-} == make ]]; then
    locked "queue.$(repo_number)" name_queue || return 1
    id=$(queue_id)
    [[ -n $id ]] || return 1
  fi
  queue_file=${id:+"$data/state/queue.$id.json"}
}
# name_queue: under a lock, so that several at once don't each make one. git refuses while anyone else writes its config.
name_queue() {
  local tries=0
  while [[ -z $(queue_id) ]]; do
    if git config --local --replace-all coord.queue "$(date +%s)$$$RANDOM" 2>/dev/null; then return; fi
    (( ++tries < 50 )) || die "can't write to the repository's git config"
    sleep 0.1
  done
}

# read_queue: a JSON list of {branch, at, brief, base, setup, model, effort, by, sent}, the first one first. `by` is the
# process that starts it now, with when that began. One that is gone counts for nothing. `sent` is true once its lead was
# given the brief.
read_queue() {
  find_queue
  if [[ ! -s $queue_file ]]; then echo '[]'; return; fi
  jq -ce 'arrays' "$queue_file" 2>/dev/null || die "can't read the queued topics in $queue_file"
}

# on_queue <command>...: runs it while no other process changes the queue.
on_queue() { find_queue make && locked "$(basename "$queue_file" .json)" "$@"; }

# change_queue <options and filter of jq>: only with on_queue. All at once, so that nobody reads half of it.
change_queue() {
  local old new temp
  find_queue && old=$(read_queue) && new=$(jq -c "$@" <<<"$old") || return 1
  if [[ $new == "$old" ]]; then return 0; fi
  if [[ $new == '[]' ]]; then rm -f "$queue_file"; return; fi
  temp=$(mktemp "$queue_file.XXXXXX") && printf '%s\n' "$new" >"$temp" && mv -f "$temp" "$queue_file"
}

# starting: from a queue on stdin, the names of the leads that another process starts right now, as a JSON list.
starting() {
  local name by
  while IFS=$'\t' read -r name by; do
    [[ -z $by || ${by%% *} == "$$" || $(started "${by%% *}") != "${by#* }" ]] || echo "$name"
  done < <(jq -r '.[] | [(.branch | gsub("/"; "-")), .by // ""] | @tsv') | jq -Rnc '[inputs]'
}

# busy_names <topics>: the leads and workers of those that are busy, as a JSON list. Working or blocked ones hold a task,
# and one that is being started is about to.
busy_names() {
  local starting
  starting=$(read_queue | starting) || return 1
  herdr agent list | jq -c --argjson ours "$1" --argjson starting "$starting" '
    [.result.agents[] | select((.workspace_id as $w | $ours | index($w)) and (.agent_status == "working" or .agent_status == "blocked"))
      | .name // .pane_id] + $starting | unique'
}
busy_now() { local names; names=$(busy_names "$1") && jq length <<<"$names"; }

# our_agents: the agents in the worktrees of this repo's topics, as a JSON list. herdr's names count for all projects, and
# another one can have a topic of the same name.
our_agents() {
  local ours
  ours=$(topics) && herdr agent list | jq -c --argjson ours "$ours" '[.result.agents[] | select(.workspace_id as $w | $ours | index($w))]'
}

# worktree_of <branch>: where its worktree is, or will be.
worktree_of() { echo "$HOME/.herdr/worktrees/$repo/${1//\//-}"; }
# is_ours <path>: whether that is a worktree of this repository. One in a folder of the same name has its own in the same place.
is_ours() { [[ $(git -C "$1" rev-parse --path-format=absolute --git-common-dir 2>/dev/null) == "$common" ]]; }

# has_brief <branch> <queued at> <brief>: whether its lead was given that, by the agent's own record. For a start that was
# killed right after the sending, and for a lead that got it in another way.
has_brief() {
  local kind
  if [[ -z ${agent_kind:-} ]]; then
    # shellcheck source=agents/load.sh
    source "$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)/../../agents/load.sh"
    kind=$("$settings_sh" --project "$repo" get Agent 2>/dev/null) || true
    use_agent "${kind:-$default_agent}" 2>/dev/null || use_agent "$default_agent"
  fi
  [[ -n $3 && $(type -t agent_was_told) == function ]] && agent_was_told "$(worktree_of "$1")" "$2" "$3"
}

# tidy_queue: takes off those whose lead has the brief, though the start that sent it was killed. That a lead works, or
# has committed something, doesn't say so: the user can have typed something there. Only without a brief there is nothing
# to lose. With on_queue.
tidy_queue() {
  local queue agents now entry branch brief gone='[]'
  queue=$(read_queue) && [[ $queue != '[]' ]] || return 0
  agents=$(our_agents) && now=$(starting <<<"$queue") || return 0
  while IFS= read -r entry; do
    branch=$(jq -r .branch <<<"$entry") brief=$(jq -r '.brief // ""' <<<"$entry")
    if [[ $(jq -r .sent <<<"$entry") == true ]] || has_brief "$branch" "$(jq -r '.at // 0' <<<"$entry")" "$brief" || { [[ -z $brief ]] \
      && { jq -e --arg name "${branch//\//-}" 'any(.[]; .name == $name and .agent_status == "working")' <<<"$agents" >/dev/null \
        || [[ $'\n'$(git reflog show --format=%gs "refs/heads/$branch" -- 2>/dev/null) == *$'\ncommit'* ]]; }; }; then
      gone=$(jq -c --arg branch "$branch" '. + [$branch]' <<<"$gone")
    fi
  done < <(jq -c --argjson now "$now" '.[] | select(.branch | gsub("/"; "-") as $name | $now | index($name) | not)' <<<"$queue")
  # shellcheck disable=SC2016  # the $names are jq's
  change_queue --argjson gone "$gone" 'map(select(.branch as $branch | $gone | index($branch) | not))'
}

# list_queue [--next]: see above.
list_queue() {
  local queue now agents max="" busy free=0 place=0 branch told state todo why
  find_queue
  [[ -s $queue_file ]] || return 0
  on_queue tidy_queue || true
  queue=$(read_queue) && now=$(starting <<<"$queue") && agents=$(our_agents) && max=$(busy_limit) || return 1
  if [[ -n $max ]]; then
    busy=$(topics) && busy=$(busy_now "$busy") || return 1
    free=$((max - busy))
  fi
  while IFS=$'\t' read -r branch told state; do
    [[ -n $branch ]] || continue
    case $state in
      # These have a place already.
      starting) todo="queue" why="it's being started now" ;;
      blocked) todo="queue" why="its lead waits for an answer, and doesn't have its brief yet: once that is answered, start-lead.sh $branch sends it" ;;
      working) todo="queue" why="its lead works on something else, and doesn't have its brief yet: once that turn is over, start-lead.sh $branch sends it" ;;
      *)
        if [[ -n $max ]] && (( place >= free )); then
          todo="queue" why="limited by Busy at once ($max)"
          [[ $told == true ]] || why+=", and its brief isn't kept yet: start-lead.sh $branch --brief <file>"
        elif is_ours "$(worktree_of "$branch")"; then
          todo="start" why="its start was cut off before it had its brief: start-lead.sh $branch goes on with it. If its lead has all it needs by now: queue.sh drop $branch"
        elif [[ $told == true ]]; then todo="start" why="there's a place for it now: start-lead.sh $branch, which has its brief"
        else todo="start" why="there's a place for it now, but its brief was never kept: write it, or ask the user again, then start-lead.sh $branch --brief <file>"; fi
        place=$((place + 1)) ;;
    esac
    [[ ${1:-} == --next && $todo != "start" ]] || printf '%-5s %-32s %s\n' "$todo" "$branch" "$why"
  done < <(jq -r --argjson now "$now" --argjson agents "$agents" '.[] | (.branch | gsub("/"; "-")) as $name
    | [.branch, (.brief // "") != "", if $now | index($name) then "starting" else first($agents[] | select(.name == $name) | .agent_status) // "" end] | @tsv' <<<"$queue")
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
  # Another one can have the place now.
  first) on_queue change_queue --arg branch "$2" 'map(select(.branch == $branch)) + map(select(.branch != $branch))'; echo "$2 goes first"; list_queue --next ;;
  drop) on_queue change_queue --arg branch "$2" 'map(select(.branch != $branch))'; echo "$2 isn't queued any more"; list_queue --next ;;
esac
