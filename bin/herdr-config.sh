# shellcheck shell=bash
# Sourced by what changes herdr's config, which is the user's: dashboard/sidebar.sh, key.sh and uninstall.sh.
herdr_config=${HERDR_CONFIG_PATH:-${XDG_CONFIG_HOME:-$HOME/.config}/herdr/config.toml}

# short <path>: with ~ for the home folder.
short() { case $1 in "$HOME"/*) printf '~%s' "${1#"$HOME"}" ;; *) printf '%s' "$1" ;; esac; }
# can_change_config: whether it can be written, and the old one kept beside it. Not one that a tool for dotfiles
# wrote, such as Nix. If not, says what can't, in $why.
can_change_config() {
  why=""
  if [[ ! -e $herdr_config ]]; then return 0; fi
  if [[ ! -f $herdr_config || ! -r $herdr_config ]]; then why="can't read $herdr_config"
  elif [[ ! -w $herdr_config ]]; then why="$herdr_config is read-only"
  elif [[ ! -w $(dirname "$herdr_config") ]]; then why="the folder of $herdr_config is read-only"; fi
  [[ -z $why ]]
}
# herdr_takes <file>: whether herdr accepts it as its config. If not, what it says is in $why.
herdr_takes() { why=$(HERDR_CONFIG_PATH="$1" herdr config check 2>&1); }
# with_lines <lines> <file>: writes the config with these at its end there.
with_lines() {
  if [[ -s $herdr_config ]]; then
    cat "$herdr_config"
    [[ -z $(tail -c 1 "$herdr_config") ]] || echo
    echo
  fi >"$2"
  printf '%s\n' "$1" >>"$2"
}
# without_lines <lines> <file>: writes the config without these there, and without the empty line that came with them.
# Only where all of them are as they were written: any other line stays. And so do ours, where the user added a setting right
# below them: without ours, that would be in the table above.
without_lines() {
  LINES_OF_OURS=$1 awk '
    BEGIN { n = split(ENVIRON["LINES_OF_OURS"], ours, "\n") }
    { line[NR] = $0 }
    END {
      for (i = 1; i <= NR; i++) {
        same = 1
        for (j = 1; j <= n && same; j++) same = (line[i + j - 1] == ours[j])
        for (k = i + n; same && k <= NR && line[k] ~ /^[ \t]*(#.*)?$/; k++) ;
        if (same && k <= NR && line[k] !~ /^[ \t]*\[/) same = 0
        if (!same) { out[++m] = line[i]; continue }
        i += n - 1
        if (m && out[m] == "") m--
      }
      for (i = 1; i <= m; i++) print out[i]
    }' "$herdr_config" >"$2"
}
# change_config <file>: gives herdr's config that content. The old one is kept, as $kept, or nothing if there was none.
change_config() {
  kept=""
  mkdir -p "$(dirname "$herdr_config")" || return 1
  if [[ -e $herdr_config ]]; then
    kept="$herdr_config.before-co-herdr"
    [[ ! -e $kept && ! -L $kept ]] || kept="$kept.$(date +%Y%m%d-%H%M%S)"  # never overwrite an earlier one
    cp -p "$herdr_config" "$kept" || return 1
  fi
  cat "$1" >"$herdr_config"  # into the file itself, which may be a link into someone's dotfiles
}
# in_each_herdr <argument>...: that command in every herdr that runs, as there can be more sessions than one. In the install
# of a plugin, herdr doesn't say which one that is in.
in_each_herdr() {
  local name
  herdr "$@" 2>/dev/null || true
  while IFS= read -r name; do
    env -u HERDR_SOCKET_PATH -u HERDR_SESSION herdr --session "$name" "$@" 2>/dev/null || true
  done < <(herdr session list --json 2>/dev/null | jq -r '.. | objects | select(.running == true) | .name // empty' 2>/dev/null)
}
reload_config() { in_each_herdr server reload-config >/dev/null; }
