#!/usr/bin/env bash
# Open the dashboard beside a coordinator: Claude keeps the left side at full
# height, and on the right come the report and the usage. The focus stays where it
# is.
#
#   open.sh                                     this herdr workspace, a coordinator's
#   open.sh --only report|usage                 the same, but only that pane
#   open.sh --only settings                     the settings, below Claude, until the user is done with them
#   open.sh --folder [--only ...]               the same for the coordinator in whose folder this is run, if there is one:
#                                               its own panes being there would say nothing about those
#   open.sh <pane id> <folder> [--no-repo]      beside that pane, for a new coordinator
#
# Safe to run again, as `heel layout` does. It goes by the panes' names:
# - a missing pane is opened in its place, never a second one of a name;
# - the report or the usage is started again only in the pane of that name, and
#   only while that sits at a shell prompt that is surely empty, as after a restart of herdr;
# - every other pane is left alone, and so is everything if the user's own changes
#   leave no clear place for a missing pane. It says so then.
#
# The program does it: src/layout/. This only runs it.
set -euo pipefail

# shellcheck source=dashboard/binary.sh
source "$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)/binary.sh"
run_program layout "$@"
