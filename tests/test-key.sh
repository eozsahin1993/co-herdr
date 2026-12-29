#!/usr/bin/env bash
# heel key: the key in herdr's config that opens the coordinator. It only gets there after a yes.
# shellcheck source=tests/throwaway.sh
source "$(dirname "$0")/throwaway.sh"
# shellcheck source=tests/lib.sh
source "$(dirname "$0")/lib.sh"

heel="$root/bin/heel"
# config <text>: herdr's config, in the temp home of this check.
config() { export HERDR_CONFIG_PATH="$HOME/.config/herdr/config.toml"; config=$HERDR_CONFIG_PATH; mkdir -p "$(dirname "$config")"; printf '%s' "$1" >"$config"; }
untouched() { equals "$(cat "$config")" "$1"; equals "$(ls "$(dirname "$config")")" config.toml; }
ask() { python3 -I "$root/tests/terminal.py" "$@" -- "$heel" key --ask; }

without_a_flag_it_only_shows_it() {
  config $'onboarding = false\n'
  passes "$heel" key
  has "ctrl+b, then shift+c would open"; has 'command = "heel.open"'; has "Nothing is changed yet"; has "herdr plugin link"
  untouched "onboarding = false"
  echo heel >"$FAKE/plugins"; passes "$heel" key; lacks "herdr plugin link"
}

write_adds_it_once_and_remove_takes_it_out_again() {
  config $'onboarding = false\n\n[keys]\nprefix = "ctrl+a"'  # no newline at the end
  passes "$heel" key --write
  has "press ctrl+a, then shift+c"; has "kept the old one as $config.before-heel"
  equals "$(head -n 4 "$config")" $'onboarding = false\n\n[keys]\nprefix = "ctrl+a"'
  called "herdr server reload-config"; called "herdr --session default server reload-config"; not_called "--session old"
  passes "$heel" key --words; equals "$out" "ctrl+a, then shift+c"
  passes "$heel" key --write; has "There is a key for it already"
  equals "$(grep -c 'heel.open' "$config")" 1
  echo '# mine' >>"$config"
  passes "$heel" key --remove
  equals "$(cat "$config")" $'onboarding = false\n\n[keys]\nprefix = "ctrl+a"\n# mine'
  passes "$heel" key --remove; has "There is no key"
  exits 1 "$heel" key --words
}

a_key_that_does_something_else_is_left_alone() {
  config $'onboarding = false\n'
  echo 'prefix+shift+c: kept keys.new_tab, disabled keys.command[0].key' >"$FAKE/config-problem"
  exits 1 "$heel" key --write
  has "ctrl+b, then shift+c does something else in your herdr already, so nothing was changed"; has "with a key of your choice"
  untouched "onboarding = false"
  # The installer doesn't offer what can't work.
  passes ask; equals "$out" ""
}

# A setting right below our lines would end up in the table above them.
one_that_the_user_added_to_is_not_taken_out() {
  config $'onboarding = false\n'
  passes "$heel" key --write; rm "$config".*; printf '\nwidth = "50%%"\n' >>"$config"
  local before; before=$(cat "$config")
  exits 1 "$heel" key --remove; has "isn't as Heel wrote it"
  untouched "$before"
  # Another table there is fine.
  printf '%s\n\n[ui]\nx = 1\n' "${before%$'\n\n'*}" >"$config"
  passes "$heel" key --remove; equals "$(cat "$config")" $'onboarding = false\n\n[ui]\nx = 1'
}

one_that_the_user_changed_is_not_taken_out() {
  config $'[[keys.command]]\nkey = "prefix+o"\ntype = "plugin_action"\ncommand = "heel.open"\n'
  local before; before=$(cat "$config")
  passes "$heel" key --write; has "There is a key for it already"
  exits 1 "$heel" key --remove; has "isn't as Heel wrote it"
  untouched "$before"
}

# As they're written in the config, whatever is around them.
the_users_own_key_is_the_one_it_names() {
  local other=$'[[keys.command]]\nkey = "prefix+x"\ncommand = "lazygit"\n'
  config "${other}"$'[[keys.command]]\ncommand = \'heel.open\' # mine\nkey = \'ctrl+alt+c\'\r\n'"$other"
  passes "$heel" key --words; equals "$out" "ctrl+alt+c"
  config "[keys]"$'\nprefix = "ctrl+a"\n'"${other}"$'[[keys.command]]\nkey = "prefix+o"\ncommand = "heel.open"\n'
  passes "$heel" key --words; equals "$out" "ctrl+a, then o"
  # Where it can't tell, it names none.
  config $'[[keys.command]]\nkey = ["prefix+o", "f5"]\ncommand = "heel.open"\n'; exits 1 "$heel" key --words; equals "$out" ""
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

a_config_that_cant_be_written_is_said_so() {
  config $'onboarding = false\n'; chmod 444 "$config"
  [[ ! -w $config ]] || return 0  # root can always
  exits 1 "$heel" key --write; has "is read-only, so nothing was changed"
  untouched "onboarding = false"
}

wrong_calls_are_refused() {
  exits 2 "$heel" key --nonsense; exits 2 "$heel" key --write --remove
}

check without_a_flag_it_only_shows_it
check write_adds_it_once_and_remove_takes_it_out_again
check a_key_that_does_something_else_is_left_alone
check one_that_the_user_added_to_is_not_taken_out
check one_that_the_user_changed_is_not_taken_out
check the_users_own_key_is_the_one_it_names
check the_installer_asks_once
check a_config_that_cant_be_written_is_said_so
check wrong_calls_are_refused
finish
