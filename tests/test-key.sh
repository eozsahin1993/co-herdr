#!/usr/bin/env bash
# heel key: the key in herdr's config that opens the coordinator. It only gets there after a yes. What it does with which config is in
# Rust tests in dashboard/src/herdr_config/tests/key.rs.
# shellcheck source=tests/throwaway.sh
source "$(dirname "$0")/throwaway.sh"
# shellcheck source=tests/lib.sh
source "$(dirname "$0")/lib.sh"

heel="$root/bin/heel"
# config <text>: herdr's config, in the temp home of this check.
config() { export HERDR_CONFIG_PATH="$HOME/.config/herdr/config.toml"; config=$HERDR_CONFIG_PATH; mkdir -p "$(dirname "$config")"; printf '%s' "$1" >"$config"; }
untouched() { equals "$(cat "$config")" "$1"; equals "$(ls "$(dirname "$config")")" config.toml; }
ask() { python3 -I "$root/tests/terminal.py" "$@" -- "$heel" key --ask; }

the_command_adds_it_names_it_and_takes_it_out() {
  config $'onboarding = false\n\n[keys]\nprefix = "ctrl+a"'
  passes "$heel" key; has 'command = "heel.open"'; has "herdr plugin link $(printf %q "$root")"
  untouched $'onboarding = false\n\n[keys]\nprefix = "ctrl+a"'
  passes "$heel" key --write; has "press ctrl+a, then shift+c"
  cmp -s "$config" "$FAKE/checked" || fail "herdr checked something else"
  called "herdr server reload-config"; called "herdr --session default server reload-config"; not_called "--session old"
  passes "$heel" key --words; equals "$out" "ctrl+a, then shift+c"
  passes "$heel" key --remove; equals "$(cat "$config")" $'onboarding = false\n\n[keys]\nprefix = "ctrl+a"'
  exits 1 "$heel" key --words; equals "$out" ""
  exits 2 "$heel" key --nonsense; exits 2 "$heel" key --write --remove
}

the_installer_asks_once() {
  config $'onboarding = false\n'
  passes ask "[Y/n]" 'n\r'; has "No key. For one later: heel key --write"
  untouched "onboarding = false"
  passes ask; equals "$out" ""
  # What they ask for later counts again.
  passes "$heel" key --write; passes "$heel" key --remove
  passes ask "[Y/n]" '\r'
  equals "$(grep -c 'heel.open' "$config")" 1
}

# bin/uninstall.sh takes it out by itself, with the lines in bin/key.sh, until it has moved too.
the_uninstaller_takes_out_the_same() {
  local ours own any=0
  config ""; passes "$heel" key --write; ours=$(cat "$config")
  for own in "" "onboarding = false" "$ours" $'onboarding = false\n\n'"$ours"$'\n# mine' "$ours"$'\n\nwidth = "50%"\n' "$ours"$'\n\n[ui]\nx = 1\n' \
    $'[[keys.command]]\nkey = "prefix+o"\ncommand = "heel.open"\n' "$ours"$'\n[[keys.command]]\nkey = "prefix+o"\ncommand = "heel.open"\n'; do
    config "$own"; "$heel" key --remove >/dev/null 2>&1 || true; cp "$config" "$T/program"
    config "$own"
    (
      self=$heel
      # shellcheck source=bin/key.sh
      source "$root/bin/key.sh"
      remove_key "$T"
    ) || true
    cmp -s "$config" "$T/program" || fail "of $own: $(diff "$T/program" "$config")"
    printf '%s' "$own" | cmp -s - "$config" || any=$((any + 1))
  done
  equals "$any" 3
}

check the_command_adds_it_names_it_and_takes_it_out
check the_installer_asks_once
check the_uninstaller_takes_out_the_same
finish
