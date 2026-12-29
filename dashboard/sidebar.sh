#!/usr/bin/env bash
# Fit herdr's own sidebar and bar to co-herdr: the lines herdr's config needs for it.
# Only names in the sidebar, in its agents list what waits on you and below it the leads that
# work, with a second line that says for what or how long, and the plan limits at the right of
# the tabs. The report sends what the sidebar shows while it runs, and herdr shows it only with
# these lines.
#
#   sidebar.sh            shows what would be added, and changes nothing
#   sidebar.sh --write    adds it, and keeps the old config as <name>.before-co-herdr
#   sidebar.sh --remove   takes them out again, if they are as they were added: for `coh uninstall`
#   sidebar.sh --update [--dry-run]    for install.sh, so for `coh update`: only puts the lines of an
#                         earlier co-herdr right, and says nothing if there are none
#
# A config with [ui], [ui.sidebar] or [theme.custom] settings of its own is never changed:
# it says what to add by hand. But in one with the lines of an earlier co-herdr, those are replaced.
#
# No line has a color: herdr takes only a fixed one there, which wouldn't follow its theme.
# shellcheck disable=SC2016  # the $names in single quotes are herdr's, not the shell's
set -euo pipefail

say() { echo "sidebar: $*"; }
die() { say "$*" >&2; exit 1; }

write=false only_ours=false remove=false
case $#:$* in
  0:) ;;
  1:--write) write=true ;;
  1:--remove) remove=true ;;
  1:--update) write=true only_ours=true ;;
  "2:--update --dry-run") only_ours=true ;;
  *)
    if [[ $1 == --write || $1 == --remove || $1 == --update ]]; then shift; fi
    echo "coh: sidebar doesn't know $1. See: coh help sidebar" >&2; exit 2 ;;
esac
if ! command -v herdr >/dev/null; then
  ! $only_ours || exit 0
  die "herdr isn't installed"
fi
# shellcheck source=bin/herdr-config.sh
source "$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)/../bin/herdr-config.sh"
config=$herdr_config

# The report writes the words for state_text and $working, and knows by them that these lines are here. herdr
# writes state_text in the color its theme has for the agent's status. Its own words for that stay hidden.
# The comment behind it is for a report from before an update that still runs: it looks for that word here.
# The project is behind the lead's name, cut by the report to what that leaves, as herdr would cut both. No machine: herdr
# has its name on every row once a second one is saved, also with all agents on one, and a rule can't see that.
names='  ["state_icon", { token = "workspace", bold = true }, "$project"],'
# With it came a wider sidebar, so that both names fit. What was there before:
old_width='sidebar_width = 28' width='sidebar_width = 32'
old_names='  ["state_icon", { token = "workspace", bold = true }, { token = "machine", dim = true, rules = [{ equals = "Local", hide = true }] }],'
about='# co-herdr: names only, and under a lead what it waits on you for or how long it has worked, while the report runs.'
status='  [{ token = "state_text", rules = [{ equals = "blocked", hide = true }, { equals = "working", hide = true }, { equals = "done", hide = true }, { equals = "idle", hide = true }] }],  # in place of $need'
working='  ["$working"],'
lines=$(cat <<TOML
$about
[ui.sidebar.spaces]
rows = [["state_icon", "workspace"]]

[ui.sidebar.agents]
row_gap = 1
rows = [
$names
$status
$working
]

# A narrow sidebar, the panes' names in their frames, and the plan limits at the
# right of the tabs.
[ui]
$width
show_agent_labels_on_pane_borders = true
tab_bar_right = [{ type = "command", command = "~/.local/bin/coh bar", interval_seconds = 5, timeout_seconds = 4 }]

# No bar behind the tabs.
[theme.custom]
panel_bg = "reset"
TOML
)
reload="herdr server reload-config"
by_hand() {
  printf 'To have this look, put this in %s by hand, in the tables you have:\n\n%s\n\nThen run: %s\n' "$config" "$lines" "$reload"
}
if $remove; then
  if [[ ! -r $config ]] || ! grep '^# co-herdr: names only' "$config" >/dev/null; then say "co-herdr's lines aren't in $config"; exit 0; fi
  tmp=$(mktemp -d) && [[ -n $tmp ]] || die "mktemp -d gave no folder"
  trap 'rm -rf "$tmp"' EXIT
  can_change_config || die "$why, so co-herdr's lines are still in it"
  without_lines "$lines" "$tmp/config.toml"
  ! cmp -s "$config" "$tmp/config.toml" || die "co-herdr's lines in $config were changed since, so they stay. Take them out by hand, from \"# co-herdr: names only\" on"
  change_config "$tmp/config.toml"
  exit 0
fi
row_by_hand() {
  ! $old_status || printf 'For the colors of herdr'"'"'s theme, put this in the place of the row with $need by hand:\n\n%s\n\n' "$status${adds:+$'\n'$adds}"
  ! $no_project || printf 'For the project behind the name of a lead, put this in the place of the row with the names by hand:\n\n%s\n\nBoth names fit with this in [ui]:\n\n%s\n\n' "$names" "$width"
  printf 'Then run: %s\n' "$reload"
}

# old_status: the row with $need is there, and no_project: the one with only the names and the machine.
update=false old_status=false no_project=false adds=""
[[ ! -e $config || ( -f $config && -r $config ) ]] || die "can't read $config"
if [[ -e $config ]]; then
  has() { grep -v '^[[:space:]]*#' "$config" | grep -F "$1" >/dev/null; }
  if ! has '"$project"' && tr -d '\r' <"$config" | grep -xF -e "$old_names" >/dev/null; then no_project=true; fi
  if has '"$need"'; then
    update=true old_status=true; if ! has '$working'; then adds=$working; fi
  elif $no_project && has '$working' && has state_text; then
    update=true
  elif has '$working' && has state_text; then
    if $only_ours; then exit 0; fi
    if has '"$project"'; then say "$config has these lines already: nothing to do"; exit 0; fi
    say "$config has these lines, but the row with the names was changed, so it stays as it is."
    no_project=true; row_by_hand
    exit 0
  elif ! $only_ours && sed "s/[[:space:]\"']//g" "$config" | grep -E '^\[(ui(\.sidebar(\.(spaces|agents))?)?|theme\.custom)\]|^(ui|theme)[.=]|^custom[.=]' >/dev/null; then
    say "$config has [ui], sidebar or [theme.custom] settings of its own, so it stays as it is."
    if grep -F '$stage' "$config" >/dev/null; then say "the lines with \$stage are from an earlier co-herdr: these go in their place"; fi
    by_hand
    exit 0
  fi
fi
if $only_ours && ! $update; then exit 0; fi
# Such as one that a tool for dotfiles wrote. Its folder counts too, as the backup goes there.
if $write && [[ -e $config && ! ( -w $config && -w $(dirname "$config") ) ]]; then
  if [[ -w $config ]]; then what="the folder of $config"; else what=$config; fi
  say "$what is read-only, so nothing is changed."
  if $update; then row_by_hand; else by_hand; fi
  $only_ours || exit 1
  exit 0
fi

# herdr itself says whether it takes the new config, before anything is changed.
tmp=$(mktemp -d) && [[ -n $tmp ]] || die "mktemp -d gave no folder"
trap 'rm -rf "$tmp"' EXIT
new="$tmp/config.toml"
if $update; then
  # The lines are there. In those from before $project, the row with the names gets it, and the width goes from ours of
  # then to ours of now. In those from before state_text, that takes the place of $need, which had fixed colors. In
  # those from before $working, it goes below, with space between the agents unless that's set already. All else stays.
  # A table's name has no quotes, braces or commas here, as a row of tokens has.
  gap=$(awk '/^[[:space:]]*\[[^]"{},]+\][[:space:]]*(#.*)?$/ { agents = /^[[:space:]]*\[ui\.sidebar\.agents\]/ } agents && /^[[:space:]]*row_gap[[:space:]]*=/ { print "set"; exit }' "$config")
  want=0 old=""
  ! $old_status || want=1
  ! $no_project || old=$old_names
  if ! GAP=$gap STATUS=$status ADDS=$adds ABOUT=$about WANT=$want OLD=$old NAMES=$names \
    OLD_WIDTH=$old_width WIDTH=$width awk '
    { ORS = sub(/\r$/, "") ? "\r\n" : "\n" }  # each line keeps the ending it has
    /^# co-herdr: names only, and under a lead what it waits on you for, while the report runs\.$/ { print ENVIRON["ABOUT"]; next }
    ENVIRON["OLD"] != "" && $0 == ENVIRON["OLD"] { print ENVIRON["NAMES"]; next }
    ENVIRON["OLD"] != "" && $0 == ENVIRON["OLD_WIDTH"] { print ENVIRON["WIDTH"]; next }
    /^[[:space:]]*\[\{ token = "\$need", fg = "#[0-9a-fA-F]+", rules = \[\{ contains = "review", fg = "#[0-9a-fA-F]+" \}\] \}\],$/ {
      print ENVIRON["STATUS"]; found++
      if (ENVIRON["ADDS"] != "") print ENVIRON["ADDS"]
      next
    }
    /"\$need"/ && !/^[[:space:]]*#/ { found = 9 }  # a line that is not ours any more
    { print }
    /^\[ui\.sidebar\.agents\]/ && ENVIRON["ADDS"] != "" && ENVIRON["GAP"] == "" { print "row_gap = 1" }
    END { exit found != ENVIRON["WANT"] }' "$config" >"$new"; then
    say "$config has the lines of an earlier co-herdr, but changed, so it stays as it is."
    row_by_hand
    exit 0
  fi
else
  with_lines "$lines" "$new"
fi
if ! herdr_takes "$new"; then
  say "herdr doesn't accept $config with the new lines, so it stays as it is. It says:"
  printf '%s\n\n' "$why"
  if $update; then row_by_hand; else by_hand; fi
  exit 1
fi

if ! $write && $update; then
  say "$config has the lines of an earlier co-herdr. This would change in it:"
  echo; diff "$config" "$new" || true
  printf '\nNothing is changed yet. To change it, run in a terminal: coh sidebar --write\n'
  exit 0
fi
if ! $write; then
  say "this would go at the end of $config:"
  printf '\n%s\n\nNothing is changed yet. To add it, run in a terminal: coh sidebar --write\n' "$lines"
  exit 0
fi
change_config "$new"
[[ -z $kept ]] || say "kept the old config as $kept"
if $update; then
  say "updated the lines in $config."
  ! $old_status || say "They now have the colors of herdr's theme, and follow it."
  ! $no_project || say "In the agents list, the project is now behind the name of each lead, and the machine is gone."
  say "To see them, press Ctrl-C in each open report and run coh layout there, then run: $reload"
else say "added the lines to $config. To see them, run in a terminal: $reload"; fi
