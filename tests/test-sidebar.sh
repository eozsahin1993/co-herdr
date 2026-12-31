#!/usr/bin/env bash
# dashboard/sidebar.sh, and that the report sends what its lines show
# shellcheck disable=SC2016  # the $names in single quotes are herdr's, not the shell's
# shellcheck source=tests/lib.sh
source "$(dirname "$0")/lib.sh"
# shellcheck source=tests/screen.sh
source "$(dirname "$0")/screen.sh"

# What it adds, updates and takes out, in which config, is in Rust tests in dashboard/src/herdr_config/tests/sidebar.rs.

config() { config="$HOME/.config/herdr/config.toml"; mkdir -p "$(dirname "$config")"; printf '%s' "$1" >"$config"; }
sidebar() { passes "$root/dashboard/sidebar.sh" "$@"; }

# With the real diff, and a herdr that is really asked about the new config.
the_script_shows_adds_updates_and_takes_out() {
  local old='  [{ token = "$need", fg = "#f7768e", rules = [{ contains = "review", fg = "#e0af68" }] }],'
  config $'onboarding = false\n'
  sidebar; has "Nothing is changed yet"; equals "$(cat "$config")" "onboarding = false"
  sidebar --write; has "added the lines"
  cmp -s "$config" "$FAKE/checked" || fail "herdr checked something else"
  OLD=$old awk '/token = "state_text"/ { print ENVIRON["OLD"]; next } { print }' "$config" >"$T/old"; cp "$T/old" "$config"
  sidebar --update --dry-run
  has "This would change in it:"; has "< $old"; has '> '; has "To change it, run in a terminal: heel sidebar --write"
  sidebar --update; has "updated the lines in"
  equals "$(diff "$T/old" "$config" | grep '^[<>]' | cut -c 1-24)" $'<   [{ token = "$need", \n>   [{ token = "state_te'
  sidebar --remove; equals "$(cat "$config")" "onboarding = false"
  echo "unknown sidebar token" >"$FAKE/config-problem"
  exits 1 "$root/dashboard/sidebar.sh" --write; has "unknown sidebar token"
  exits 2 "$root/dashboard/sidebar.sh" --update more
  HERDR_CONFIG_PATH="$T/other.toml" exits 1 "$root/dashboard/sidebar.sh" --write; has "$T/other.toml"
  # A name alone is in the folder that it runs in.
  rm "$FAKE/config-problem"; mkdir "$T/here"; cd "$T/here" || fail "no folder"; echo "onboarding = false" >config.toml
  export HERDR_CONFIG_PATH=config.toml
  sidebar --write; has "added the lines"; equals "$(ls)" $'config.toml\nconfig.toml.before-heel'
  sidebar --remove; equals "$(cat config.toml)" "onboarding = false"
}

the_command_passes_it_on() {
  exits 1 "$root/bin/heel" sidebar
  has "run Heel's install.sh again"
  mkdir -p "$HOME/.config/heel"; ln -s "$root/dashboard" "$HOME/.config/heel/dashboard"
  config $'onboarding = false\n'
  passes "$root/bin/heel" sidebar --write
  has "added the lines"
}

# --- What the report sends ---

# With the lines that sidebar.sh writes, and over a real socket. All that it sends, and when, is in Rust tests in
# dashboard/src/report/tests/sidebar.rs.
what_the_report_sends_is_what_our_lines_show() {
  herdr_socket; animations_are off
  config $'onboarding = false\n'; sidebar --write
  topic w1 feat/a working; topic w2 feat/b blocked
  passes "$pane" report --once
  [[ ! -e $FAKE/told ]] || fail "--once sent: $(cat "$FAKE/told")"
  passes clicks wrote 1 '"pane_id":"w1:p1"' "$FAKE/told" wrote 1 '"pane_id":"w2:p1"' "$FAKE/told" term
  sent() { jq -c --arg pane "$1" '.params | select(.pane_id == $pane) | [.tokens, .state_labels]' "$FAKE/told" | sort -u; }
  equals "$(sent w1:p1)" '[{"first":null,"working":"working","stuck":null,"project":"app"},null]'
  equals "$(sent w2:p1)" '[{"first":"1","working":null,"stuck":null,"project":"app"},{"blocked":"waits on you"}]'
  # The agents list changes only with our lines in the config.
  equals "$(jq -c 'select(.method == "agent.view.set") | [.params.label, .params.filter.filters[0].filter.value, [.params.filter.filters[1].filters[].field], .params.sort[0].field.token, .params.sort[1]]' "$FAKE/told")" '["active","worker",[{"token":"first"},{"token":"working"},"status"],"first",{"field":"attention","order":"desc"}]'
}

check the_script_shows_adds_updates_and_takes_out
check the_command_passes_it_on
check what_the_report_sends_is_what_our_lines_show
finish
