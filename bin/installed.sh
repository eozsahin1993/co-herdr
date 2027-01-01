#!/usr/bin/env bash
# shellcheck disable=SC2034  # what it sets is for the script that sources it
# Where Heel's own files are. Every script that needs them sources this. The program has the same in dashboard/src/installed.rs, with
# a test that holds both to it, and nobody else knows it. Run by itself, this prints the folder. Sets:
#   data          the settings in settings.md and projects/, older ones in backup/, links to the role and
#                 the dashboard, and in state/ what scripts remember
#   settings_sh   the heel-settings skill's script, for whoever reads or changes a setting
# and home_data and new_state, the places of the two folders that an install makes.
#
# The folder is ~/.config/heel, or in $XDG_CONFIG_HOME, as herdr's own. Not every program that runs this has the same
# XDG_CONFIG_HOME, so ~/.config/heel is a link to it then, and counts without one of its own.
[[ -n ${HOME:-} ]] || { echo "Heel: HOME isn't set, so nobody can tell where Heel's files are" >&2; exit 1; }
home_data="${HOME%/}/.config/heel"
# An empty or a relative one doesn't count: it would be another folder wherever this runs.
data=$home_data new_state="${HOME%/}/.local/state/heel"
[[ ${XDG_CONFIG_HOME:-} != /* ]] || data="${XDG_CONFIG_HOME%/}/heel"
[[ ${XDG_STATE_HOME:-} != /* ]] || new_state="${XDG_STATE_HOME%/}/heel"
# The role's link is there once install.sh is done: a folder without it isn't in use yet.
if [[ ! -L $data/coordinator.md && -L $home_data/coordinator.md ]]; then data=$home_data; fi

# keep_in <path>: with HEEL_ONLY_IN, as in the tests: never a folder outside that one, such as the user's
# real settings. Of a path that isn't there yet, the folder it would be made in counts.
keep_in() {
  local at=$1 real only
  [[ -n ${HEEL_ONLY_IN:-} ]] || return 0
  if only=$(CDPATH='' cd -P "$HEEL_ONLY_IN" 2>/dev/null && pwd); then
    while [[ ! -d $at && $at == */* && -n ${at%/*} ]]; do at=${at%/*}; done
    real=$(CDPATH='' cd -P "$at" 2>/dev/null && pwd) || real=$at
  else only=$HEEL_ONLY_IN real=$at; fi  # neither is there: by their names
  [[ $real/ != "$only"/* ]] || return 0
  echo "Heel: $1 is outside $HEEL_ONLY_IN (HEEL_ONLY_IN), so nothing was read or written" >&2
  return 1
}
keep_in "$data" || exit 1
if [[ -e $data/state ]]; then keep_in "$data/state" || exit 1
elif [[ -L $data/state ]]; then
  # People clear such folders, and mkdir -p doesn't make one that a link leads to.
  state_place=$(readlink "$data/state")
  if [[ ( $state_place == "$new_state" || $state_place == "${HOME%/}"/* ) && ( -z ${HEEL_ONLY_IN:-} || $state_place/ != */../* ) ]]; then
    keep_in "$state_place" || exit 1
    mkdir -p "$state_place" 2>/dev/null || true
  fi
  unset state_place
fi
settings_sh="$HOME/.claude/skills/heel-settings/settings.sh"
[[ -x $settings_sh ]] || settings_sh="$(CDPATH='' cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)/../skills/heel-settings/settings.sh"
if [[ ${BASH_SOURCE[0]} == "$0" ]]; then printf '%s\n' "$data"; fi
