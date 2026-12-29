# shellcheck shell=bash disable=SC2154,SC2034  # some variables are bin/heel's
# Sourced by bin/heel for `heel resume`: brings coordinators and general
# sessions back after a restart of herdr's server.
#
#   heel resume                  every one open in herdr that needs it
#   heel resume <name> [--fresh]  one, or both of a project
#   ... --workspace <id>         only in that herdr workspace: for /heel, as repos can share a name
#   ... --pane <id>              in that pane, once it's at its prompt: what this leaves behind when it's typed
#                                in the very pane that one belongs in
#   heel resume --after-restart  what herdr's plugin runs when herdr starts: see after_restart
#   heel resume <name> --back <conversation>  what herdr itself runs in the pane then: see back
#   heel resume <name> --settle <pid>        what the hook of that Claude runs once it's there: see settle_in
#
# herdr starts each session once after a restart, by the command that the session's own hook has told it (the heel-watch
# skill's hook.sh). Without one, as before a session's first turn has ended, that is a plain `claude --resume <id>`, and with
# resume_agents_on_restore off it starts nothing. So a complete session is one whose Claude runs with Remote Control and a
# role among its arguments: that one is left alone. Any other is ended, only while it's
# idle, and its conversation continued with the options of a new start. The
# conversation is the one Claude or herdr says the pane has, or else the latest one of
# that name in that folder. --fresh starts a new one where there is none.
# How to find a conversation and a running session is the agent's: agents/claude.sh.

# shellcheck source=bin/prompt.sh
source "$(dirname "$self")/prompt.sh"

# In the functions below, for the session at hand: $who is its name in herdr, $ws its workspace.
say() { echo "$who: $*"; }

# is_this <info>: whether what is in front there is this command itself, typed in that pane.
is_this() {
  local group
  if [[ -r $proc/$$/stat ]]; then group=$(sed 's/.*) //' "$proc/$$/stat" | cut -d' ' -f3); else group=$(ps -o pgid= -p $$ | tr -d ' '); fi
  [[ $(jq -r .foreground_process_group_id <<<"$1") == "$group" ]]
}
status_of() { herdr pane list | jq -r --arg pane "$1" '.result.panes[] | select(.pane_id == $pane) | .agent_status // "unknown"'; }

# end_agent <pane> <pid>: asks it to end, as closing the terminal does, and waits for the shell. It may have ended by itself
# meanwhile, as herdr's own claude --resume does a moment after it found no conversation.
end_agent() {
  local now
  kill -TERM "$2" 2>/dev/null || ! kill -0 "$2" 2>/dev/null || return 1
  for _ in {1..40}; do
    if ! kill -0 "$2" 2>/dev/null && now=$(info "$1") && at_prompt "$now"; then return 0; fi
    a_moment
  done
  return 1
}

# start_agent: starts it in $pane with $agent_args. herdr can take a moment to see that the one before is gone, and until then
# the name or the pane is taken, and the shell a moment to take a long line. What herdr last said is in $reply, or "typed" if
# the prompt may not be empty.
start_agent() {
  for _ in 1 2 3 4 5 6 7 8 9 10; do
    if [[ $pane == "$new" ]]; then is_free; else is_empty "$pane"; fi || { reply=typed; return 1; }
    if reply=$(herdr agent start "$who" --kind "$agent_kind" --pane "$pane" --timeout 60000 -- "${agent_args[@]}" 2>&1); then return 0; fi
    [[ $reply == *agent_name_taken* || $reply == *agent_pane_busy* || $reply == *agent_start_input_failed* ]] || break
    a_moment; a_moment; a_moment; a_moment
  done
  return 1
}
# start_beside: the same in a new pane next to $old, which stays open.
start_beside() {
  [[ -n $new ]] || new_pane || return 1
  pane=$new
  start_agent
}
# back_found_nothing <conversation>: what --back says then.
back_found_nothing() { echo "the conversation $1 isn't there any more. To start a new one, run in a terminal: heel resume $who --fresh"; }
# start_instead <conversation>: in a new pane, and $old closes, if there is only herdr's own in it. Where its claude --resume, or our --back,
# found no conversation, a pane keeps the name for as long as it's there.
start_instead() {
  local taken=$reply
  nothing_else() {
    local name
    if only_herdrs "$old" "$(agent_resume_command "$1")" "$(agent_found_nothing "$1")"; then return 0; fi
    # By the old name if herdr was told by a session from before the new one.
    for name in heel "${old_commands[0]}"; do
      if only_herdrs "$old" "$name resume $who --back $1" "heel: $(back_found_nothing "$1")"; then return 0; fi
    done
    return 1
  }
  nothing_else "$1" || return 1
  if [[ -z $new ]] && ! new_pane; then reply=$taken; return 1; fi
  # That took a moment. And it only closes if the new one can be used.
  is_free && nothing_else "$1" && herdr pane close "$old" >/dev/null 2>&1 || return 1
  pane=$new old_closed=true  # and the focus is in the new one, if the old one had it
  start_agent
}
new_pane() {
  new=$(herdr pane split "$old" --direction down --ratio 0.5 --cwd "$dir" --no-focus 2>/dev/null | jq -er .result.pane.pane_id) || { new="" reply="no room"; return 1; }
  # How it looks before anyone types there, or nothing if that can't be told.
  opened="" used=false first=unknown
  if settled "$new"; then
    note_children "$new"
    if is_untouched "$new" "$screen"; then opened=$screen; fi
  fi
}
# a_moment: a short wait, in which the focus of $new doesn't go unnoticed. Once the old one is closed it may have come from there,
# so it says nothing anymore.
a_moment() {
  if [[ -n $new ]] && ! $old_closed; then look_at "$new"; fi
  sleep 0.25
}
# is_free: whether a session can start in $new: with an empty prompt, or as it was when it had just opened. A prompt can also change
# by itself, as when the shell is through with a slow start. It has, if the focus never was there.
is_free() {
  local now
  if is_empty "$new"; then return 0; fi
  if [[ -n $opened ]] && at_prompt "$(info "$new")" && now=$(screen_of "$new") && [[ $now == "$opened" ]]; then return 0; fi
  ! $old_closed && ! $used && settled "$new" && ! $used || return 1
  opened=$screen
}
# put_away: closes $new again, if surely nothing is in it.
put_away() {
  look_at "$new"
  if is_untouched "$new" "$opened" && has_no_job "$new" && herdr pane close "$new" >/dev/null 2>&1; then new=""
  else say "pane $new, opened for it, stays open, as something may be in it"; fi
}
# in_use: whether the Claude in $pane works, asks something, or holds text that isn't sent. Says so.
in_use() {
  local status; status=$(status_of "$pane")
  case $status in
    idle | done) ;;
    *) say "it's $status, not idle, so it was left alone: run heel resume again in a terminal when it's idle"; return 0 ;;
  esac
  herdr pane read "$pane" --source visible --ansi 2>/dev/null | agent_has_typed || return 1
  say "you typed something there that isn't sent yet, so it was left alone: send it or delete it, then run heel resume again in a terminal"
}

# name_its_tab <pane>
name_its_tab() { if [[ $who == *-general ]]; then name_tab "$1" general; else name_tab "$1" coordinator; fi; }

# options: how a new start of it would be, in $agent_args, with its conversation if there is one, $id in $file. Needs $dir and
# $place, and fills in $name, $model and $effort. Fails if the settings can't be read, and says so.
options() {
  local mode color compact project told base=""
  name=${who%-coord}
  if [[ -n $file ]] && agent_is_ours "$file" "$who"; then name=$(agent_titles "$file" | tail -1); fi
  if [[ -n $place ]]; then no_repo=false; base=$(base_of "$dir"); fi
  project=$(project_of "$dir") || return 1
  if ! told=$(can_read "$project"); then say "$told, so it was left alone"; return 1; fi
  mode=$(mode_of "$project") || return 1
  # Only those that heel settings takes: with a wrong one Claude wouldn't start, and this one would be gone.
  case $mode in auto | manual | acceptEdits) ;; *) say "Permissions is wrong in its settings: $mode. So it was left alone"; return 1 ;; esac
  color=$(color_of "$project") || return 1
  if [[ $who == *-general ]]; then agent_general_args "$name" "${who%-general}" "$mode" "$base" "$color"
  else
    coordinator_model "$project" || return 1
    compact=$(compact_of "$project") || return 1
    agent_coordinator_args "$name" "$dir" "$mode" "$compact" "$color" "$model" "$effort" "$who"
  fi
  if [[ -n $file ]]; then agent_args+=("${agent_resume_args[@]}" "$id"); fi
}
# settle <pane>: what belongs around it: the name of its tab, and a coordinator's dashboard.
settle() {
  name_its_tab "$1"
  if [[ $who == *-coord && -x $dashboard/open.sh ]]; then
    HERDR_WORKSPACE_ID=$ws HEEL_EMPTY_PROMPT=$empty "$dashboard/open.sh" 2>&1 | sed "s/^/$who: /" || say "its dashboard didn't open completely"
  fi
}
restarted_prompt="You have just been restarted, with this conversation, and the user hasn't written since. Your background jobs and waits ended with the restart. Do now what your role says to do at each restart. Then wait for the user."

# bring_back <checkout path of its worktree, or nothing>. Fails with 1 if it still needs something of the user's, with 3
# if herdr hasn't started its pane yet, and with 4 if it or its pane is in use right now.
bring_back() {
  local place=$1 panes pane=$into model="" effort="" id="" now running="" pid="" file="" name dir other typed_there=false
  local no_repo=true new="" opened="" screen="" first=unknown used=false reply="" old_closed=false learned=0 said had
  panes=$(herdr pane list --workspace "$ws" | jq -c .result.panes)

  # Complete already?
  while IFS= read -r other; do
    now=$(info "$other") || continue
    running=$(agent_process "$now")
    if [[ -n $running ]] && agent_is_complete "$running"; then name_its_tab "$other"; say "already complete, left alone"; return 0; fi
  done < <(jq -r --arg kind "$agent_kind" '.[] | select(.agent == $kind) | .pane_id' <<<"$panes")

  # Its pane: the one with its name, or with a conversation of ours.
  [[ -n $pane ]] || pane=$(herdr agent list | jq -r --arg who "$who" --arg ws "$ws" '[.result.agents[] | select(.name == $who)][0] // empty | if .workspace_id == $ws then .pane_id else "elsewhere" end')
  if [[ $pane == elsewhere ]]; then say "another workspace has an agent of that name: left alone"; return 1; fi
  if [[ -z $pane ]]; then
    while read -r other id; do
      file=$(agent_transcript "$id")
      if [[ -n $file ]] && agent_is_ours "$file" "$who"; then pane=$other; break; fi
    done < <(jq -r --arg kind "$agent_kind" '.[] | select(.agent_session.agent == $kind) | "\(.pane_id) \(.agent_session.value)"' <<<"$panes")
  fi
  # Or, with Claude gone, the one that this is typed in, or else the only shell. Never one of the dashboard's.
  if [[ -z $pane && -n ${HERDR_PANE_ID:-} ]] && now=$(info "$HERDR_PANE_ID") && is_this "$now" && [[ -z $(agent_process "$now") ]]; then
    pane=$(jq -r --arg ours "$beside_it" --arg here "$HERDR_PANE_ID" '.[] | select(.pane_id == $here and ((.label // "") | IN($ours | splits(" ")) | not)) | .pane_id' <<<"$panes")
  fi
  if [[ -z $pane ]]; then
    for other in $(jq -r --arg ours "$beside_it" '.[] | select((.label // "") | IN($ours | splits(" ")) | not) | .pane_id' <<<"$panes"); do
      if ! now=$(info "$other") || ! at_prompt "$now"; then continue; fi
      if [[ -n $pane ]]; then say "more than one shell in its workspace could be its pane: type heel resume in the one you want it in"; return 1; fi
      pane=$other
    done
  fi
  if [[ -z $pane ]]; then say "nothing in its workspace is free for it: open a new pane there, and type heel resume in that one"; return 4; fi

  # What runs there. A shell may be about to start the Claude that herdr types in, so look twice.
  for other in first second; do
    if ! now=$(info "$pane"); then say "herdr hasn't started its pane yet: run heel resume again in a terminal in a moment"; return 3; fi
    running=$(agent_process "$now")
    if [[ -n $running ]] || ! at_prompt "$now"; then break; fi
    if [[ $other == first ]]; then sleep 2; fi
  done
  if [[ -n $running ]]; then
    if agent_is_complete "$running"; then name_its_tab "$pane"; say "already complete, left alone"; return 0; fi
    pid=$(jq -r .pid <<<"$running")
  fi

  # Its conversation.
  had=$(jq -r --arg pane "$pane" '.[] | select(.pane_id == $pane) | .agent_session.value // empty' <<<"$panes")
  id=""
  if [[ -n $pid ]]; then id=$(agent_session_of "$pid"); fi
  [[ -n $id ]] || id=$had
  file=""
  if [[ -n $id ]]; then file=$(agent_transcript "$id"); fi
  dir=${place:-$(jq -r --arg pane "$pane" '.[] | select(.pane_id == $pane) | .cwd // empty' <<<"$panes")}
  if [[ -n $file && -z $place ]]; then dir=$(agent_folder_of "$file"); fi
  # Without a repo, it only shows here whose settings count.
  if $restarted && [[ -z $place && -n $dir ]] && stays_away "$dir"; then return 0; fi

  # Run from inside that Claude, ending it would end this too.
  if [[ -n $pid && $pane == "${HERDR_PANE_ID:-}" ]]; then say "this runs inside its $agent_name, which has to end first: type /exit there, then heel resume in the same pane"; return 1; fi
  if [[ $pane == "${HERDR_PANE_ID:-}" ]] && is_this "$now"; then typed_there=true
  elif [[ -z $pid ]] && ! at_prompt "$now"; then say "something else runs in its pane: left alone"; return 4; fi

  if ! dir=$(cd "${dir:-/nowhere}" 2>/dev/null && pwd -P); then say "can't tell which folder it works in: left alone"; return 1; fi
  if [[ -z $file ]]; then
    id=$(agent_latest "$dir" "$who")
    if [[ -n $id ]]; then file=$(agent_transcript "$id"); fi
  fi
  if [[ -z $file ]] && ! $fresh; then
    say "its conversation can't be found, so nothing was changed. To start a new one there, run in a terminal: heel resume $who --fresh"
    return 1
  fi

  # Nothing may go wrong between ending the plain one and starting the complete one.
  if [[ ! -r $prompt_file ]]; then say "missing $prompt_file: in a terminal, run Heel's install.sh again"; return 1; fi
  if [[ -n $file ]] && agent_open_elsewhere "$id" "$pane" "$pid"; then say "its conversation is open in another session too: close that one first"; return 1; fi
  # Claude continues a conversation only in its folder, and starts in that of the shell, where the one before started too.
  if [[ -n $file && $(agent_folder_of "$file") != "$dir" ]]; then say "its conversation belongs to another folder than $dir: left alone"; return 1; fi
  other=$PWD
  $typed_there || other=$(jq -r '.cwd // "/nowhere"' <<<"${running:-$(jq -c '.foreground_processes[0]' <<<"$now")}")
  if [[ $(cd "$other" 2>/dev/null && pwd -P) != "$dir" ]]; then
    say "the shell in its pane is in another folder: go to $dir there, and run heel resume again in a terminal"; return 1
  fi
  options || return 1

  # Its pane is only free once this has ended, so another one goes on then.
  if $typed_there; then
    say "comes back in this pane in a moment${file:+, with its conversation}"
    later=("$who" --workspace "$ws" --pane "$pane"); if [[ -z $file ]]; then later+=(--fresh); fi
    return 0
  fi

  if [[ -n $pid ]] && in_use; then return 4; fi
  learn_prompt "$pane" "$dir" || learned=$?
  if [[ $learned == 1 ]]; then say "herdr opened no new pane beside its own, so nothing was changed: is there room for one?"; return 1; fi
  [[ -z $probe ]] || say "pane $probe, opened to see how an empty prompt looks here, stays open, as something may be in it"
  # Nothing ends before another one surely has a place. It has, if a new pane has just shown a prompt that we know, and is gone
  # again: then in the pane it had, or in one like that. If not, that one is opened first.
  local old=$pane
  if [[ -n $pid && ( -z $empty || -n $probe ) ]]; then
    if [[ $learned == 2 ]] || ! new_pane || ! is_free; then
      [[ -z $new ]] || put_away
      say "no new pane beside its own is surely free for another $agent_name, so this one was left as it is: run heel resume again in a terminal"
      return 1
    fi
  fi
  if [[ -n $pid ]]; then
    if said=$(in_use); then  # that took a moment
      [[ -z $new ]] || put_away
      echo "$said"; return 4
    fi
    if ! end_agent "$pane" "$pid"; then
      [[ -z $new ]] || put_away
      say "its $agent_name didn't end, so no other one was started: look at pane $pane"; return 1
    fi
    for _ in 1 2 3 4 5 6 7 8; do if is_empty "$pane"; then break; fi; a_moment; done  # until the prompt is drawn
  fi
  # In the pane it had, if its prompt is surely empty, and else beside it.
  local started=false beside=""
  if start_agent; then
    started=true
    [[ -z $new ]] || put_away
  elif [[ $reply == typed ]] && start_beside; then
    started=true beside=". The pane it had is still open beside it, as something may be typed there"
  elif [[ $reply == *agent_name_taken* ]] && start_instead "$had"; then started=true; fi
  if ! $started; then
    local ended="" again=" again in a terminal"
    if [[ -n $file ]]; then again="run heel resume $who$again"; else again="run heel resume $who --fresh$again"; fi
    [[ -z $pid ]] || ended="its $agent_name has ended, and "
    # Not if the old one is gone: there would be none left.
    if [[ -n $new && ( $pane != "$new" || $reply == *agent_name_taken* ) ]] && ! $old_closed; then put_away; fi
    if $old_closed && [[ $reply == *agent_name_taken* ]]; then reply="name lost"; fi
    case $reply in
      "name lost") say "${ended}herdr still has its name, although the pane with it is closed, so it couldn't be started. Pane $new is open for it: $again" ;;
      *agent_name_taken*) say "${ended}herdr still has its name on pane $old, so it couldn't be started. There may be something of yours in that pane, so it's still open: close it, then $again" ;;
      typed) say "${ended}something may be typed in pane $pane too, so it wasn't started there: send it or delete it, then $again" ;;
      "no room") say "${ended}something may be typed in pane $old, and there was no room for another one: make some, then $again" ;;
      *) say "$agent_name didn't come up ready in pane $pane. If it asks something there, answer it; if there's only a shell, run heel resume again in a terminal" ;;
    esac
    return 1
  fi
  local on="${model:+, model $model}${effort:+, effort $effort}$beside"
  if [[ -n $file ]]; then say "back, with its conversation, as $name on the phone$on"
  else say "started with a new conversation, as $name on the phone$on"; fi

  settle "$pane"
  [[ $who == *-coord ]] || return 0
  if [[ -n $file ]]; then send_prompt "$who" "$restarted_prompt"
  else send_prompt "$who" "$first_prompt"; fi
}

# back <conversation>: becomes the complete Claude of $who, in this very process, with the options of now. So herdr starts it
# once, and nothing has to be ended. Without Resume, or if something is missing, it becomes the plain one that herdr starts by itself.
back() {
  local id=$1 place="" dir file name model="" effort="" no_repo=true mark
  file=$(agent_transcript "$id") || true  # as when there is no folder with any
  [[ -n $file ]] || die "$(back_found_nothing "$id")"
  dir=$(agent_folder_of "$file")
  cd "$dir" || die "the folder of its conversation can't be opened: $dir"
  if [[ $(git rev-parse --path-format=absolute --git-dir 2>/dev/null) != "$(git rev-parse --path-format=absolute --git-common-dir 2>/dev/null)" ]]; then place=$dir no_repo=false; fi
  # The user is told of a Resume that can't be read by after_restart.
  if (isnt_back() { :; }; stays_away "$dir") || [[ ! -r $prompt_file ]] || ! options; then agent_become "${agent_resume_args[@]}" "$id"; fi
  mkdir -p "$data/state/back"
  for mark in "$data"/state/back/*; do kill -0 "${mark##*/}" 2>/dev/null || rm -f "$mark"; done
  : >"$data/state/back/$$"
  agent_become "${agent_args[@]}"
}
# settle_in <pid>: for a Claude that came back like that, once: what belongs around it. It says then what the coordinator is to do
# next, on stderr, and ends with 2, as a hook does that wakes it.
settle_in() {
  local empty="" probe="" pane=${HERDR_PANE_ID:-} ws=${HERDR_WORKSPACE_ID:-}
  [[ $1 =~ ^[0-9]+$ ]] && rm "$data/state/back/$1" 2>/dev/null || return 0
  if [[ -n $pane && -n $ws ]]; then
    in_order "$ws"
    learn_prompt "$pane" "$PWD" || true
    settle "$pane"
  fi >/dev/null 2>&1
  [[ $who == *-coord ]] || return 0
  echo "$restarted_prompt" >&2
  return 2
}

# bring_back_alone <the same>: not while another heel resume is at it: herdr's plugin and the user may both run it.
bring_back_alone() {
  local lock="$data/state/resume-$ws.lock" status=0
  mkdir -p "$data/state"
  if ! mkdir "$lock" 2>/dev/null; then
    if [[ -z $(find "$lock" -maxdepth 0 -mmin +3 2>/dev/null) ]]; then say "is being brought back already. If that was cut off, run this again in three minutes"; return 4; fi
    touch "$lock"  # left behind by one that was killed
  fi
  bring_back "$1" || status=$?
  rmdir "$lock" 2>/dev/null || true
  return "$status"
}

# sessions_open: every coordinator and general session that is open in herdr. A line each:
# workspace|name in herdr|checkout path of its worktree, or nothing
sessions_open() {
  local rows ws label path who
  rows=$(herdr workspace list 2>/dev/null | jq -r '.result.workspaces[]
    | select((.label // "") | . == "coordinator" or . == "general" or endswith("-coord") or endswith("-general"))
    | "\(.workspace_id)|\(.label)|\(if .worktree.is_linked_worktree == true then .worktree.checkout_path else "" end)"') || return 1
  while IFS='|' read -r ws label path; do
    # In a worktree the branch has the name, as the label can be plain "coordinator".
    who=$label
    if [[ -n $path ]]; then who=$(git -C "$path" branch --show-current 2>/dev/null || true); fi
    [[ ! $who =~ ^[a-z][a-z0-9_-]*-(coord|general)$ ]] || echo "$ws|$who|$path"
  done <<<"$rows"
}

# stays_away <folder>: whether the sessions of the project there don't come back by themselves, as its settings say, and says
# why. They only do without a line for Resume, or with a clear on: who wrote something else may have meant off. Then the user is
# told in herdr too. Needs $no_repo.
stays_away() {
  local value why
  [[ -x $settings_sh ]] || return 1
  if ! value=$("$settings_sh" --project "$(project_of "$1")" get Resume); then why="Resume can't be read in its settings"
  else
    case $value in
      on) return 1 ;;
      off) say "left as it is, as Resume is off in its settings"; return 0 ;;
      *) why="Resume is neither on nor off in its settings${value:+, but: $value}" ;;
    esac
  fi
  why="left as it is, as $why. To bring it back: heel resume"
  say "$why"; isnt_back "$why"
}
# was_running: whether it still ran when herdr's server stopped. herdr then still has its name or its conversation, and
# neither of one that the user has ended.
was_running() {
  local agents panes id file
  if ! agents=$(herdr agent list) || ! panes=$(herdr pane list --workspace "$ws"); then return 0; fi  # can't tell
  if jq -e --arg who "$who" --arg ws "$ws" 'any(.result.agents[]; .name == $who and .workspace_id == $ws)' <<<"$agents" >/dev/null; then return 0; fi
  while read -r id; do
    file=$(agent_transcript "$id")
    if [[ -n $file ]] && agent_is_ours "$file" "$who"; then return 0; fi
  done < <(jq -r --arg kind "$agent_kind" '.result.panes[] | select(.agent_session.agent == $kind) | .agent_session.value' <<<"$panes")
  return 1
}

# after_restart: brings back each one that ran when herdr's server stopped, side by side, except in projects with
# the setting Resume off, or with one that can't be told. herdr starts their Claude only once someone opens herdr, so this waits for that, however long
# it takes. Who has started to use one by then isn't interrupted: after two minutes it's left as it is, and they are told.
after_restart() {
  local sessions ws who path no_repo=false turn
  turn=$data/state/after-restart-$(cksum <<<"${HERDR_SOCKET_PATH:-}" | cut -d' ' -f1)
  unset HERDR_PANE_ID  # herdr says the pane that has the focus, and this doesn't run in it
  # Only the last one counts: herdr may stop and start again while this waits.
  mkdir -p "$data/state"
  echo $$ >"$turn"
  sessions=$(sessions_open) || die "herdr didn't list its workspaces"
  while IFS='|' read -r ws who path; do
    [[ -n $ws ]] || continue
    if [[ -n $path ]] && stays_away "$path"; then continue; fi
    if ! was_running; then say "left as it is, as it had ended before"; continue; fi
    come_back "$path" &
  done <<<"$sessions"
  wait
  [[ $(cat "$turn" 2>/dev/null) != "$$" ]] || rm -f "$turn"
}
# isnt_back <what it said>: tells the user in herdr, where nobody sees what this prints.
isnt_back() { herdr notification show "$who isn't back yet" --body "${1##*"$who: "}" >/dev/null 2>&1 || true; }
# come_back <checkout path, or nothing>
come_back() {
  local began=$SECONDS in_use="" status said fresh=false
  # One that nobody has written to has no conversation yet, and general is often left alone at first. So it just starts again.
  [[ $who != *-general ]] || fresh=true
  while [[ $(cat "$turn" 2>/dev/null) == "$$" ]]; do
    # Gone, with herdr or closed by the user: then there is nothing to do.
    herdr workspace list 2>/dev/null | jq -e --arg ws "$ws" 'any(.result.workspaces[]; .workspace_id == $ws)' >/dev/null || return 0
    status=0 said=$(bring_back_alone "$1" 2>&1) || status=$?
    if [[ $status == 4 && $((SECONDS - ${in_use:=$SECONDS})) -ge ${HEEL_IN_USE_SECONDS:-120} ]]; then status=1; fi
    case $status in
      0) echo "$said"; return ;;
      3 | 4) if [[ $((SECONDS - began)) -lt 60 ]]; then sleep 1; else sleep 5; fi ;;
      *)
        echo "$said"
        isnt_back "$said"
        return 1 ;;
    esac
  done
}

# into_pane <checkout path, or nothing>: brings it back in the pane $into, once whoever typed that has their prompt back.
into_pane() {
  local now said status=0 tries
  for ((tries = 0; tries < 120; tries++)); do
    if now=$(info "$into") && at_prompt "$now"; then break; fi
    sleep 0.25
  done
  said=$(bring_back_alone "$1" 2>&1) || status=$?
  echo "$said"
  [[ $status -eq 0 ]] || isnt_back "$said"
  return "$status"
}

resume() {
  local wanted="" only="" fresh=false ws path who project left=0 seen=false sessions restarted=false into="" later=() back="" settles=""
  while [[ $# -gt 0 ]]; do
    case $1 in
      --fresh) fresh=true ;;
      --after-restart) restarted=true ;;
      --workspace) only=${2:-}; [[ -n $only ]] || wrong resume "--workspace needs a value"; shift ;;
      --back) back=${2:-}; [[ -n $back ]] || wrong resume "--back needs a value"; shift ;;
      --settle) settles=${2:-}; [[ -n $settles ]] || wrong resume "--settle needs a value"; shift ;;
      --pane) into=${2:-}; [[ -n $into ]] || wrong resume "--pane needs a value"; shift ;;
      -*) wrong resume "resume doesn't know $1" ;;
      *) [[ -z $wanted ]] || wrong resume "resume takes one name, not also $1"; wanted=$1 ;;
    esac
    shift
  done
  if $fresh && [[ -z $wanted ]]; then wrong resume "--fresh needs a name, as in heel resume <name> --fresh" 1; fi
  if $restarted && [[ -n $wanted$only ]]; then wrong resume "--after-restart is for all of them, so it takes no name" 1; fi
  [[ -z $into || -n $only ]] || wrong resume "--pane is only for what heel resume leaves behind" 1
  [[ ${HERDR_ENV:-} == 1 ]] || die "run this in a terminal inside herdr"
  if $restarted; then after_restart; return; fi
  if [[ -n $back$settles ]]; then
    [[ $wanted =~ ^[a-z][a-z0-9_-]*-(coord|general)$ ]] || wrong resume "--back and --settle are only for herdr and its sessions" 1
    who=$wanted
    if [[ -n $back ]]; then back "$back"; else settle_in "$settles"; fi
    return
  fi
  sessions=$(sessions_open) || die "herdr didn't list its workspaces"
  while IFS='|' read -r ws who path <&3; do
    [[ -n $ws && ( -z $only || $ws == "$only" ) ]] || continue
    if [[ -n $wanted && $wanted != "$who" && $wanted != "${who%-coord}" && $wanted != "${who%-general}" ]]; then
      [[ -n $path ]] || continue
      project=$(no_repo=false; project_of "$path") || continue
      [[ $wanted == "$project" ]] || continue
    fi
    seen=true
    in_order "$ws"
    if [[ -n $into ]]; then into_pane "$path" || left=1; continue; fi
    bring_back_alone "$path" || left=1
  done 3<<<"$sessions"
  $seen || die "no coordinator or general session${wanted:+ named $wanted} is open in herdr"
  if [[ ${#later[@]} -gt 0 ]]; then apart env -u HERDR_PANE_ID "$self" resume "${later[@]}"; fi
  return "$left"
}
