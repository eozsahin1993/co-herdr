#!/usr/bin/env bash
# Show each topic's stage in herdr's own sidebar: the lines herdr's config needs for it.
# The report sends the stages while it runs, and herdr shows them only with these lines.
#
#   sidebar.sh            shows what would be added, and changes nothing
#   sidebar.sh --write    adds it, and keeps the old config as <name>.before-herdr-coord
#
# A config with a [ui] or [ui.sidebar.spaces] table of its own is never changed: it
# says what to add by hand.
set -euo pipefail

say() { echo "sidebar: $*"; }
die() { say "$*" >&2; exit 1; }

write=false
case $#:${1:-} in
  0:) ;;
  1:--write) write=true ;;
  *) echo "usage: sidebar.sh [--write]" >&2; exit 2 ;;
esac
command -v herdr >/dev/null || die "herdr isn't installed"
config=${HERDR_CONFIG_PATH:-${XDG_CONFIG_HOME:-$HOME/.config}/herdr/config.toml}

# dashboard.py writes the $stage these rules look at.
lines=$(cat <<'TOML'
# herdr-coord: each topic's stage, before its name. It shows while the coordinator's report runs.
[ui.sidebar.spaces]
rows = [
  ["state_icon", { token = "$stage", fg = "#6496ff", rules = [
    { starts_with = "!", fg = "#ff5555", bold = true },
    { contains = "YOUR REVIEW", fg = "#ffc850", bold = true },
    { contains = "✗", fg = "#ff5555" },
    { starts_with = "✓", fg = "#5adc82" },
    { contains = "●─●─●─◉", fg = "#f56ebe" },
  ] }, "workspace"],
  ["branch", "git_status"],
]

# Wide enough for the stages and the name on one line.
[ui]
sidebar_width = 46
sidebar_max_width = 60
TOML
)
reload="herdr server reload-config"
by_hand() {
  printf 'To have the stages, put this in %s by hand, in the tables you have:\n\n%s\n\nThen run: %s\n' "$config" "$lines" "$reload"
}

[[ ! -e $config || ( -f $config && -r $config ) ]] || die "can't read $config"
if [[ -e $config ]]; then
  # shellcheck disable=SC2016  # $stage is herdr's, not the shell's
  if grep -v '^[[:space:]]*#' "$config" | grep -F '$stage' >/dev/null; then
    say "$config already shows \$stage: nothing to do"
    exit 0
  fi
  if sed "s/[[:space:]\"']//g" "$config" | grep -E '^\[ui(\.sidebar(\.spaces)?)?\]|^ui[.=]' >/dev/null; then
    say "$config has [ui] or sidebar settings of its own, so it stays as it is."
    by_hand
    exit 0
  fi
fi

# herdr itself says whether it takes the new config, before anything is changed.
tmp=$(mktemp -d) && [[ -n $tmp ]] || die "mktemp -d gave no folder"
trap 'rm -rf "$tmp"' EXIT
new="$tmp/config.toml"
if [[ -s $config ]]; then
  cat "$config" >"$new"
  [[ -z $(tail -c 1 "$config") ]] || echo >>"$new"
  echo >>"$new"
fi
printf '%s\n' "$lines" >>"$new"
if ! problem=$(HERDR_CONFIG_PATH="$new" herdr config check 2>&1); then
  say "herdr doesn't accept $config with the new lines, so it stays as it is. It says:"
  printf '%s\n\n' "$problem"
  by_hand
  exit 1
fi

if ! $write; then
  say "this would go at the end of $config:"
  printf '\n%s\n\nNothing is changed yet. To add it, run in a terminal: coordinator sidebar --write\n' "$lines"
  exit 0
fi
mkdir -p "$(dirname "$config")"
if [[ -e $config ]]; then
  keep="$config.before-herdr-coord"
  [[ ! -e $keep && ! -L $keep ]] || keep="$keep.$(date +%Y%m%d-%H%M%S)"  # never overwrite an earlier one
  cp -p "$config" "$keep"
  say "kept the old config as $keep"
fi
cat "$new" >"$config"  # into the file itself, which may be a link into someone's dotfiles
say "added the stages to $config. To see them, run in a terminal: $reload"
