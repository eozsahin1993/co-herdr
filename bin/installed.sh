# shellcheck shell=bash
# shellcheck disable=SC2034  # what it sets is for the script that sources it
# Sourced by every script that needs what install.sh put in place. Sets:
#   data          the role, the dashboard, the settings in settings.md and projects/, and what scripts remember in state/
#   settings_sh   the coh-settings skill's script, the only one that reads and writes settings
#
# Until December 2026 the folder was ~/.claude/herdr-coord and the skill coord-settings. A
# `git pull` brings these scripts at once, but only install.sh moves the folder and links the
# skill. So in between this points to where they still are, and nothing starts a second folder.
data="$HOME/.claude/co-herdr"
[[ -e $data || ! -d $HOME/.claude/herdr-coord ]] || data="$HOME/.claude/herdr-coord"
# With COH_ONLY_IN, as in the tests: never a folder outside that one, such as the user's real settings.
if [[ -n ${COH_ONLY_IN:-} ]]; then
  real=$(cd -P "$data" 2>/dev/null && pwd) || real=$data
  only=$(cd -P "$COH_ONLY_IN" 2>/dev/null && pwd) || only=/nowhere
  if [[ $real/ != "$only"/* && $real/ != "$COH_ONLY_IN"/* ]]; then
    echo "co-herdr: $real is outside $COH_ONLY_IN (COH_ONLY_IN), so nothing was read or written" >&2
    exit 1
  fi
  unset real only
fi
settings_sh="$HOME/.claude/skills/coh-settings/settings.sh"
[[ -x $settings_sh ]] || settings_sh="$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)/../skills/coh-settings/settings.sh"
