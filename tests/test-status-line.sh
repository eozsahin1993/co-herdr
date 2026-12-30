#!/usr/bin/env bash
# dashboard/status-line.sh, as Claude Code and the user's shell have to do with it. Which limits count, which line is the user's own and
# what the setting says is in dashboard/src/status_line/tests/.
# shellcheck source=tests/lib.sh
source "$(dirname "$0")/lib.sh"

limits() { cat "$HOME/.config/heel/state/limits.json" 2>/dev/null; }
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

the_users_own_line_gets_the_input_and_shows() {
  # shellcheck disable=SC2016  # the status line's own shell expands it
  status_line "$HOME/.claude/settings.json" '{"type":"command","command":"cat >\"$HOME/got\"; printf \"\\033[32mmine\\033[0m\\ntwo\""}'
  line "$(five 12 2000000000)"
  equals "$out" $'\033[32mmine\033[0m\ntwo'
  equals "$(cat "$HOME/got")" "$(cat "$T/input")"
  equals "$(saved)" "$(five 12 2000000000)"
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

# TMPDIR stays as it was when the session began, and people clear such folders.
the_users_own_line_shows_without_a_temporary_folder() {
  status_line "$HOME/.claude/settings.json" '{"type":"command","command":"cat"}'
  TMPDIR="$T/no/such" passes "$root/dashboard/status-line.sh" <<<'{"a": 1}'
  equals "$out" '{"a": 1}'
}

# For a session in no project, and for one that is started without saying where.
the_folder_it_runs_in_counts_if_none_is_told() {
  status_line "$HOME/.claude/settings.json" '{"type":"command","command":"echo user"}'
  status_line "$T/here/.claude/settings.json" '{"type":"command","command":"echo here","padding":3}'
  cd "$T/here" || return
  passes "$root/dashboard/status-line.sh" <<<'{}'
  equals "$out" here
  passes "$root/dashboard/status-line.sh" --settings
  equals "$(jq .statusLine.padding <<<"$out")" 3
}

# Every open session writes it, whenever it likes.
many_at_once_leave_a_whole_file() {
  local i all=()
  for i in {1..12}; do
    "$root/dashboard/status-line.sh" <<<"{\"rate_limits\": $(five "$i" 2000000000)}" & all+=("$!")
  done
  for i in "${all[@]}"; do wait "$i" || fail "one of them failed"; done
  [[ $(saved) =~ ^'{"five_hour":{"used_percentage":'[0-9]+',"resets_at":2000000000}}'$ ]] || fail "$(limits)"
  equals "$(ls "$HOME/.config/heel/state")" limits.json
}

a_failing_line_still_fails() {
  status_line "$HOME/.claude/settings.json" '{"type":"command","command":"exit 3"}'
  echo '{}' >"$T/input"
  exits 3 "$root/dashboard/status-line.sh" <"$T/input"
}

this_script_as_the_users_own_does_not_loop() {
  status_line "$HOME/.claude/settings.json" "{\"type\":\"command\",\"command\":\"'$root/dashboard/status-line.sh'\"}"
  line "$(five 12 2000000000)"
  equals "$out" ""
}

# The shell Claude Code runs it in takes the command apart.
a_folder_with_a_space_or_outside_home_works() {
  local place command
  for place in "$HOME/my config" "$T/else where" "$HOME/conf"; do
    mkdir -p "$place/heel"; ln -s "$root/dashboard" "$place/heel/dashboard"
    command=$(XDG_CONFIG_HOME=$place "$root/dashboard/status-line.sh" --settings "$T" | jq -r .statusLine.command)
    XDG_CONFIG_HOME=$place /bin/sh -c "$command" <<<'{"rate_limits": {"five_hour": {"used_percentage": 5, "resets_at": 9999999999}}}' || fail "it doesn't run: $command"
    grep -q 9999999999 "$place/heel/state/limits.json" || fail "the limits went elsewhere: $command"
  done
}

# As after a `git pull` that changed the program. A session that starts then would go without its status line for as long as it's open.
without_the_program_there_is_no_line_until_it_is_fetched() {
  local clone="$T/clone/dashboard"
  mkdir -p "$clone"; cp "$root"/dashboard/{status-line,binary,sources}.sh "$clone/"; cp -R "$root/dashboard/src" "$root/dashboard/"Cargo.* "$clone/"
  cp -R "$root/agents" "$root/bin" "$T/clone/"
  status_line "$HOME/.claude/settings.json" '{"type":"command","command":"echo mine"}'
  printf '#!/bin/sh\ntouch "%s/fetched"\n' "$T" >"$clone/fetch.sh"; chmod +x "$clone/fetch.sh"
  passes "$clone/status-line.sh" <<<'{}'
  equals "$out" ""
  for _ in {1..100}; do [[ ! -e $T/fetched ]] || break; sleep 0.05; done
  [[ -e $T/fetched ]] || fail "it isn't fetched for the next time"
  passes "$clone/status-line.sh" --settings "$repo"
  equals "$out" "{\"statusLine\":{\"type\":\"command\",\"command\":\"'$HOME/.config/heel/dashboard/status-line.sh'\"}}"
}

check without_the_program_there_is_no_line_until_it_is_fetched
check a_folder_with_a_space_or_outside_home_works
check the_users_own_line_gets_the_input_and_shows
check a_line_that_reads_none_of_its_input_shows_too
check the_users_own_line_shows_without_a_temporary_folder
check the_folder_it_runs_in_counts_if_none_is_told
check many_at_once_leave_a_whole_file
check a_failing_line_still_fails
check this_script_as_the_users_own_does_not_loop
finish
