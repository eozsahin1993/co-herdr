# shellcheck shell=bash disable=SC2154  # some variables are bin/heel's
# Sourced by bin/heel for `heel key`, and by uninstall.sh: the key in herdr that opens the coordinator of the project you're in.
# A plugin can't bring a key, so it's in herdr's own config, and only goes there after a yes.
# shellcheck source=bin/herdr-config.sh
source "$(dirname "$self")/herdr-config.sh"
manifest="$(cd -P "$(dirname "$self")/.." && pwd)/herdr-plugin.toml"
plugin_id=$(sed -n 's/^id = "\([^"]*\)"$/\1/p' "$manifest" | head -n 1)
key="prefix+shift+c"
key_lines="# The coordinator of the project you're in: added by Heel.
[[keys.command]]
key = \"$key\"
type = \"plugin_action\"
command = \"$plugin_id.open\"
description = \"open the coordinator\""

# has_key: whether some key opens it already, ours or one that the user picked.
has_key() { [[ -r $herdr_config ]] && grep -E "^[[:space:]]*command[[:space:]]*=[[:space:]]*[\"']$plugin_id\.open[\"']" "$herdr_config" >/dev/null; }
# has_plugin: whether herdr knows the plugin.
has_plugin() { herdr plugin list --json 2>/dev/null | jq -e --arg id "$plugin_id" 'any(.result.plugins[]; .plugin_id == $id)' >/dev/null 2>&1; }
# key_there: the one that has_key found, as it's written in the config. Nothing if it's written in some other way.
key_there() {
  awk -v command="$plugin_id.open" '
    function value(line,   quote) {
      sub(/^[^=]*=[[:space:]]*/, "", line); quote = substr(line, 1, 1); line = substr(line, 2)
      return quote ~ /["\047]/ ? substr(line, 1, index(line, quote) - 1) : ""
    }
    function told() { if (ours && key != "" && !done) { print key; done = 1 } }
    /^[[:space:]]*\[/ { told(); key = ""; ours = 0 }
    /^[[:space:]]*key[[:space:]]*=/ { key = value($0) }
    /^[[:space:]]*command[[:space:]]*=/ { ours = value($0) == command }
    END { told() }' "$herdr_config"
}
# key_words <key>: as the user presses it, with the prefix of their config.
key_words() {
  local prefix=""
  [[ $1 == prefix+* ]] || { echo "$1"; return; }
  [[ ! -r $herdr_config ]] || prefix=$(sed -nE "s/^[[:space:]]*prefix[[:space:]]*=[[:space:]]*[\"']([^\"']+)[\"'].*/\1/p" "$herdr_config" | head -n 1)
  echo "${prefix:-ctrl+b}, then ${1#prefix+}"
}
key_by_hand() { printf 'To have it, put this in %s by hand, with a key of your choice:\n\n%s\n\nThen run: herdr server reload-config\n' "$herdr_config" "$key_lines"; }

# try_key <folder>: makes the config with the key in it, as <folder>/config.toml. Fails if it can't be used, and says why in $why.
try_key() {
  can_change_config || return 1
  with_lines "$key_lines" "$1/config.toml"
  herdr_takes "$1/config.toml" && return
  if [[ $why == *"$key: "* ]]; then why="$(key_words "$key") does something else in your herdr already"
  else why="herdr doesn't accept $herdr_config with it. It says: $why"; fi
  return 1
}
write_key() {
  change_config "$1/config.toml" || die "couldn't write $herdr_config"
  rm -f "$data/state/no-key"
  reload_config
}
# remove_key: takes our lines out, if they are as we wrote them. Fails if there is one that isn't.
remove_key() {
  has_key || return 0
  can_change_config || return 1
  without_lines "$key_lines" "$1/without"
  ! cmp -s "$herdr_config" "$1/without" || without_lines "$(old_words "$key_lines")" "$1/without"
  why="the key in $herdr_config isn't as Heel wrote it"
  ! grep -F "$plugin_id.open" "$1/without" >/dev/null || return 1
  change_config "$1/without"
}

# ask_key: for get.sh, in a terminal: once. A no is remembered, as each update of the plugin comes by here.
ask_key() {
  local answer
  if has_key || [[ -e $data/state/no-key ]] || ! try_key "$1"; then return 0; fi
  printf 'A key for it, in herdr? %s opens the coordinator of the project you'"'"'re in.\nThat adds a few lines to %s. [Y/n] ' "$(key_words "$key")" "$(short "$herdr_config")"
  read -r answer || answer=n
  case $answer in
    '' | [yY] | [yY][eE][sS]) write_key "$1" ;;
    *) mkdir -p "$data/state"; : >"$data/state/no-key"; echo "No key. For one later: heel key --write" ;;
  esac
}

key_command() {
  local tmp there
  [[ $# -le 1 ]] || wrong key "key takes one flag, not also $2"
  command -v herdr >/dev/null || die "herdr isn't installed"
  tmp=$(mktemp -d) && [[ -n $tmp ]] || die "mktemp -d gave no folder"
  # shellcheck disable=SC2064  # this folder, now
  trap "rm -rf '$tmp'" EXIT
  case ${1:-} in
    --ask) ask_key "$tmp" ;;
    --words) if has_key && there=$(key_there) && [[ -n $there ]]; then key_words "$there"; else return 1; fi ;;  # for get.sh too
    --remove)
      has_key || { echo "There is no key for it in $herdr_config"; return; }
      remove_key "$tmp" || die "$why, so it stays as it is. Take it out by hand"
      reload_config
      echo "Took the key out of $herdr_config${kept:+, and kept the old one as $kept}" ;;
    '' | --write)
      if has_key; then echo "There is a key for it already, in $herdr_config"
      elif ! try_key "$tmp"; then echo "$why, so nothing was changed."; echo; key_by_hand; [[ -z ${1:-} ]] || return 1
      elif [[ -z ${1:-} ]]; then
        printf '%s would open the coordinator of the project you'"'"'re in. This would go at the end of %s:\n\n%s\n\nNothing is changed yet. To add it, run in a terminal: heel key --write\n' "$(key_words "$key")" "$herdr_config" "$key_lines"
      else
        write_key "$tmp"
        echo "Added it to $herdr_config${kept:+, and kept the old one as $kept}. In herdr, press $(key_words "$key")"
      fi
      has_plugin || printf '\nherdr doesn'"'"'t have the plugin yet that the key needs. To add it: herdr plugin link %q\n' "$(dirname "$manifest")" ;;
    *) wrong key "key doesn't know $1" ;;
  esac
}
