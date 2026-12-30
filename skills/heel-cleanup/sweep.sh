#!/usr/bin/env bash
# List the worktrees of the topics of the repo you run it in, each marked:
#   done  nothing open: removable
#   read  all of its branch is merged, but its lead has commits in another one that isn't, was cut off or
#         waits for the coordinator, or the user wrote to it or a worker: only the coordinator can say
#         whether that is settled
#   keep  an open pull request, or one based on its branch, a working or blocked
#         agent or its background job, uncommitted files, a hold, a branch with
#         nothing committed yet, or a pull request of its lead's from another branch
#   ask   commits that are in no merged pull request and not in the default
#         branch: only the user can say they're abandoned
# and remove the ones you name, each only if it is still "done" or "read" then.
#
#   sweep.sh                          list
#   sweep.sh --remove <topic>...      remove: worktree, its agents, local and remote branch.
#                                     A topic is its workspace's id or label, or its branch
#   sweep.sh --check <topic>          its verdict, and if it isn't "done", what would be lost
#                                     without it, and the state that --drop takes. Fails then.
#                                     With --but <pane>, that agent doesn't count as working:
#                                     the lead that asks this about its own topic
#   sweep.sh --drop <topic> <state>   remove one that isn't "done", once the user has seen what
#                                     --check says and agreed. Never one that is still in use, or
#                                     has changed since: the state is then another
# With HEEL_LEAD_TURN="<pane> <completion_seq>", from cleanup.sh, it leaves a topic alone if herdr
# counts another turn of that agent by now.
#   sweep.sh --remove-done            remove every "done" one whose agents are
#                                     idle, done or gone; for sweep-loop.sh
#
# The main checkout, the worktree you run it from, any coordinator's (a
# workspace labelled coordinator or <name>-coord) and the general session's
# (labelled general) are never listed. Whether something still waits on the
# user (a design to look at, a talk with its lead) is for you to judge before
# naming a worktree to --remove. To keep one from --remove-done too, put a hold on
# its branch, as leads do: topic.sh <branch> hold
# After the list, and after --remove and --drop, it says what can go on or start now: see waiting.sh of heel-watch.
set -euo pipefail
# shellcheck source=skills/heel-watch/background-job.sh
source "$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)/../heel-watch/background-job.sh"
# shellcheck source=skills/heel-watch/turn.sh
source "$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)/../heel-watch/turn.sh"
waiting="$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)/../heel-watch/waiting.sh"

usage() { echo "usage: sweep.sh [--remove <topic>... | --remove-done | --check <topic> [--but <pane>] | --drop <topic> <state>]" >&2; exit 2; }
mode=list but="" agreed=""
case ${1:-} in
  "") ;;
  --remove) mode=remove; shift; [[ $# -ge 1 ]] || usage ;;
  --remove-done) mode=remove-done; [[ $# -eq 1 ]] || usage ;;
  --check)
    mode=check; [[ $# -eq 2 || ( $# -eq 4 && $3 == --but ) ]] || usage
    but=${4:-}; set -- "$2" ;;
  --drop) mode=drop; [[ $# -eq 3 && -n $3 ]] || usage; agreed=$3; set -- "$2" ;;
  *) usage ;;
esac

common=$(git rev-parse --path-format=absolute --git-common-dir)
here=$(git rev-parse --show-toplevel)
repo=$(gh repo view --json nameWithOwner --jq .nameWithOwner)
default=$(git symbolic-ref --quiet --short refs/remotes/origin/HEAD 2>/dev/null || true)
default=${default#origin/}
default=${default:-$(gh repo view --json defaultBranchRef --jq .defaultBranchRef.name)}
git fetch --quiet --prune origin

# One line per linked worktree of this repo: workspace id, agent status, path, label.
worktrees() {
  herdr workspace list | jq -r --arg common "$common" --arg here "$here" '
    .result.workspaces[]
    | select(.worktree.is_linked_worktree == true and .worktree.repo_key == $common and .worktree.checkout_path != $here and ((.label // "") | (endswith("-coord") or . == "coordinator" or . == "general") | not))
    | [.workspace_id, (.agent_status // "none"), .worktree.checkout_path, .label] | @tsv'
}

# Whether a pane of workspace $1 shows an agent with a background job, or can't be read.
background() {
  local panes pane kind shown
  panes=$(herdr pane list --workspace "$1" | jq -r '.result.panes[] | "\(.pane_id) \(.agent // "-")"') || return 0
  while IFS=' ' read -r pane kind; do  # its caller has set IFS to a tab
    [[ -n $pane ]] || continue
    shown=$(herdr pane read "$pane" --source visible 2>/dev/null </dev/null) || return 0
    shows_background_job "$kind" <<<"$shown" && return 0
  done <<<"$panes"
  return 1
}

# in_use <workspace> <agent status> <branch, or nothing>: prints why nobody may remove it now, not even
# the user who drops its work, or nothing. Fails if GitHub can't say.
in_use() {
  local who="its lead or a worker" based
  [[ -z $but ]] || who="another agent in it"
  if [[ $2 == working ]]; then echo "$who is working"; return; fi
  if [[ $2 == blocked ]]; then echo "$who is blocked: it waits on an answer"; return; fi
  if [[ -n $but && $2 == unknown ]]; then echo "herdr can't tell what another agent in it is doing"; return; fi
  if background "$1"; then echo "its lead or a worker has a background job running"; return; fi
  [[ -n $3 ]] || return 0
  # GitHub closes a pull request whose base branch is deleted.
  based=$(gh pr list -R "$repo" --state open --base "$3" --json number --jq '.[0].number // empty') || return 1
  [[ -z $based ]] || echo "pull request #$based is based on it"
}

# merged_with <branch> <commit>: whether one of its merged pull requests had that commit, or more, such as from GitHub's "Update
# branch". Fails with 2 if GitHub can't say.
merged_with() {
  local heads head
  heads=$(gh pr list -R "$repo" --state merged --head "$1" --json headRefOid --jq '.[].headRefOid') || return 2
  while IFS= read -r head; do
    [[ -n $head ]] || continue
    if [[ $head == "$2" ]]; then return; fi
    git cat-file -e "$head^{commit}" 2>/dev/null || git fetch --quiet --no-write-fetch-head origin "$head" 2>/dev/null </dev/null || continue
    if git merge-base --is-ancestor "$2" "$head" 2>/dev/null; then return; fi
  done <<<"$heads"
  return 1
}
# isnt_there <argument of gh>...: whether GitHub says that there is no such thing, and didn't just fail.
isnt_there() { [[ $(gh "$@" 2>&1 </dev/null || true) == *"Could not resolve to a "* ]]; }
# pulls_of <path>: the branches of the open pull requests that the sessions of the lead and the workers there have worked with.
# Fails if GitHub can't say.
pulls_of() {
  local git file id of number is
  git=$(git -C "$1" rev-parse --absolute-git-dir) || return 1
  for file in "$git"/turns/*.json; do
    [[ -e $file && $file != *.settings.json ]] || continue
    id=$(turn_session "$file")
    [[ -n $id ]] || continue
    while IFS=' ' read -r of number; do  # its caller has set IFS to a tab
      [[ -n $number ]] || continue
      if [[ $of != "$repo" ]]; then  # or this one, by the name that it had then
        if ! is=$(gh repo view "$of" --json nameWithOwner --jq .nameWithOwner 2>/dev/null); then
          if isnt_there repo view "$of" --json name; then continue; fi
          return 1
        fi
        [[ $is == "$repo" ]] || continue
      fi
      if ! gh pr view "$number" -R "$repo" --json state,headRefName --jq 'select(.state == "OPEN") | .headRefName' 2>/dev/null; then
        isnt_there pr view "$number" -R "$repo" --json state || return 1
      fi
    done <<<"$(use_agent "$default_agent" && agent_pulls "$id")"
  done
}
# unread_of <path>: what to do about the file of a worker there that is empty or broken, or nothing. Nobody knows then which session it was,
# nor what the user wrote to it, and once the file is gone nothing asks for that any more. If the lead's own is, turn_talks or
# turn_left_open says so.
unread_of() {
  local git file
  git=$(git -C "$1" rev-parse --absolute-git-dir) || return 1
  for file in "$git"/turns/*.json; do
    [[ -e $file && $file != *.settings.json && $file != */"$(basename "$1").json" ]] || continue
    [[ $(turn_still "$file" true) == true ]] || {
      echo "nobody knows whether the user wrote to a worker, nor which pull requests it has open, as its file can't be read. Once both are settled, delete that: $file"; return
    }
  done
}
# more_of <path> <branch>: what else its lead has open, or nothing: "keep" and a pull request from another branch or that a worker's
# file can't be read, or "read" and one with commits that are in none that was merged, with a tab between. Its branches are those that were checked out in its worktree, those
# that it had reviewed elsewhere, as review.sh notes, and those of the open pull requests that its session or a worker's has worked with. One that another topic has checked out in its workspace is that one's.
# A branch that has nothing in common with the default one, as for screenshots, is never merged. Fails if git, herdr or GitHub can't say.
more_of() {
  local lead name names noted tip tips open other others="" unmerged="" known unread
  lead=$(basename "$1")
  other=$(worktrees | cut -f3) || return 1
  while IFS= read -r name; do
    [[ $name == "$1" || ! -d $name ]] || others+="$(git -C "$name" branch --show-current)"$'\n' || return 1
  done <<<"$other"
  names=$(turn_branches "$1" "$lead") || return 1
  noted=$(git config --get-regexp '^branch\..*\.coordlead$') || [[ $? == 1 ]] || return 1  # 1: there is none
  names=$({ tr ' ' '\n' <<<"$names"; awk -v lead="$lead" '$2 == lead { sub(/^branch\./, "", $1); sub(/\.coordlead$/, "", $1); print $1 }' <<<"$noted"; } | sort -u)
  unread=$(unread_of "$1") || return 1
  if [[ -n $unread ]]; then printf 'keep\t%s\n' "$unread"; return; fi
  names+=$'\n'$(pulls_of "$1") || return 1
  while IFS= read -r name; do
    if [[ -z $name || $name == "$2" || $name == "$default" ]] || grep -qxF -- "$name" <<<"$others"; then continue; fi
    tips=$(git for-each-ref --format='%(objectname)' "refs/heads/$name" "refs/remotes/origin/$name") || return 1
    [[ -n $tips ]] || continue
    open=$(gh pr list -R "$repo" --state open --head "$name" --json number --jq '.[0].number // empty') || return 1
    if [[ -n $open ]]; then printf 'keep\tits lead has pull request #%s open too, from %s\n' "$open" "$name"; return; fi
    while IFS= read -r tip; do
      if git merge-base --is-ancestor "$tip" "origin/$default"; then continue; fi
      git merge-base "$tip" "origin/$default" >/dev/null || { [[ $? == 1 ]] || return 1; continue; }
      known=0; merged_with "$name" "$tip" || known=$?
      (( known != 2 )) || return 1
      (( known == 0 )) || unmerged=${unmerged:-$name}
    done <<<"$tips"
  done <<<"$names"
  [[ -z $unmerged ]] || printf 'read\tits lead has %s too, with commits in no merged pull request\n' "$unmerged"
}
# finished <path> <branch> <why>: the verdict on one whose branch is all merged, as its lead can have more to do.
finished() {
  local more lead since talks
  more=$(more_of "$1" "$2") || return 1
  if [[ $more == keep* ]]; then printf 'keep\t%s\t%s\n' "$2" "${more#*$'\t'}"; return; fi
  more=${more#*$'\t'}
  if [[ -z $but && -z $more ]]; then  # with --but, that lead asks this itself, as the user has just told it to
    lead=$(basename "$1")
    # What the user wrote before they said that it can be merged is settled: see may-merge.sh.
    since=$(git config --get "branch.$2.coordMergeWhen" || true); [[ $since =~ ^[0-9]+$ ]] || since=0
    talks=$(turn_talks) || return 1
    more=$(awk -F'\t' -v lead="$lead" -v since="$since" '$2 == lead && $3 > since + 0 { print $4; exit }' <<<"$talks")
    more=${more:-$(turn_left_open "$(turn_file "$lead" "$1")")}
  fi
  if [[ -n $more ]]; then printf 'read\t%s\t%s, but %s\n' "$2" "$3" "$more"; else printf 'done\t%s\t%s\n' "$2" "$3"; fi
}

# Prints "<verdict>\t<branch>\t<reason>" for workspace $1, whose agent status is $2, at $3.
# Prints nothing if git or GitHub can't say: no answer must never read as "done".
classify() {
  local ws=$1 status=$2 path=$3 branch shown head changes open merged_head used ahead
  branch=$(git -C "$path" branch --show-current) || return 1
  shown=${branch:-(detached)}  # never empty: an empty field is lost when the line is read back
  head=$(git -C "$path" rev-parse HEAD) || return 1
  used=$(in_use "$ws" "$status" "$branch") || return 1
  if [[ -n $used ]]; then printf 'keep\t%s\t%s\n' "$shown" "$used"; return; fi
  changes=$(git -C "$path" status --porcelain) || return 1
  if [[ -n $changes ]]; then printf 'keep\t%s\tuncommitted files\n' "$shown"; return; fi
  if [[ -n $branch ]]; then
    if [[ $(git config --get "branch.$branch.coordHold") == true ]]; then printf 'keep\t%s\ton hold\n' "$shown"; return; fi
    open=$(gh pr list -R "$repo" --state open --head "$branch" --json number --jq '.[0].number // empty') || return 1
    if [[ -n $open ]]; then printf 'keep\t%s\tpull request #%s is open\n' "$shown" "$open"; return; fi
  fi
  if [[ -z $branch ]]; then printf 'keep\t%s\tdetached HEAD: look at it yourself\n' "$shown"; return; fi
  # Pushed from elsewhere: they would go with the remote branch.
  if git rev-parse --quiet --verify "refs/remotes/origin/$branch" >/dev/null; then
    ahead=$(git rev-list --count "refs/remotes/origin/$branch" --not "$head" "origin/$default") || return 1
    if [[ $ahead != 0 ]]; then printf 'ask\t%s\tcommits on GitHub that are neither here nor in %s\n' "$shown" "$default"; return; fi
  fi
  if git -C "$path" merge-base --is-ancestor "$head" "origin/$default"; then
    # A branch whose only reflog entry is its creation has had no work yet:
    # a lead just started, or not briefed yet. Its HEAD is in the default
    # branch only because nothing was committed.
    if [[ $(git -C "$path" reflog show --format=%H "refs/heads/$branch" 2>/dev/null | wc -l) -le 1 ]]; then
      printf 'keep\t%s\tnothing committed yet\n' "$shown"; return
    fi
    finished "$path" "$branch" "all in $default"; return
  fi
  if [[ -n $branch ]]; then
    merged_head=$(gh pr list -R "$repo" --state merged --head "$branch" --json number,headRefOid \
      --jq "map(select(.headRefOid == \"$head\")) | .[0].number // empty") || return 1
    if [[ -n $merged_head ]]; then finished "$path" "$branch" "pull request #$merged_head is merged"; return; fi
  fi
  printf 'ask\t%s\tcommits in no merged pull request\n' "$shown"
}

# ignored <path>: what git ignores there, one per line: files, and folders that are ignored as a whole, with a /.
ignored() { git -C "$1" -c core.quotePath=false ls-files --others --ignored --exclude-standard --directory; }

# contents <path> <option of git ls-files>...: a sum of each file it lists there. Not of what is in an ignored folder.
contents() {
  local path=$1 file; shift
  git -C "$path" ls-files -z --others --exclude-standard "$@" | while IFS= read -r -d '' file; do
    [[ $* == *--ignored* && $file == */ ]] || printf './%s\0' "$file"
  done | (cd "$path" && xargs -0 sh -c '[ $# -eq 0 ] || find "$@" "(" -type f -exec git hash-object --no-filters {} + ")" -o "(" -type l -exec readlink {} + ")"' _)
}

# state_of <path> <branch>: a short sum of all that lost says, which changes with any commit, there or on
# GitHub, with what is in its files, with a hold, and with its pull request. Fails with a worker's file that can't be read: what the
# user wrote, to that or to the lead, may be lost then too, and nothing here says so.
state_of() {
  local open unread
  unread=$(unread_of "$1") && [[ -z $unread ]] || return 1
  open=$(gh pr list -R "$repo" --state open --head "$2" --json number --jq '.[0].number // empty') || return 1
  { git -C "$1" rev-parse HEAD && git -C "$1" status --porcelain -uall && git -C "$1" diff --no-ext-diff --no-textconv --binary HEAD \
    && contents "$1" && ignored "$1" && contents "$1" --ignored --directory \
    && { git rev-parse --quiet --verify "refs/remotes/origin/$2" || true; } \
    && echo "pull request ${open:-none}, hold $(git config --get "branch.$2.coordHold" || true)"; } | git hash-object --stdin | cut -c1-12
}

# own_ignored <path>: the ignored files that only this worktree has, as a few words, or nothing. Not folders, as
# those are builds and packages, nor a file that is the same in the main checkout, like a .env from the setup.
own_ignored() {
  local file main names="" count=0
  main=$(dirname "$common")
  while IFS= read -r file; do
    [[ -n $file && $file != */ && $file != *.DS_Store ]] || continue
    ! cmp -s "$1/$file" "$main/$file" || continue
    count=$((count + 1))
    (( count > 10 )) || names+="${names:+, }$file"
  done < <(ignored "$1")
  (( count <= 10 )) || names+=" and $((count - 10)) more"
  echo "$names"
}

# lost <path> <branch>: what goes with the topic if it's dropped.
lost() {
  local files commits open hidden remote=()
  files=$(git -C "$1" status --porcelain -uall) || return 1
  [[ -z $files ]] || printf 'uncommitted files, %s:\n%s\n' "$(wc -l <<<"$files" | tr -d ' ')" "$(head -n 20 <<<"$files" | sed 's/^/  /')"
  hidden=$(ignored "$1") || return 1
  # The files first: they matter more than a build folder.
  [[ -z $hidden ]] || printf 'files and folders that git ignores, %s:\n%s\n' "$(wc -l <<<"$hidden" | tr -d ' ')" \
    "$({ grep -v '/$' <<<"$hidden" || true; grep '/$' <<<"$hidden" || true; } | awk 'NR <= 40 { print "  " $0 }')"
  ! git rev-parse --quiet --verify "refs/remotes/origin/$2" >/dev/null || remote=("refs/remotes/origin/$2")
  commits=$(git -C "$1" log --oneline HEAD ${remote[@]+"${remote[@]}"} --not "origin/$default") || return 1
  [[ -z $commits ]] || printf 'commits that are not in %s, %s:\n%s\n' "$default" "$(wc -l <<<"$commits" | tr -d ' ')" "$(head -n 20 <<<"$commits" | sed 's/^/  /')"
  open=$(gh pr list -R "$repo" --state open --head "$2" --json number --jq '.[0].number // empty') || return 1
  [[ -z $open ]] || echo "pull request #$open: GitHub closes it, as its branch goes"
  [[ $(git config --get "branch.$2.coordHold") != true ]] || echo "it's on hold: the user is talking with its lead, or wants it kept"
}

# check_topic <workspace> <agent status> <path> <label>: see --check above.
check_topic() {
  local ws=$1 status=$2 path=$3 label=$4 verdict branch reason used gone state own unread
  if [[ -n $but ]]; then
    status=$(herdr agent list | jq -r --arg ws "$ws" --arg but "$but" '
      [.result.agents[] | select(.workspace_id == $ws and .pane_id != $but) | .agent_status]
      | if index("working") then "working" elif index("blocked") then "blocked"
        elif all(. == "idle" or . == "done") then "idle" else "unknown" end')
  fi
  IFS=$'\t' read -r verdict branch reason < <(classify "$ws" "$status" "$path") \
    || { echo "$label: can't tell what's open in it, so it stays"; return 1; }
  # A lead that asks for itself has nobody to read it: the user decides, as with one that isn't finished.
  if [[ $verdict == "done" || ( $verdict == "read" && -z $but ) ]]; then
    own=$(own_ignored "$path")
    echo "$label: done ($reason)${own:+, with ignored files that only it has: $own}"; return
  fi
  echo "$label: not finished ($reason)"
  used=$(in_use "$ws" "$status" "$branch") || return 1
  if [[ -n $used || $branch == "(detached)" ]]; then echo "it can't be dropped while that is so"; return 1; fi
  # The state first: what changes while the rest is listed then stops the drop.
  if ! state=$(state_of "$path" "$branch") || ! gone=$(lost "$path" "$branch"); then
    unread=$(unread_of "$path") || unread=""
    if [[ -z $unread ]]; then echo "can't tell all that would be lost, so it can't be dropped"
    elif [[ $unread == "$reason" ]]; then echo "it can't be dropped before that"
    else echo "it can't be dropped yet: $unread"; fi
    return 1
  fi
  printf 'dropping it would lose:\n%s\nstate: %s\n' "${gone:-nothing}" "$state"
  return 1
}

# turn_of <pane>: from herdr's list of agents on stdin, the number of the last turn that ended there.
turn_of() { jq -r --arg pane "$1" '[.result.agents[] | select(.pane_id == $pane) | .completion_seq // "none"][0] // "gone"'; }

# remove <workspace> <agent status> <path> <label>: removes it if it's "done", or with --drop if it's as
# the user saw it, and says what it did. With --remove-done, says nothing of one it leaves alone.
remove() {
  local ws=$1 status=$2 path=$3 label=$4 verdict branch reason active msg head used tip agents own state unread force=()
  head=$(git -C "$path" rev-parse HEAD) || { echo "$ws $label: can't read its commits, left alone"; return; }
  # Its commit on GitHub as it is judged here. Deleted is only that one.
  tip=$(git rev-parse --quiet --verify "refs/remotes/origin/$(git -C "$path" branch --show-current)" || true)
  IFS=$'\t' read -r verdict branch reason < <(classify "$ws" "$status" "$path") \
    || { echo "$ws $label: can't tell what's open in it, left alone"; return; }
  if [[ $mode == drop && $verdict != "done" ]]; then
    used=$(in_use "$ws" "$status" "$branch") || { echo "$ws $label: can't tell what's open in it, left alone"; return; }
    if [[ -z $used && $branch != "(detached)" ]]; then
      state=$(state_of "$path" "$branch") || {
        unread=$(unread_of "$path") || unread=""
        echo "$ws $label: it can't be dropped (${unread:-"can't tell all that would be lost"}), left alone"; return
      }
      [[ $state == "$agreed" ]] || { echo "$ws $label: it has changed since the user saw what would be lost, left alone"; return; }
      verdict="done" force=(--force)
    fi
  fi
  # Named, it goes: whoever does that has read what its lead waits for. The hourly round hasn't.
  if [[ $verdict == "read" && $mode != remove-done ]]; then verdict="done"; fi
  own=$(own_ignored "$path")
  # Asked again now, for each agent in it: the list above may be minutes old, and
  # gives one status for several tabs. No agent left is fine: it's gone.
  # --remove-done also leaves one alone whose state herdr can't tell.
  agents=$(herdr agent list)
  if [[ -n ${HEEL_LEAD_TURN:-} && $(turn_of "${HEEL_LEAD_TURN%% *}" <<<"$agents") != "${HEEL_LEAD_TURN#* }" ]]; then
    echo "$ws $label: its lead had another turn meanwhile, left alone"; return
  fi
  active=$(jq --arg ws "$ws" --arg mode "$mode" '
    [.result.agents[] | select(.workspace_id == $ws and (.agent_status | . == "working" or . == "blocked"
      or ($mode == "remove-done" and . != "idle" and . != "done")))] | length' <<<"$agents")
  if [[ $mode == remove-done ]]; then [[ $verdict == "done" && $active == 0 ]] || return 0; fi
  if [[ $verdict == "done" && $active != 0 ]]; then verdict=keep reason="an agent in it is working or blocked"; fi
  if [[ $verdict != "done" ]]; then echo "$ws $label: $verdict ($reason), left alone"; return; fi
  # Those that wait for it keep that it's merged: its branch, which tells that, goes now.
  "$waiting" >/dev/null 2>&1 </dev/null || true
  herdr worktree remove --workspace "$ws" ${force[@]+"${force[@]}"} >/dev/null
  msg="$ws $label: removed"
  # -D, as git doesn't know a squash merge. Only the commit that was looked at: a later one stays.
  if [[ $(git rev-parse --quiet --verify "refs/heads/$branch") == "$head" ]]; then
    git branch -D "$branch" >/dev/null 2>&1 && msg+=", local branch deleted"
  fi
  if git ls-remote --exit-code --heads origin "refs/heads/$branch" >/dev/null 2>&1; then
    # The lease: git deletes it only if its tip is still the commit that was judged.
    if [[ -n $tip ]] && git push --quiet --no-verify --force-with-lease="refs/heads/$branch:$tip" origin ":refs/heads/$branch" >/dev/null 2>&1; then
      msg+=", remote branch deleted"
    elif [[ $(git ls-remote --heads origin "refs/heads/$branch" 2>/dev/null | cut -f1) == "$tip" ]]; then
      msg+=", remote branch kept: it couldn't be deleted"
    else msg+=", remote branch kept: it got new commits meanwhile"; fi
  fi
  msg+=${own:+", ignored files that only it had: $own"}
  echo "$msg"
}

# find_topic <name>: its line of the listing, or of several with that name, none.
find_topic() {
  awk -F'\t' -v name="$1" '
    function plain(text) { gsub("/", "-", text); return text }
    $1 == name { exact = $0; exit }
    plain($4) == plain(name) || plain($5) == plain(name) { line = $0; found++ }
    END { if (exact != "") print exact; else if (found == 1) print line }' < <(
    while IFS=$'\t' read -r ws status path label; do
      [[ -z $ws ]] || printf '%s\t%s\t%s\t%s\t%s\n' "$ws" "$status" "$path" "$label" "$(git -C "$path" branch --show-current 2>/dev/null || true)"
    done <<<"$listing")
}

listing=$(worktrees)
case $mode in
  list)
    while IFS=$'\t' read -r ws status path label; do
      [[ -n $ws ]] || continue
      IFS=$'\t' read -r verdict branch reason < <(classify "$ws" "$status" "$path") \
        || { verdict=keep branch='?' reason="can't tell what's open in it"; }
      printf '%-5s %-6s %-36s %-40s %s\n' "$verdict" "$ws" "$label" "$branch" "$reason"
    done <<<"$listing"
    "$waiting" </dev/null || true ;;
  remove|drop|check)
    for name in "$@"; do
      line=$(find_topic "$name")
      if [[ -z $line ]]; then
        echo "$name: not a topic's worktree of this repo, left alone"
        [[ $mode != check ]] || exit 1
        continue
      fi
      IFS=$'\t' read -r ws status path label _ <<<"$line"
      if [[ $mode == check ]]; then check_topic "$ws" "$status" "$path" "$label"; exit; fi
      remove "$ws" "$status" "$path" "$label"
    done
    "$waiting" </dev/null || true ;;
  remove-done)
    failed=0
    while IFS=$'\t' read -r ws status path label <&3; do
      [[ -n $ws ]] || continue
      # One that fails must not keep the others from being cleaned up. Not
      # `|| failed=1`: that would switch off set -e inside.
      set +e
      (set -e; remove "$ws" "$status" "$path" "$label")
      code=$?
      set -e
      (( code == 0 )) || failed=1
    done 3<<<"$listing"
    exit "$failed" ;;
esac
