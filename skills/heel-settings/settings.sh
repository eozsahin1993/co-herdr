#!/usr/bin/env bash
# Show and change the coordinator's settings: one line per setting, "- Key: value".
#
#   settings.sh show                 all of it: each setting in force, the user's rules and "Next up"
#   settings.sh show --chat          only the settings and the rules, in plain words, for the user to read in the chat
#   settings.sh show --terminal      the same as an aligned table: what `heel settings` prints
#   settings.sh line [--rules]       what decides about reviews and merges, in one line, with the rules below it: other scripts print that
#   settings.sh get <Key>            a setting's value in force
#   settings.sh set <Key> <value>    set it for this project alone
#   settings.sh remove <Key>         take this project's own one out: the shared one counts again
#   settings.sh add '<line>'         add a rule of the user's own, for this project. Not an idea or a question, unless: add --rule '<line>'
#   settings.sh remove '<line>'      take a rule out again
#   settings.sh --shared set|remove|add ...    the same, for all projects
#   settings.sh next                 this project's "Next up" list: ideas and open questions, numbered
#   settings.sh next add '<item>'    put one on it
#   settings.sh next remove <n>      take number n off it
#   settings.sh files                where the settings are: the shared file, then this project's
#   settings.sh tidy [--dry-run]     move an older file's rules and "Next up" to where they are now
#   settings.sh check <Key> <value>  whether it can be set to that: what is wrong with it, or what to know about it
#   settings.sh carry [--dry-run]    in all files: write down for leads what an older Worker model says for them too
#
# What the table of `heel settings` does, for its tests, also with --shared for the second:
#   settings.sh table                all that it shows, in lines with tabs: dashboard/src/settings/view/print.rs
#   settings.sh pick <Key> <value>   as set, but what counts without a line of its own gets none. Prints only what to know about it
#   settings.sh back <Key> …         undoes that: `back` in dashboard/src/settings/logic/change.rs
#   settings.sh now <Role> [<model>] what that role's agent runs as now, with that model or with none of its own: model, tab, effort
#
# The project is the repo you run it in (by its main checkout's folder name),
# or the folder itself outside a repo. --project <name> picks one instead. Without it, in / and in a folder that is gone, what is
# only a project's fails, and the rest is what counts for all projects, which it says.
# --here: this folder is a project, even outside a repo and without any settings yet.
#
# The files, in ~/.config/heel (bin/installed.sh):
#   settings.md                      for all projects: settings, and the user's rules
#   projects/<project>.md            the settings of one project, where it differs
#   projects/notes/<project>.md      its rules and its "Next up" list
#   backup/                          files as they were before `tidy` or `carry` changed them
#
# All of it is done by the program that draws the panes too (dashboard/src/settings/), the only place that knows the rules.
# This only starts it, for the folder that bin/installed.sh says. Without a program that fits these sources it gets one, and
# if it can't, it fails and says so: nobody may take a setting for its default because it couldn't be read.
set -euo pipefail

repo=$(cd -P "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)
# shellcheck source=bin/installed.sh
source "$repo/bin/installed.sh"
# shellcheck source=dashboard/settings-program.sh
source "$repo/dashboard/settings-program.sh"
ran=${HEEL_RAN:-$0}
unset HEEL_RAN
if ! settings_ready && ! { HEEL_RAN=$ran "$repo/dashboard/fetch.sh" >&2 && settings_ready; }; then
  echo "settings.sh: without that program no setting can be read or changed, so nothing was done" >&2; exit 1
fi
exec "$settings_program" settings.sh "$data" "$@"
