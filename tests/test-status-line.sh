#!/usr/bin/env bash
# dashboard/status-line.sh
# shellcheck source=tests/lib.sh
source "$(dirname "$0")/lib.sh"

limits() { cat "$HOME/.config/co-herdr/state/limits.json" 2>/dev/null; }
saved() { limits | jq -c .rate_limits; }
# line <rate_limits, or nothing>: the status line, run as Claude Code does.
line() {
  jq -nc --arg dir "$repo" --argjson limits "${1:-null}" \
    '{cwd: $dir, workspace: {project_dir: $dir}} + if $limits then {rate_limits: $limits} else {} end' >"$T/input"
  passes "$root/dashboard/status-line.sh" <"$T/input"
}
five() { echo "{\"five_hour\":{\"used_percentage\":$1,\"resets_at\":$2}}"; }
# status_line <settings file> <statusLine as JSON>
status_line() { mkdir -p "$(dirname "$1")"; echo "{\"statusLine\": $2}" >"$1"; }

both_limits_are_saved_with_the_time() {
  local both='{"five_hour":{"used_percentage":12.5,"resets_at":2000000000},"seven_day":{"used_percentage":40,"resets_at":2000500000}}'
  line "$both"
  equals "$out" ""
  equals "$(saved)" "$both"
  (( $(date +%s) - $(limits | jq .at) < 60 )) || fail "wrong time: $(limits)"
  equals "$(ls "$HOME/.config/co-herdr/state")" limits.json
}

one_limit_alone_is_saved_without_the_other() {
  line "$(five 12 2000000000)"
  equals "$(saved)" "$(five 12 2000000000)"
  line '{"seven_day":{"used_percentage":3,"resets_at":2000500000},"five_hour":{}}'
  equals "$(saved)" '{"seven_day":{"used_percentage":3,"resets_at":2000500000}}'
}

no_limits_save_nothing_and_keep_the_last() {
  line
  equals "$(limits)" ""
  line "$(five 12 2000000000)"
  line
  line '{}'
  equals "$(saved)" "$(five 12 2000000000)"
}

nothing_else_of_the_input_is_saved() {
  line '{"five_hour":{"used_percentage":1,"resets_at":2000000000,"more":"x"},"spend_limit":{"used_percentage":9}}'
  equals "$(saved)" "$(five 1 2000000000)"
}

old_numbers_of_an_idle_session_do_not_replace_newer_ones() {
  line "$(five 50 2000000000)"
  line "$(five 30 2000000000)"
  equals "$(saved)" "$(five 50 2000000000)"
  line "$(five 90 1999980000)"
  equals "$(saved)" "$(five 50 2000000000)"
  line "$(five 2 2000018000)"
  equals "$(saved)" "$(five 2 2000018000)"
}

after_an_hour_lower_numbers_count() {
  line "$(five 50 2000000000)"
  local file="$HOME/.config/co-herdr/state/limits.json"
  jq -c '.at -= 3700' "$file" >"$T/older"; cp "$T/older" "$file"
  line "$(five 30 2000000000)"
  equals "$(saved)" "$(five 30 2000000000)"
}

a_broken_file_is_replaced() {
  mkdir -p "$HOME/.config/co-herdr/state"
  echo '{"at": 1' >"$HOME/.config/co-herdr/state/limits.json"
  line "$(five 30 2000000000)"
  equals "$(saved)" "$(five 30 2000000000)"
}

the_users_own_line_gets_the_input_and_shows() {
  # shellcheck disable=SC2016  # the status line's own shell expands it
  status_line "$HOME/.claude/settings.json" '{"type":"command","command":"cat >\"$HOME/got\"; printf \"\\033[32mmine\\033[0m\\ntwo\""}'
  line "$(five 12 2000000000)"
  equals "$out" $'\033[32mmine\033[0m\ntwo'
  equals "$(cat "$HOME/got")" "$(cat "$T/input")"
  equals "$(saved)" "$(five 12 2000000000)"
}

the_users_own_line_shows_without_limits_too() {
  status_line "$HOME/.claude/settings.json" '{"type":"command","command":"echo mine"}'
  line
  equals "$out" mine
}

# The input is larger than a pipe holds, so writing it to one that nobody reads
# always fails.
a_line_that_reads_none_of_its_input_shows_too() {
  jq -nc --arg dir "$repo" '{cwd: $dir, more: ("x" * 1000000)}' >"$T/input"
  status_line "$HOME/.claude/settings.json" '{"type":"command","command":"echo mine"}'
  passes "$root/dashboard/status-line.sh" <"$T/input"
  equals "$out" mine
  status_line "$HOME/.claude/settings.json" '{"type":"command","command":"echo mine; exit 3"}'
  exits 3 "$root/dashboard/status-line.sh" <"$T/input"
  equals "$out" mine
}

a_failing_line_still_fails() {
  status_line "$HOME/.claude/settings.json" '{"type":"command","command":"exit 3"}'
  echo '{}' >"$T/input"
  exits 3 "$root/dashboard/status-line.sh" <"$T/input"
}

the_projects_line_comes_before_the_users() {
  status_line "$HOME/.claude/settings.json" '{"type":"command","command":"echo user"}'
  status_line "$repo/.claude/settings.json" '{"type":"command","command":"echo shared"}'
  line; equals "$out" shared
  status_line "$repo/.claude/settings.local.json" '{"type":"command","command":"echo local"}'
  line; equals "$out" "local"
}

this_script_as_the_users_own_does_not_loop() {
  status_line "$HOME/.claude/settings.json" "{\"type\":\"command\",\"command\":\"'$root/dashboard/status-line.sh'\"}"
  line "$(five 12 2000000000)"
  equals "$out" ""
}

the_settings_keep_the_users_other_fields() {
  local command='"command":"~/.config/co-herdr/dashboard/status-line.sh"'
  passes "$root/dashboard/status-line.sh" --settings "$repo"
  equals "$out" "{\"statusLine\":{\"type\":\"command\",$command}}"
  status_line "$HOME/.claude/settings.json" '{"type":"command","command":"echo mine","padding":2}'
  passes "$root/dashboard/status-line.sh" --settings "$repo"
  equals "$out" "{\"statusLine\":{\"type\":\"command\",$command,\"padding\":2}}"
}

# The shell Claude Code runs it in takes the command apart.
a_folder_with_a_space_or_outside_home_works() {
  local place command
  for place in "$HOME/my config" "$T/else where" "$HOME/conf"; do
    mkdir -p "$place/co-herdr"; ln -s "$root/dashboard" "$place/co-herdr/dashboard"
    command=$(XDG_CONFIG_HOME=$place "$root/dashboard/status-line.sh" --settings "$T" | jq -r .statusLine.command)
    XDG_CONFIG_HOME=$place /bin/sh -c "$command" <<<'{"rate_limits": {"five_hour": {"used_percentage": 5, "resets_at": 9999999999}}}' || fail "it doesn't run: $command"
    grep -q 9999999999 "$place/co-herdr/state/limits.json" || fail "the limits went elsewhere: $command"
  done
}

check a_folder_with_a_space_or_outside_home_works
check both_limits_are_saved_with_the_time
check one_limit_alone_is_saved_without_the_other
check no_limits_save_nothing_and_keep_the_last
check nothing_else_of_the_input_is_saved
check old_numbers_of_an_idle_session_do_not_replace_newer_ones
check after_an_hour_lower_numbers_count
check a_broken_file_is_replaced
check the_users_own_line_gets_the_input_and_shows
check the_users_own_line_shows_without_limits_too
check a_line_that_reads_none_of_its_input_shows_too
check a_failing_line_still_fails
check the_projects_line_comes_before_the_users
check this_script_as_the_users_own_does_not_loop
check the_settings_keep_the_users_other_fields
finish
