# shellcheck shell=bash
# shellcheck source-path=SCRIPTDIR
# Sourced: the program for skills/heel-settings/settings.sh, in $settings_program. It's the panes' one (binary.sh) under a name
# of its own, a link, with a checksum of only the sources that know the settings. So after a change of the panes alone the
# program from before still reads the settings, until the new one is there. One with other rules for them is never used: all
# that decides what a setting is has to be in those sources: src/settings/ without the three files that are only about the
# table in a terminal, and agents/, which knows the models of each agent, without what is only about its logs, its theme, its
# conversations and how it starts. How main.rs is called for them never changes.
settings_dir=$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)
# shellcheck source=dashboard/sources.sh
source "$settings_dir/sources.sh"
settings_key=$(
  cd "$settings_dir" && LC_ALL=C && rust_in src/settings && set -- || exit 1
  others=" src/settings/data/saving.rs src/settings/logic/table.rs src/settings/view/pane.rs "
  others+="../agents/claude-logs.rs ../agents/claude-meets.rs ../agents/claude-starts.rs ../agents/claude-talks.rs "
  others+="../agents/claude-theme.rs "
  for one in "${rust[@]}" ../agents/*.rs; do [[ $others == *" $one "* ]] || set -- "$@" "$one"; done
  cat "$@" | git hash-object --stdin
) || settings_key=""
settings_program="$settings_dir/bin/settings-${settings_key:0:12}"

# link_settings: once $program is there. At once, as others may start it meanwhile.
link_settings() {
  local new="$settings_program.$$"
  [[ -n $settings_key ]] || return 1
  { ln -s "${program##*/}" "$new" && mv -f "$new" "$settings_program"; } 2>/dev/null || { rm -f "$new" 2>/dev/null; return 1; }
}

# settings_ready: whether it's there. Gets nothing.
settings_ready() {
  [[ ! -x $settings_program ]] || return 0
  # shellcheck source=dashboard/binary.sh
  source "$settings_dir/binary.sh"
  [[ -n $program_key && -x $program ]] || return 1
  link_settings || settings_program=$program  # a clone that this user can't write to
}
