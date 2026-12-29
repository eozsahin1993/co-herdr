# shellcheck shell=bash
# Sourced by skills/heel/start.sh, which /heel runs, and by bin/heel for `heel init`: brings the
# coordinator that a project has already back, however much of it is left:
#   - its workspace is open in herdr:       heel resume, which leaves a complete one alone
#   - its worktree is there, but not open:  opens it, then heel resume --fresh
# Those with a name of their own, and those started with --no-repo, count too. Needs die().
heel_command="$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)/heel"

# bring_back_one <name in herdr> <workspace> <label> [--fresh]
bring_back_one() {
  # From outside herdr too, as heel init has it running by now.
  HERDR_ENV=1 "$heel_command" resume "$1" --workspace "$2" ${4:+"$4"} || return 1
  echo "$1 runs in herdr workspace $3 ($2), and is ${1%-coord} on the phone"
}

# open_coordinators <folder> <git's common folder, or nothing outside a repo>: those of that project that are
# open in herdr: in a worktree of this repo, or in the folder itself. A line each: workspace|label|name in herdr.
open_coordinators() {
  local dir=$1 common=$2 open ws label path who
  open=$(herdr workspace list | jq -r --arg common "$common" '.result.workspaces[]
    | select((.label // "") | . == "coordinator" or endswith("-coord"))
    | if .worktree.is_linked_worktree == true then select(.worktree.repo_key == $common) else . end
    | "\(.workspace_id)|\(.label)|\(if .worktree.is_linked_worktree == true then .worktree.checkout_path else "" end)"') || return 1
  while IFS='|' read -r ws label path; do
    [[ -n $ws ]] || continue
    who=$label
    if [[ -n $path ]]; then who=$(git -C "$path" branch --show-current 2>/dev/null || true)
    else
      # The main checkout of a repo named like my-coord is no coordinator.
      [[ -z $common || $label != "$(basename "$dir")" ]] || continue
      herdr pane list --workspace "$ws" | jq -e --arg dir "$dir" 'any(.result.panes[]; .cwd == $dir)' >/dev/null || continue
    fi
    [[ ! $who =~ ^[a-z][a-z0-9_-]*-coord$ ]] || echo "$ws|$label|$who"
  done <<<"$open"
}

# bring_back_existing <folder> <git's common folder, or nothing outside a repo> [<name in herdr, or
# nothing for any> [--fresh]]. The folder is the main checkout's, without links in its path.
# Fails with 1 if there is one that still needs something, and says what. Fails with 2 if there is none.
bring_back_existing() {
  local dir=$1 common=$2 wanted=${3:-} fresh=${4:-} open ws label path who line opened pane found=false left=0 closed=()
  open=$(open_coordinators "$dir" "$common") || die "herdr didn't list its workspaces, so nothing was started."
  while IFS='|' read -r ws label who; do
    [[ -n $ws && ( -z $wanted || $who == "$wanted" ) ]] || continue
    found=true
    bring_back_one "$who" "$ws" "$label" "$fresh" </dev/null || left=1
  done <<<"$open"
  if $found; then return "$left"; fi
  [[ -n $common ]] || return 2

  # Its worktree, when only its workspace was closed.
  path=""
  while IFS= read -r line; do
    case $line in
      "worktree "*) path=${line#worktree } ;;
      "branch refs/heads/"*)
        who=${line#branch refs/heads/}
        if [[ $who =~ ^[a-z][a-z0-9_-]*-coord$ && -d $path && $path != "$dir" && ( -z $wanted || $who == "$wanted" ) ]]; then closed+=("$who"); fi ;;
    esac
  done < <(git -C "$dir" worktree list --porcelain)
  if [[ ${#closed[@]} -eq 0 ]]; then return 2; fi
  if [[ ${#closed[@]} -gt 1 ]]; then
    echo "Nothing was started: this project has more than one coordinator, and none is open in herdr. Open the one you want, in a terminal:" >&2
    for who in "${closed[@]}"; do
      echo "  herdr worktree open --cwd $(printf %q "$dir") --branch $who --label $who --no-focus && heel resume $who --fresh" >&2
    done
    return 1
  fi
  who=${closed[0]}
  opened=$(herdr worktree open --cwd "$dir" --branch "$who" --label coordinator --no-focus) \
    || die "herdr couldn't open the worktree of $who, so nothing was started."
  pane=$(jq -er '.result.root_pane.pane_id' <<<"$opened") || die "unexpected herdr reply: $opened"
  # Its shell needs a moment, and resume leaves a pane alone that isn't at its prompt.
  for _ in 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20; do
    if herdr pane process-info --pane "$pane" 2>/dev/null | jq -e '.result.process_info
      | .shell_pid == .foreground_process_group_id and (.foreground_processes | length == 1)' >/dev/null; then break; fi
    sleep 0.5
  done
  # Nothing runs there, so --fresh can only add: it still continues the conversation, if there is one.
  bring_back_one "$who" "$(jq -r '.result.workspace.workspace_id' <<<"$opened")" coordinator --fresh
}
