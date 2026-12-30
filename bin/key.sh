# shellcheck shell=bash disable=SC2154  # some variables are bin/heel's
# Sourced by uninstall.sh: takes the key out of herdr's config again. The program puts it there, for `heel key`: see
# dashboard/src/herdr_config/, which has the same lines. get.sh goes by this file to see whether this Heel has the key.
# shellcheck source=bin/herdr-config.sh
source "$(dirname "$self")/herdr-config.sh"
manifest="$(cd -P "$(dirname "$self")/.." && pwd)/herdr-plugin.toml"
plugin_id=$(sed -n 's/^id = "\([^"]*\)"$/\1/p' "$manifest" | head -n 1)
key_lines="# The coordinator of the project you're in: added by Heel.
[[keys.command]]
key = \"prefix+shift+c\"
type = \"plugin_action\"
command = \"$plugin_id.open\"
description = \"open the coordinator\""

# has_key: whether some key opens it already, ours or one that the user picked.
has_key() { [[ -r $herdr_config ]] && grep -E "^[[:space:]]*command[[:space:]]*=[[:space:]]*[\"']$plugin_id\.open[\"']" "$herdr_config" >/dev/null; }
# has_plugin: whether herdr knows the plugin.
has_plugin() { herdr plugin list --json 2>/dev/null | jq -e --arg id "$plugin_id" 'any(.result.plugins[]; .plugin_id == $id)' >/dev/null 2>&1; }
# remove_key: takes our lines out, if they are as we wrote them. Fails if there is one that isn't.
remove_key() {
  has_key || return 0
  can_change_config || return 1
  without_lines "$key_lines" "$1/without"
  why="the key in $herdr_config isn't as Heel wrote it"
  ! grep -F "$plugin_id.open" "$1/without" >/dev/null || return 1
  change_config "$1/without"
}
