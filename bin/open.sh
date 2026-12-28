# shellcheck shell=bash disable=SC2154  # some variables are bin/coh's
# Sourced by bin/coh for `coh open`: to the coordinator of a project, which is brought back or started if need be.
# herdr's plugin runs it too, twice, for the key that opens it (see ../herdr-plugin.toml):
#   - in the background, for the folder of the pane the user is in. If the coordinator runs, that's all.
#   - or else again in a small window, as it then takes a while, and may have to ask something.
# shellcheck source=bin/existing.sh
source "$(dirname "$self")/existing.sh"
# shellcheck source=bin/resume.sh
source "$(dirname "$self")/resume.sh"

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

# ask_to_start: before the first start in a project: whoever presses a key may have meant another one.
ask_to_start() {
  local answer yes=y choice="[Y/n]" what="It gets a branch and a folder of its own, and changes nothing in yours."
  if $no_repo; then yes=n choice="[y/N]" what="This folder has no repository, so it would work in the folder itself."; fi
  printf 'There is no coordinator for %s yet. %s\n\nStart one? %s ' "$(basename "$dir")" "$what" "$choice"
  read -r answer || answer=n
  echo
  case ${answer:-$yes} in [yY] | [yY][eE][sS]) ;; *) echo "Nothing was started."; return 1 ;; esac
}

open_coordinator() {
  local dir common="" no_repo=false status=0 said="" in_window=false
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
  $typed || die "no coordinator of $dir runs. To start or bring back one, type this in a terminal, or /coh in Claude"
  # The window goes when this ends, so what went wrong has to stay until it's read.
  ! $in_window || trap 'status=$?; calm; [[ $status -eq 0 ]] || { printf "\nPress Enter to close this. "; read -r _ || true; }' EXIT
  busy "the coordinator"
  said=$(bring_back_existing "$dir" "$common" "" --fresh 2>&1) || status=$?
  calm
  case $status in
    0)
      if go_to_running "$dir" "$common"; then return; fi
      # herdr can take a moment to see what runs there. It knows the name at once.
      herdr agent focus "$(open_coordinators "$dir" "$common" | head -n 1 | cut -d'|' -f3)" >/dev/null || die "the coordinator is back, but herdr didn't go to it" ;;
    2)
      check_project
      ask_to_start || return 0
      "$self" init "$dir" ;;
    *) die "${said#coh: }" ;;
  esac
}
