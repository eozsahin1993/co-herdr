#!/usr/bin/env bash
# Fit herdr's own sidebar and bar to co-herdr: the lines herdr's config needs for it.
# Only names in the sidebar, in its agents list what waits on you and below it the leads that
# work, with a second line that says for what or how long, and the plan limits at the right of
# the tabs. The report sends what the sidebar shows while it runs, and herdr shows it only with
# these lines.
#
#   sidebar.sh            shows what would be added, and changes nothing
#   sidebar.sh --write    adds it, and keeps the old config as <name>.before-co-herdr
#
# A config with [ui], [ui.sidebar] or [theme.custom] settings of its own is never changed:
# it says what to add by hand. But one with the lines of an earlier co-herdr gets the line it lacks.
# shellcheck disable=SC2016  # the $names in single quotes are herdr's, not the shell's
set -euo pipefail

say() { echo "sidebar: $*"; }
die() { say "$*" >&2; exit 1; }

write=false
case $#:${1:-} in
  0:) ;;
  1:--write) write=true ;;
  *)
    if [[ $1 == --write ]]; then shift; fi
    echo "coh: sidebar doesn't know $1. See: coh help sidebar" >&2; exit 2 ;;
esac
command -v herdr >/dev/null || die "herdr isn't installed"
config=${HERDR_CONFIG_PATH:-${XDG_CONFIG_HOME:-$HOME/.config}/herdr/config.toml}

# The colors of the theme set now, as herdr takes only #rrggbb here.
# shellcheck source=dashboard/binary.sh
source "$(dirname "$0")/binary.sh"
read -r red yellow < <("$program" theme 2>/dev/null) || { red="#f38ba8"; yellow="#f9e2af"; }

# The report writes $need and $working, and knows by them that these lines are here.
about='# co-herdr: names only, and under a lead what it waits on you for or how long it has worked, while the report runs.'
working='  ["$working"],'
lines=$(cat <<TOML
$about
[ui.sidebar.spaces]
rows = [["state_icon", "workspace"]]

[ui.sidebar.agents]
row_gap = 1
rows = [
  ["state_icon", { token = "workspace", bold = true }, { token = "machine", dim = true, rules = [{ equals = "Local", hide = true }] }],
  [{ token = "\$need", fg = "$red", rules = [{ contains = "review", fg = "$yellow" }] }],
$working
]

# A narrow sidebar, the panes' names in their frames, and the plan limits at the
# right of the tabs.
[ui]
sidebar_width = 28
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

update=false
[[ ! -e $config || ( -f $config && -r $config ) ]] || die "can't read $config"
if [[ -e $config ]]; then
  has() { grep -v '^[[:space:]]*#' "$config" | grep -F "$1" >/dev/null; }
  if has '$need'; then
    if has '$working'; then
      say "$config has these lines already: nothing to do"
      exit 0
    fi
    update=true
  fi
  if ! $update && sed "s/[[:space:]\"']//g" "$config" | grep -E '^\[(ui(\.sidebar(\.(spaces|agents))?)?|theme\.custom)\]|^(ui|theme)[.=]|^custom[.=]' >/dev/null; then
    say "$config has [ui], sidebar or [theme.custom] settings of its own, so it stays as it is."
    if grep -F '$stage' "$config" >/dev/null; then say "the lines with \$stage are from an earlier co-herdr: these go in their place"; fi
    by_hand
    exit 0
  fi
fi

# herdr itself says whether it takes the new config, before anything is changed.
tmp=$(mktemp -d) && [[ -n $tmp ]] || die "mktemp -d gave no folder"
trap 'rm -rf "$tmp"' EXIT
new="$tmp/config.toml"
if $update; then
  # The lines are there, from before $working: it goes below $need, with space between the agents
  # unless that's set already. All else stays as it is.
  # A table's name has no quotes, braces or commas here, as a row of tokens has.
  gap=$(awk '/^[[:space:]]*\[[^]"{},]+\][[:space:]]*(#.*)?$/ { agents = /^[[:space:]]*\[ui\.sidebar\.agents\]/ } agents && /^[[:space:]]*row_gap[[:space:]]*=/ { print "set"; exit }' "$config")
  if ! GAP=$gap WORKING=$working ABOUT=$about awk '
    /^# co-herdr: names only, and under a lead what it waits on you for, while the report runs\.$/ { print ENVIRON["ABOUT"]; next }
    { print }
    /^\[ui\.sidebar\.agents\]/ && ENVIRON["GAP"] == "" { print "row_gap = 1" }
    /^[[:space:]]*\[\{ token = "\$need",.*\],$/ { print ENVIRON["WORKING"]; found++ }
    END { exit found != 1 }' "$config" >"$new"; then
    say "$config has the lines of an earlier co-herdr, but changed, so it stays as it is."
    printf 'To see the leads that work too, put this below the row with $need by hand:\n\n%s\n\nThen run: %s\n' "$working" "$reload"
    exit 0
  fi
else
  if [[ -s $config ]]; then
    cat "$config" >"$new"
    [[ -z $(tail -c 1 "$config") ]] || echo >>"$new"
    echo >>"$new"
  fi
  printf '%s\n' "$lines" >>"$new"
fi
if ! problem=$(HERDR_CONFIG_PATH="$new" herdr config check 2>&1); then
  say "herdr doesn't accept $config with the new lines, so it stays as it is. It says:"
  printf '%s\n\n' "$problem"
  by_hand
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
mkdir -p "$(dirname "$config")"
if [[ -e $config ]]; then
  keep="$config.before-co-herdr"
  [[ ! -e $keep && ! -L $keep ]] || keep="$keep.$(date +%Y%m%d-%H%M%S)"  # never overwrite an earlier one
  cp -p "$config" "$keep"
  say "kept the old config as $keep"
fi
cat "$new" >"$config"  # into the file itself, which may be a link into someone's dotfiles
if $update; then did="updated the lines in"; else did="added the lines to"; fi
say "$did $config. To see them, run in a terminal: $reload"
