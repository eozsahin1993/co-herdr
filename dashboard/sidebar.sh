#!/usr/bin/env bash
# Fit herdr's own sidebar and bar to Heel: the lines herdr's config needs for it.
# Only names in the sidebar, in its agents list what waits on you, below it the leads that have
# handed over, and then those that work, each with a second line that says more, and the plan
# limits at the right of the tabs. The report sends what the sidebar shows while it runs, and
# herdr shows it only with these lines.
#
#   sidebar.sh            shows what would be added, and changes nothing
#   sidebar.sh --write    adds it, and keeps the old config as <name>.before-heel
#   sidebar.sh --remove   takes them out again, if they are as they were added: for `heel uninstall`
#   sidebar.sh --update [--dry-run]    for install.sh, so for `heel update`: only puts the lines of an
#                         earlier Heel right, and says nothing if there are none
#
# A config with [ui], [ui.sidebar] or [theme.custom] settings of its own is never changed:
# it says what to add by hand. But in one with the lines of an earlier Heel, those are replaced.
#
# No line but the one for a stuck lead has a color: herdr takes only a fixed one there, which
# doesn't follow its theme.
#
# The program does it: src/herdr_config/. This only runs it.
set -euo pipefail

# shellcheck source=dashboard/binary.sh
source "$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)/binary.sh"
# install.sh has just tried to get the program, and said so if it couldn't. A dry run must not get it at all.
if [[ ${1:-} == --update && ! -x $program ]]; then exit 0; fi
run_program sidebar "$@"
