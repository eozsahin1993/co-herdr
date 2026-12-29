#!/usr/bin/env bash
# shellcheck disable=SC2034  # what it sets is for the script that sources it
# The only place that knows where Heel's own files are. Every script that needs them sources
# this, and the panes' program runs it: then it prints the folder. Sets:
#   data          the settings in settings.md and projects/, older ones in backup/, links to the role and
#                 the dashboard, and in state/ what scripts remember
#   settings_sh   the heel-settings skill's script, for whoever reads or changes a setting
# and for bin/move.sh, which brings the files there: new_data, home_data, new_state, old_data and older_data.
#
# The folder is ~/.config/heel, or in $XDG_CONFIG_HOME, as herdr's own. Not every program that runs this has the same
# XDG_CONFIG_HOME, so ~/.config/heel is a link to it then, and counts without one of its own.
# Until January 2027 it was in ~/.claude, by names that old-names.sh knows. Those are links to it now, and such a link
# counts, whatever XDG_CONFIG_HOME says. A `git pull` brings these scripts at once, but only install.sh moves
# the folder. In between this points to where it still is, and nothing starts a second one.
# shellcheck source=bin/old-names.sh
source "$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)/old-names.sh"
home_data="${HOME%/}/.config/heel"
# An empty or a relative one doesn't count: it would be another folder wherever this runs.
new_data=$home_data new_state="${HOME%/}/.local/state/heel"
[[ ${XDG_CONFIG_HOME:-} != /* ]] || new_data="${XDG_CONFIG_HOME%/}/heel"
[[ ${XDG_STATE_HOME:-} != /* ]] || new_state="${XDG_STATE_HOME%/}/heel"

# is_own_link <link>: whether install.sh made it, by where it leads. That can be in the home of another machine, as by a repo
# that has all of ~/.claude. A repo of the user's can have a folder of that name too, so only right in a home.
is_own_link() {
  local to; to=$(readlink "$1")
  [[ $to != "$new_data" && $to != "$old_data" ]] || return 0
  [[ $to != "${HOME%/}"/* && $to =~ $old_link_pattern ]]
}
data=$new_data
if [[ -L $old_data ]]; then
  data=$(readlink "$old_data")
  # A link of the user's to a folder that isn't there now, such as on another disk: nothing may be made in its place, and
  # through that link nothing can be.
  if [[ ! -d $old_data ]] && is_own_link "$old_data"; then data=$new_data
  elif [[ $data != /* || ! -d $old_data ]]; then data=$old_data; fi
# The role's link is there once install.sh is done: a folder without it isn't in use yet.
elif [[ ! -L $new_data/coordinator.md ]]; then
  if [[ -d $old_data ]]; then data=$old_data
  elif [[ -d $older_data ]]; then data=$older_data
  elif [[ -L $home_data/coordinator.md ]]; then data=$home_data new_data=$home_data; fi
fi

# keep_in <path>: with HEEL_ONLY_IN, as in the tests: never a folder outside that one, such as the user's
# real settings. Of a path that isn't there yet, the folder it would be made in counts.
keep_in() {
  local at=$1 real only
  [[ -n ${HEEL_ONLY_IN:-} ]] || return 0
  if only=$(cd -P "$HEEL_ONLY_IN" 2>/dev/null && pwd); then
    while [[ ! -d $at && $at == */* && -n ${at%/*} ]]; do at=${at%/*}; done
    real=$(cd -P "$at" 2>/dev/null && pwd) || real=$at
  else only=$HEEL_ONLY_IN real=$at; fi  # neither is there: by their names
  [[ $real/ != "$only"/* ]] || return 0
  echo "Heel: $1 is outside $HEEL_ONLY_IN (HEEL_ONLY_IN), so nothing was read or written" >&2
  return 1
}
keep_in "$data" || exit 1
# People clear such folders, and mkdir -p doesn't make one that a link leads to.
if [[ -L $data/state && ! -e $data/state ]]; then
  state_place=$(readlink "$data/state")
  if [[ $state_place == "$new_state" || $state_place == "${HOME%/}"/* ]] && keep_in "$state_place"; then mkdir -p "$state_place" 2>/dev/null || true; fi
  unset state_place
fi
# mend <name>: a script of the user's can make a relative link at the old place. It ends up in this folder, from where it
# would lead elsewhere.
mend() {
  local to
  [[ -L $data/$1 && ! -e $data/$1 ]] || return 0
  to=$(readlink "$data/$1")
  [[ $to == ../* && -e ${old_data%/*}/${to#../} ]] || return 0
  ln -sfn "${old_data%/*}/${to#../}" "$data/$1" 2>/dev/null || true
}
mend settings.md; mend projects
settings_sh="$HOME/.claude/skills/heel-settings/settings.sh"
[[ -x $settings_sh ]] || settings_sh="$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)/../skills/heel-settings/settings.sh"
if [[ ${BASH_SOURCE[0]} == "$0" ]]; then printf '%s\n' "$data"; fi
