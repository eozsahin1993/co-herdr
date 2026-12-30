# shellcheck shell=bash disable=SC2154,SC2034  # some variables are bin/heel's
# Sourced by bin/heel for `heel open`: to the coordinator of a project, which is brought back or started if need be.
# herdr's plugin runs it too, twice, for the key that opens it (see ../herdr-plugin.toml):
#   - in the background, for the folder of the pane the user is in. If the coordinator runs, that's all.
#   - or else again in a small window, as it then takes a while, and may have to ask something.
# shellcheck source=bin/existing.sh
source "$(dirname "$self")/existing.sh"

# info <pane>: what runs there.
info() { herdr pane process-info --pane "$1" 2>/dev/null | jq -ce '.result.process_info | objects'; }
# go_to_running <folder> <git's common folder, or nothing>: to the project's coordinator, if one is complete.
go_to_running() {
  local open ws label who pane running
  open=$(open_coordinators "$1" "$2") || return 1
  while IFS='|' read -r ws label who; do
    [[ -n $ws ]] || continue
    while IFS= read -r pane; do
      running=$(agent_process "$(info "$pane")") || continue
      if [[ -n $running ]] && agent_is_complete "$running" && herdr agent focus "$pane" >/dev/null; then return 0; fi
    done < <(herdr pane list --workspace "$ws" | jq -r --arg kind "$agent_kind" '.result.panes[] | select(.agent == $kind) | .pane_id')
  done <<<"$open"
  return 1
}

open_coordinator() {
  local dir project ws who common="" no_repo=false status=0 said="" in_window=false
  [[ $# -le 1 ]] || wrong open "open takes one folder, not also $2"
  [[ ${1:-} != -* ]] || wrong open "there is no flag $1"
  dir=${1:-$PWD}
  if [[ $# -eq 0 && -n ${HERDR_PLUGIN_ACTION_ID:-} ]]; then
    dir=$(jq -r '.focused_pane_cwd // .workspace_cwd // empty' <<<"${HERDR_PLUGIN_CONTEXT_JSON:-null}")
  elif [[ -n ${HERDR_PLUGIN_ENTRYPOINT_ID:-} ]]; then in_window=true; fi
  dir=$(cd "${dir:-/nowhere}" 2>/dev/null && pwd -P) || die "can't open the folder ${1:-$dir}"
  if common=$(git -C "$dir" rev-parse --path-format=absolute --git-common-dir 2>/dev/null); then dir=$(cd "$(dirname "$common")" && pwd -P)
  else common="" no_repo=true; fi

  # From a plain terminal: init starts herdr first.
  if [[ ${HERDR_ENV:-} != 1 ]]; then exec "$self" init "$dir"; fi
  if go_to_running "$dir" "$common"; then return; fi
  if [[ -n ${HERDR_PLUGIN_ACTION_ID:-} ]]; then
    exec herdr plugin pane open --plugin "$HERDR_PLUGIN_ID" --entrypoint open --cwd "$dir" >/dev/null
  fi
  $typed || die "no coordinator of $dir runs. To start or bring back one, type this in a terminal, or /heel in Claude"
  # The window goes when this ends, so what went wrong has to stay until it's read.
  ! $in_window || trap 'status=$?; calm; [[ $status -eq 0 ]] || { printf "\nPress Enter to close this. "; read -r _ || true; }' EXIT
  busy "the coordinator"
  said=$(bring_back_existing "$dir" "$common" "" --fresh 2>&1) || status=$?
  calm
  case $status in
    0)
      if go_to_running "$dir" "$common"; then return; fi
      IFS='|' read -r ws _ who < <(open_coordinators "$dir" "$common")
      # Typed in its own workspace, maybe in the very pane that it now comes back in.
      if [[ $ws == "${HERDR_WORKSPACE_ID:-}" ]]; then echo "$said" | head -n 1; return; fi
      # herdr can take a moment to see what runs there. It knows the name at once.
      herdr agent focus "$who" >/dev/null || die "the coordinator is back, but herdr didn't go to it" ;;
    2)
      check_project
      project=$(project_of "$dir")
      # In a new project, the table of the settings comes first, and is the question.
      if $no_repo || ! has_first_look; then ask_to_start || return 0; fi
      "$self" init "$dir" ;;
    *) die "${said#heel: }" ;;
  esac
}
