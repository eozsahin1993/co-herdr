# shellcheck shell=bash disable=SC2154,SC2034  # some variables are bin/coordinator's
# Sourced by bin/coordinator for `coordinator resume`: brings coordinators and general
# sessions back after a restart of herdr's server.
#
#   coordinator resume                   every one open in herdr that needs it
#   coordinator resume <name> [--fresh]  one, or both of a project
#   ... --workspace <id>                 only in that herdr workspace: for /coord, as repos can share a name
#
# herdr brings the workspaces back, and Claude with a plain `claude --resume <id>`, or
# not at all. So a complete session is one whose Claude runs with Remote Control and a
# role among its arguments: that one is left alone. Any other is ended, only while it's
# idle, and its conversation continued with the options of a new start. The
# conversation is the one Claude or herdr says the pane has, or else the latest one of
# that name in that folder. --fresh starts a new one where there is none.
# The file names and the few records read under ~/.claude/projects and
# ~/.claude/sessions are Claude Code's own and may change: then nothing is found, and
# it says so.

# In the functions below, for the session at hand: $who is its name in herdr, $ws its workspace.
say() { echo "$who: $*"; }

transcript() { find "$HOME/.claude/projects" -mindepth 2 -maxdepth 2 -name "$1.jsonl" 2>/dev/null | head -1; }
# titles <transcript>: the names the conversation was given, oldest first.
titles() { grep '^{"type":"custom-title"' "$1" | jq -r '.customTitle // empty' 2>/dev/null; }
# folder_of <transcript>: where the conversation was started. Claude resumes it only there.
folder_of() { jq -rn 'first(inputs | .cwd // empty)' "$1" 2>/dev/null; }
# is_ours <transcript>: whether the conversation ever had this session's name. On the
# phone, web-coord is web, or web-coord if it was started by that name.
is_ours() { titles "$1" | grep -Fx -e "$who" -e "${who%-coord}" >/dev/null; }

# latest <folder>: the id of the latest conversation of ours there.
latest() {
  local key file
  key=${1//[^A-Za-z0-9]/-}
  # shellcheck disable=SC2012  # by time, and Claude Code picks these names
  while IFS= read -r file; do
    if [[ $(folder_of "$file") == "$1" ]] && is_ours "$file"; then basename "$file" .jsonl; return; fi
  done < <(ls -t "$HOME/.claude/projects/${key:0:200}"*/*.jsonl 2>/dev/null)
}

info() { herdr pane process-info --pane "$1" 2>/dev/null | jq -ce '.result.process_info | objects'; }
# claude_in <info>: the Claude process in front there, as {pid, argv, cwd}, or nothing.
claude_in() {
  jq -c '.foreground_process_group_id as $group
    | [.foreground_processes[]? | {pid, cwd, argv: (.argv // ((.cmdline // "") | split(" ")))}
       | select(any(.argv[:2][]; split("/")[-1] == "claude"))]
    | (map(select(.pid == $group)) + .)[0] // empty' <<<"$1"
}
is_complete() { jq -e '.argv | index("--remote-control") and (index("--append-system-prompt-file") or index("--append-system-prompt"))' <<<"$1" >/dev/null; }
# at_prompt <info>: whether a shell, and nothing else, is in front.
at_prompt() {
  jq -e '.shell_pid as $shell | .foreground_process_group_id == $shell and (.foreground_processes | length == 1)
    and .foreground_processes[0].pid == $shell
    and (.foreground_processes[0].name | IN("sh", "bash", "zsh", "fish", "dash", "ksh", "tcsh", "csh", "nu", "elvish", "xonsh"))' <<<"$1" >/dev/null
}
status_of() { herdr pane list | jq -r --arg pane "$1" '.result.panes[] | select(.pane_id == $pane) | .agent_status // "unknown"'; }

# open_elsewhere <id> <pane> <pid, or nothing>: whether another live Claude has that conversation.
open_elsewhere() {
  local file pid
  herdr pane list | jq -e --arg id "$1" --arg pane "$2" \
    'any(.result.panes[]; .pane_id != $pane and .agent == "claude" and .agent_session.value == $id)' >/dev/null && return
  for file in "$HOME"/.claude/sessions/*.json; do
    pid=$(jq -r --arg id "$1" 'select(.sessionId == $id) | .pid' "$file" 2>/dev/null) || continue
    [[ -n $pid && $pid != "$3" ]] || continue
    # A file can outlive its process, and another program then gets the number.
    if [[ $(ps -p "$pid" -o args= 2>/dev/null) == *claude* ]]; then return 0; fi
  done
  return 1
}

# end_claude <pane> <pid>: asks it to end, as closing the terminal does, and waits for the shell.
end_claude() {
  local now
  kill -TERM "$2" 2>/dev/null || return 1
  for _ in 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20; do
    if ! kill -0 "$2" 2>/dev/null && now=$(info "$1") && at_prompt "$now"; then return 0; fi
    sleep 0.5
  done
  return 1
}

# start_claude <pane>: starts it there with $claude_args. herdr can take a moment to
# see that the one before is gone, and until then the name or the pane is taken.
start_claude() {
  local reply
  for _ in 1 2 3 4 5 6 7 8 9 10; do
    if reply=$(herdr agent start "$who" --kind claude --pane "$1" --timeout 60000 -- "${claude_args[@]}" 2>&1); then return 0; fi
    [[ $reply == *agent_name_taken* || $reply == *agent_pane_busy* ]] || break
    sleep 1
  done
  return 1
}

# name_its_tab <pane>
name_its_tab() { if [[ $who == *-general ]]; then name_tab "$1" general; else name_tab "$1" coordinator; fi; }

# bring_back <checkout path of its worktree, or nothing>: 1 if it still needs something.
bring_back() {
  local place=$1 panes pane="" id="" now claude="" pid="" file="" name status dir other options=() base=""
  panes=$(herdr pane list --workspace "$ws" | jq -c .result.panes)

  # Complete already?
  while IFS= read -r other; do
    now=$(info "$other") || continue
    claude=$(claude_in "$now")
    if [[ -n $claude ]] && is_complete "$claude"; then name_its_tab "$other"; say "already complete, left alone"; return 0; fi
  done < <(jq -r '.[] | select(.agent == "claude") | .pane_id' <<<"$panes")

  # Its pane: the one with its name, or with a conversation of ours.
  pane=$(herdr agent list | jq -r --arg who "$who" --arg ws "$ws" '[.result.agents[] | select(.name == $who)][0] // empty | if .workspace_id == $ws then .pane_id else "elsewhere" end')
  if [[ $pane == elsewhere ]]; then say "another workspace has an agent of that name: left alone"; return 1; fi
  if [[ -z $pane ]]; then
    while read -r other id; do
      file=$(transcript "$id")
      if [[ -n $file ]] && is_ours "$file"; then pane=$other; break; fi
    done < <(jq -r '.[] | select(.agent_session.agent == "claude") | "\(.pane_id) \(.agent_session.value)"' <<<"$panes")
  fi
  # Or, with Claude gone, the only shell that isn't one of the dashboard's.
  if [[ -z $pane ]]; then
    for other in $(jq -r --arg ours "$beside_it" '.[] | select((.label // "") | IN($ours | splits(" ")) | not) | .pane_id' <<<"$panes"); do
      if ! now=$(info "$other") || ! at_prompt "$now"; then continue; fi
      if [[ -n $pane ]]; then say "more than one shell could be its pane: close the others in its workspace, or name them, and run coordinator resume again in a terminal"; return 1; fi
      pane=$other
    done
  fi
  if [[ -z $pane ]]; then say "its workspace has no pane for it: open one there, and run coordinator resume in a terminal in another"; return 1; fi

  # What runs there. A shell may be about to start the Claude that herdr types in, so look twice.
  for other in first second; do
    if ! now=$(info "$pane"); then say "herdr hasn't started its pane yet: run coordinator resume again in a terminal in a moment"; return 1; fi
    claude=$(claude_in "$now")
    if [[ -n $claude ]] || ! at_prompt "$now"; then break; fi
    if [[ $other == first ]]; then sleep 2; fi
  done
  if [[ -n $claude ]]; then
    if is_complete "$claude"; then name_its_tab "$pane"; say "already complete, left alone"; return 0; fi
    pid=$(jq -r .pid <<<"$claude")
  fi
  # Run from inside that Claude, ending it would end this too.
  if [[ $pane == "${HERDR_PANE_ID:-}" ]]; then say "this is its own pane: run coordinator resume from another one, such as the terminal beside it"; return 1; fi
  if [[ -z $pid ]] && ! at_prompt "$now"; then say "something else runs in its pane: left alone"; return 1; fi

  # Its conversation.
  id=""
  if [[ -n $pid ]]; then id=$(jq -r '.sessionId // empty' "$HOME/.claude/sessions/$pid.json" 2>/dev/null || true); fi
  [[ -n $id ]] || id=$(jq -r --arg pane "$pane" '.[] | select(.pane_id == $pane) | .agent_session.value // empty' <<<"$panes")
  file=""
  if [[ -n $id ]]; then file=$(transcript "$id"); fi
  dir=${place:-$(jq -r --arg pane "$pane" '.[] | select(.pane_id == $pane) | .cwd // empty' <<<"$panes")}
  if [[ -n $file && -z $place ]]; then dir=$(folder_of "$file"); fi
  if ! dir=$(cd "${dir:-/nowhere}" 2>/dev/null && pwd -P); then say "can't tell which folder it works in: left alone"; return 1; fi
  if [[ -z $file ]]; then
    id=$(latest "$dir")
    if [[ -n $id ]]; then file=$(transcript "$id"); fi
  fi
  if [[ -z $file ]] && ! $fresh; then
    say "its conversation can't be found, so nothing was changed. To start a new one there, run in a terminal: coordinator resume $who --fresh"
    return 1
  fi

  # Nothing may go wrong between ending the plain one and starting the complete one.
  if [[ ! -r $prompt_file ]]; then say "missing $prompt_file: in a terminal, run herdr-coord's install.sh again"; return 1; fi
  if [[ -n $file ]] && open_elsewhere "$id" "$pane" "$pid"; then say "its conversation is open in another session too: close that one first"; return 1; fi
  # Claude continues a conversation only in its folder, and starts in that of the shell, where the one before started too.
  if [[ -n $file && $(folder_of "$file") != "$dir" ]]; then say "its conversation belongs to another folder than $dir: left alone"; return 1; fi
  if [[ $(cd "$(jq -r '.cwd // "/nowhere"' <<<"${claude:-$(jq -c '.foreground_processes[0]' <<<"$now")}")" 2>/dev/null && pwd -P) != "$dir" ]]; then
    say "the shell in its pane is in another folder: go to $dir there, and run coordinator resume again in a terminal"; return 1
  fi
  name=${who%-coord}
  if [[ -n $file ]] && is_ours "$file"; then name=$(titles "$file" | tail -1); fi
  local no_repo=true mode project
  if [[ -n $place ]]; then no_repo=false; base=$(base_of "$dir"); fi
  project=$(project_of "$dir") && mode=$(mode_of "$project") || return 1
  if [[ $who == *-general ]]; then general_options "$name" "${who%-general}" "$mode" "$base"
  else coordinator_options "$name" "$dir" "$mode" "$(compact_of "$project")"; fi
  if [[ -n $file ]]; then claude_args+=(--resume "$id"); fi

  if [[ -n $pid ]]; then
    status=$(status_of "$pane")
    case $status in
      idle | done) ;;
      *) say "it's $status, not idle, so it was left alone: run coordinator resume again in a terminal when it's idle"; return 1 ;;
    esac
    if ! end_claude "$pane" "$pid"; then say "its Claude didn't end, so no other one was started: look at pane $pane"; return 1; fi
  fi
  if ! start_claude "$pane"; then
    say "Claude didn't come up ready in pane $pane. If it asks something there, answer it; if there's only a shell, run coordinator resume again in a terminal"
    return 1
  fi
  name_its_tab "$pane"
  if [[ -n $file ]]; then say "back, with its conversation, as $name on the phone"
  else say "started with a new conversation, as $name on the phone"; fi

  [[ $who == *-coord ]] || return 0
  if [[ -x $dashboard/open.sh ]]; then
    HERDR_WORKSPACE_ID=$ws "$dashboard/open.sh" 2>&1 | sed "s/^/$who: /" || say "its dashboard didn't open completely"
  fi
  if [[ -n $file ]]; then
    send_prompt "$who" "You have just been restarted, with this conversation, and the user hasn't written since. Your background jobs and waits ended with the restart. Do now what your role says to do at each restart. Then wait for the user."
  else send_prompt "$who" "$first_prompt"; fi
}

resume() {
  local wanted="" only="" fresh=false ws label path who project left=0 seen=false rows=() row
  while [[ $# -gt 0 ]]; do
    case $1 in
      --fresh) fresh=true ;;
      --workspace) only=${2:-}; [[ -n $only ]] || usage; shift ;;
      -*) usage ;;
      *) [[ -z $wanted ]] || usage; wanted=$1 ;;
    esac
    shift
  done
  if $fresh && [[ -z $wanted ]]; then die "--fresh needs a name. In a terminal: coordinator resume <name> --fresh"; fi
  [[ ${HERDR_ENV:-} == 1 ]] || die "run this in a terminal inside herdr"
  row=$(herdr workspace list | jq -r '.result.workspaces[]
    | select((.label // "") | . == "coordinator" or . == "general" or endswith("-coord") or endswith("-general"))
    | "\(.workspace_id)|\(.label)|\(if .worktree.is_linked_worktree == true then .worktree.checkout_path else "" end)"') \
    || die "herdr didn't list its workspaces"
  while IFS= read -r label; do [[ -z $label ]] || rows+=("$label"); done <<<"$row"
  for row in ${rows[@]+"${rows[@]}"}; do
    IFS='|' read -r ws label path <<<"$row"
    [[ -z $only || $ws == "$only" ]] || continue
    # In a worktree the branch has the name, as the label can be plain "coordinator".
    who=$label
    if [[ -n $path ]]; then who=$(git -C "$path" branch --show-current 2>/dev/null || true); fi
    [[ $who =~ ^[a-z][a-z0-9_-]*-(coord|general)$ ]] || continue
    if [[ -n $wanted && $wanted != "$who" && $wanted != "${who%-coord}" && $wanted != "${who%-general}" ]]; then
      [[ -n $path ]] || continue
      project=$(no_repo=false; project_of "$path") || continue
      [[ $wanted == "$project" ]] || continue
    fi
    seen=true
    in_order "$ws"
    bring_back "$path" || left=1
  done
  $seen || die "no coordinator or general session${wanted:+ named $wanted} is open in herdr"
  return "$left"
}
