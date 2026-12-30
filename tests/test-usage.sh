#!/usr/bin/env bash
# dashboard/show.sh usage, and what it does without the tools it needs
# shellcheck source=tests/lib.sh
source "$(dirname "$0")/lib.sh"
# shellcheck source=tests/screen.sh
source "$(dirname "$0")/screen.sh"

# usage <columns> <rows> [<flag>]: one frame, without colors.
usage() { COLUMNS=$1 LINES=$2 passes "$pane" usage --once ${3:+"$3"}; }

# limits <minutes since> <rate_limits>
limits() {
  mkdir -p "$HOME/.config/heel/state"
  jq -nc --argjson ago "$1" --argjson limits "$2" '{at: (now - $ago * 60), rate_limits: $limits}' >"$HOME/.config/heel/state/limits.json"
}
in_minutes() { echo $(( $(/bin/date +%s) + $1 * 60 + 30 )); }

both_limits_show_with_their_age_and_reset() {
  limits 4 "{\"five_hour\":{\"used_percentage\":42.4,\"resets_at\":$(in_minutes 130)},\"seven_day\":{\"used_percentage\":91,\"resets_at\":$(in_minutes 3000)}}"
  usage 113 22
  in_order "updated 4m ago" "5 hours" "42%" "resets in 2h 10m" week "91%" "resets in 2d 2h"
}

each_limit_is_one_row() {
  limits 1 "{\"five_hour\":{\"used_percentage\":42,\"resets_at\":$(in_minutes 130)},\"seven_day\":{\"used_percentage\":91,\"resets_at\":$(in_minutes 3000)}}"
  usage 113 22
  [[ $(row "5 hours") == *"█  42%  resets in 2h 10m" && $(row week) == *"█  91%  resets in 2d 2h" ]] || fail "$out"
  equals "$(grep -cE "resets in|^ +█" <<<"$out")" 2
  usage 60 22
  [[ $(row "5 hours") == *"█  42%  resets in 2h 10m" ]] || fail "$out"
}

an_absent_limit_is_said_not_shown_as_zero() {
  limits 1 "{\"seven_day\":{\"used_percentage\":13,\"resets_at\":$(in_minutes 60)}}"
  usage 113 22
  in_order "5 hours" "not reported by Claude Code" week "13%"
  lacks " 0%"
}

a_limit_past_its_reset_has_no_number() {
  limits 90 "{\"five_hour\":{\"used_percentage\":80,\"resets_at\":$(in_minutes -30)}}"
  usage 113 22
  in_order "updated 1h 30m ago" "5 hours" "ago, and no new number since"
  lacks "80%"; lacks " 0%"
}

without_any_numbers_it_says_when_they_come() {
  usage 113 22
  has "waiting for the first numbers"; has "An API key has no plan limits"; has "none yet"
  lacks "%"
}

# logs <folder a session runs in> [<session>]: its log. The path is in $log.
logs() {
  log="$HOME/.claude/projects/${1//[^a-zA-Z0-9]/-}/${2:-s1}.jsonl"
  mkdir -p "$(dirname "$log")"
  jq -nc --arg cwd "$1" '{type: "user", cwd: $cwd, message: {content: "a secret plan"}}' >>"$log"
}
# reply <message id> <read again> <input> <cache written> <output> [<time>]: a line in $log.
reply() {
  jq -nc --arg id "$1" --argjson r "$2" --argjson i "$3" --argjson c "$4" --argjson o "$5" --arg at "${6:-$(/bin/date -u +%Y-%m-%dT%H:%M:%S.000Z)}" \
    '{type: "assistant", timestamp: $at, message: {id: $id, content: "a secret plan", usage:
      {cache_read_input_tokens: $r, input_tokens: $i, cache_creation_input_tokens: $c, output_tokens: $o}}}' >>"$log"
}
trees() { echo "$HOME/.herdr/worktrees/$1"; }
# tokens <topic> <count>
tokens() { [[ $(row "$1") == *" $2" ]] || fail "expected $1 at $2" "output: $out"; }

todays_tokens_are_counted_per_topic() {
  logs "$(trees app)/feat-x"
  reply m1 1000000 10 20000 5000
  reply m2 2000000 10 0 4980
  logs "$(trees app)/fix-y"
  reply m3 0 400 0 100
  usage 113 22
  tokens " x " 3.0M; tokens " y " 500
  in_order " x " " y "
  lacks secret
}

a_message_logged_in_parts_counts_once() {
  logs "$(trees app)/feat-x"
  reply m1 0 1000 0 10; reply m1 0 1000 0 500; reply m1 0 1000 0 2000
  logs "$(trees app)/feat-x" resumed
  reply m1 0 1000 0 2000
  usage 113 22
  tokens " x " 3k
}

subagents_count_for_their_topic() {
  logs "$(trees app)/feat-x"
  reply m1 0 1000 0 0
  mkdir -p "${log%.jsonl}/subagents"
  log="${log%.jsonl}/subagents/agent-1.jsonl"
  reply m2 0 4000 0 0
  usage 113 22
  tokens " x " 5k
}

other_days_and_broken_lines_do_not_count() {
  logs "$(trees app)/feat-x"
  reply m1 0 9000 0 0 2020-01-01T00:00:00.000Z
  { echo '{"type": "assistant", "usage"'; echo '["usage"]'; echo '{"type":"assistant","message":{"usage":null}}'; } >>"$log"
  reply m2 0 1000 0 0
  printf '{"type":"assistant","usage' >>"$log"
  usage 113 22
  tokens " x " 1k
}

a_project_named_app_does_not_count_app_two() {
  logs "$(trees app)/feat-x"; reply m1 0 1000 0 0
  logs "$(trees app-two)/feat-x"; reply m2 0 2000 0 0
  # Claude Code gives these two one log folder: only the logs tell them apart.
  logs "$(trees app-two)/x" theirs; reply m3 0 4000 0 0
  logs "$(trees app)/two-x" ours; reply m4 0 8000 0 0
  logs "$repo"; reply m5 0 16000 0 0
  usage 113 22
  tokens " x " 1k; tokens two-x 8k
  equals "$(grep -cE ' [0-9.]+[kM]$' <<<"$out")" 2
}

without_a_repository_the_folder_itself_counts() {
  mkdir "$T/desk" "$T/desk-two"; cd "$T/desk" || exit 1
  logs "$T/desk"; reply m1 0 1000 0 0
  logs "$T/desk-two"; reply m2 0 2000 0 0
  logs "$T/desk/two"; reply m3 0 4000 0 0
  usage 113 22 --no-repo
  tokens desk 1k
  equals "$(grep -cE ' [0-9.]+[kM]$' <<<"$out")" 1
}

a_small_pane_keeps_the_limits_and_adds_up_the_rest() {
  local n
  limits 1 "{\"five_hour\":{\"used_percentage\":42,\"resets_at\":$(in_minutes 130)},\"seven_day\":{\"used_percentage\":91,\"resets_at\":$(in_minutes 3000)}}"
  for n in 1 2 3 4 5 6 7 8 9; do logs "$(trees app)/feat-t$n"; reply "m$n" 0 "${n}000" 0 0; done
  usage 100 11
  in_order "42%" "91%" "tokens today" " t9 " " t8 " " t7 " " t6 " "5 others" "15k" active
  equals "$(wc -l <<<"$out" | tr -d ' ')" 10
  usage 100 5
  in_order "42%" "91%" "tokens today 45k"
  usage 100 4
  in_order "42%" "91%"
}

two_topics_of_one_name_keep_their_type() {
  logs "$(trees app)/feat-x"; reply m1 0 2000 0 0
  logs "$(trees app)/fix-x"; reply m2 0 1000 0 0
  logs "$(trees app)/web-coord"; reply m3 0 500 0 0
  usage 113 22
  tokens feat-x 2k; tokens fix-x 1k; tokens web-coord 500
}

herdrs_bar_has_the_limits_instead() {
  local config="$HOME/.config/herdr/config.toml"
  limits 1 "{\"five_hour\":{\"used_percentage\":37,\"resets_at\":$(in_minutes 149)},\"seven_day\":{\"used_percentage\":91,\"resets_at\":$(in_minutes 3000)}}"
  passes "$program" bar
  equals "$out" "🟢 5h ▰▰▰▰▱▱▱▱▱▱ 37% · 2h 29m left   🔴 week ▰▰▰▰▰▰▰▰▰▱ 91% · 2d 2h left"
  # A narrow window: short, so that the tabs keep their room.
  jq -nc '{pane_id: "p1", tab_id: "t1", rect: {x: 0, y: 0, width: 90, height: 40}}' >"$FAKE/panes"
  HERDR_ACTIVE_PANE_ID=p1 passes "$program" bar
  equals "$out" "🟢 37% 2h 29m   🔴 91% 2d 2h"
  mkdir -p "$(dirname "$config")"
  echo '# command = "~/.local/bin/heel bar"' >"$config"
  usage 113 22; has "Claude limits"
  echo 'tab_bar_right = [{ type = "command", command = "~/.local/bin/heel bar" }]' >"$config"
  usage 113 22; lacks "Claude limits"; lacks "37%"; has "tokens today"
  rm "$HOME/.config/heel/state/limits.json"
  usage 113 22; has "An API key has no plan limits"   # an empty bar can't say why
  passes "$program" bar
  equals "$out" ""
}

it_gives_the_terminal_back() {
  passes live usage
  [[ $out == $'\033[?1049h\033[?25l'* ]] || fail "it didn't take the screen"
  [[ $out == *$'\033[?25h\033[?1049l' ]] || fail "it didn't give the screen back"
}

a_missing_tool_is_named() {
  mkdir "$T/bin"
  local tool
  for tool in bash cat dirname git; do ln -s "$(command -v "$tool")" "$T/bin/$tool"; done
  PATH="$T/bin" exits 1 "$pane" report
  has "The report pane can't run without: herdr"
}

no_python_is_needed() {
  mkdir "$T/bin"
  printf '#!/bin/sh\necho "python3 $*" >>"%s"\nexit 1\n' "$FAKE/calls" >"$T/bin/python3"; chmod +x "$T/bin/python3"
  export PATH="$T/bin:$PATH"
  passes "$pane" usage --once
  passes "$pane" report --once
  passes "$root/dashboard/sidebar.sh"
  not_called python3
}

the_legend_fits_a_narrow_pane() {
  logs "$(trees app)/feat-x"; reply m1 0 1000 0 0
  usage 56 22; has "chat re-read (cheap)   █ new and written   ● active"
  usage 40 22; has "██ re-read  █ new  ● active"
}

a_hidden_pane_rests_and_catches_up_when_it_is_shown() {
  herdr_socket
  touch "$FAKE/hidden"
  limits 1 '{"five_hour":{"used_percentage":55}}'
  live usage "$T/done" >"$T/screen" & local screen=$!
  sleep 3; limits 1 '{"five_hour":{"used_percentage":66}}'   # nobody sees this one
  sleep 5; limits 1 '{"five_hour":{"used_percentage":77}}'; rm "$FAKE/hidden"
  sleep 3; touch "$T/done"; wait "$screen"
  out=$(cat "$T/screen")
  has "55%"; lacks "66%"; has "77%"
}

without_herdrs_events_the_pane_counts_as_shown() {
  echo '{"error":{"code":"invalid_request"}}' >"$FAKE/socket-says"; herdr_socket
  animations_are off   # or the number would still be on its way
  limits 1 '{"five_hour":{"used_percentage":55}}'
  passes live usage
  has "55%"
}

wrong_calls_print_the_usage() {
  exits 2 "$pane"
  exits 2 "$pane" graph
  has "usage: show.sh report|usage"
  exits 2 "$pane" report --nonsense
  has "report doesn't know --nonsense"
}

the_chat_gets_the_same_as_a_list() {
  limits 4 "{\"five_hour\":{\"used_percentage\":42.4,\"resets_at\":$(in_minutes 130)}}"
  logs "$HOME/.herdr/worktrees/app/feat-x"; reply m1 1000000 0 0 500000
  passes "$pane" usage --chat
  in_order "**Claude limits** · updated 4m ago" "- 5 hours: 42%, resets in 2h 10m" "- week: not reported by Claude Code" \
    "**Tokens today**" "- x: 1.5M"
  rm "$HOME/.config/heel/state/limits.json"
  passes "$pane" usage --chat
  in_order "no numbers yet" "An API key has no plan limits"
  lacks "%"
}

the_bars_grow_unless_animations_are_off() {
  limits 1 '{"five_hour":{"used_percentage":80}}'
  logs "$(trees app)/feat-x"; reply m1 0 1000 0 0
  passes live usage
  has " 14%"; has ○
  (( $(redraws) > 8 )) || fail "only $(redraws) redraws"
  animations_are off
  passes live usage
  has " 80%"; lacks " 14%"; lacks ○
  (( $(redraws) <= 4 )) || fail "$(redraws) redraws"
}

check the_bars_grow_unless_animations_are_off
check both_limits_show_with_their_age_and_reset
check each_limit_is_one_row
check an_absent_limit_is_said_not_shown_as_zero
check a_limit_past_its_reset_has_no_number
check without_any_numbers_it_says_when_they_come
check todays_tokens_are_counted_per_topic
check a_message_logged_in_parts_counts_once
check subagents_count_for_their_topic
check other_days_and_broken_lines_do_not_count
check a_project_named_app_does_not_count_app_two
check without_a_repository_the_folder_itself_counts
check a_small_pane_keeps_the_limits_and_adds_up_the_rest
check two_topics_of_one_name_keep_their_type
check herdrs_bar_has_the_limits_instead
check it_gives_the_terminal_back
check a_missing_tool_is_named
check no_python_is_needed
check the_legend_fits_a_narrow_pane
check a_hidden_pane_rests_and_catches_up_when_it_is_shown
check without_herdrs_events_the_pane_counts_as_shown
check wrong_calls_print_the_usage
check the_chat_gets_the_same_as_a_list
finish
