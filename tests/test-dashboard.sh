#!/usr/bin/env bash
# dashboard/pane.sh and dashboard.py: the report and the usage.
# shellcheck source=tests/lib.sh
source "$(dirname "$0")/lib.sh"

pane="$root/dashboard/pane.sh"
# report <columns> <rows> [<flag>], usage <columns> <rows> [<flag>]: one frame, without colors.
report() { COLUMNS=$1 LINES=$2 passes "$pane" report --once ${3:+"$3"}; }
usage() { COLUMNS=$1 LINES=$2 passes "$pane" usage --once ${3:+"$3"}; }
# row <text>: the first line of the output with it.
row() { grep -F -m1 -- "$1" <<<"$out"; }
# in_order <text>...: the output has them in this order.
in_order() {
  local rest=$out text
  for text in "$@"; do
    [[ $rest == *"$text"* ]] || fail "not there, or out of order: $text" "output: $out"
    rest=${rest#*"$text"}
  done
}

# --- The report ---

# in_tab <workspace> <tab number> <name> <status>: an agent in that tab.
in_tab() {
  jq -nc --arg ws "$1" --argjson n "$2" '{workspace_id: $ws, tab_id: "\($ws):t\($n)", number: $n}' >>"$FAKE/tabs"
  jq -nc --arg ws "$1" --arg n "$2" --arg name "$3" --arg status "$4" \
    '{workspace_id: $ws, tab_id: "\($ws):t\($n)", pane_id: "\($ws):p\($n)", name: $name, agent_status: $status, state_change_seq: 1}' >>"$FAKE/agents"
}
# topic <workspace> <branch> <status>
topic() { worktree "$2"; workspace "$1" "$path" "${2//\//-}"; in_tab "$1" 1 "${2//\//-}" "$3"; }
# github <open|merged> <branch> <number> <title> [<more fields>]
github() {
  local more=${5:-}
  jq -nc --arg state "$1" --arg branch "$2" --argjson number "$3" --arg title "$4" --argjson more "${more:-"{}"}" \
    '{state: $state, branch: $branch, headRefName: $branch, number: $number, title: $title} + $more' >>"$FAKE/pulls"
}
checks() { echo "{\"statusCheckRollup\":[{\"conclusion\":\"SUCCESS\"},{\"conclusion\":\"$1\"}]}"; }

each_topic_has_its_status_and_stages() {
  topic w1 feat/x working; topic w2 fix/y "done"
  github open fix/y 12 "fix: y" "$(checks SUCCESS)"
  github merged feat/old 11 "feat: old"
  report 113 22
  has "2 open · 1 recently merged"
  [[ $(row feat-x) == *"WORKING   0m" ]] || fail "$out"
  [[ $(row fix-y) == *"DONE   0m" ]] || fail "$out"
  in_order feat-x "◉ work" "○ PR" "○ CI" "○ review" "○ merged" \
    fix-y "● work" "● PR #12" "● CI" "◉ review" "○ merged" merged "#11" "feat: old"
}

ci_and_review_show_as_they_are() {
  topic w1 feat/a idle; topic w2 feat/b idle; topic w3 feat/c idle; topic w4 feat/d idle; topic w5 feat/e idle
  github open feat/a 1 a "$(checks FAILURE)"
  github open feat/b 2 b "$(checks "")"
  github open feat/c 3 c "$(checks SUCCESS | jq -c '.reviewDecision = "CHANGES_REQUESTED"')"
  github open feat/d 4 d
  github merged feat/e 5 e
  report 113 40
  in_order "PR #1 " "✗ CI failed" "○ review" "PR #2 " "◉ CI" "○ review" "PR #3 " "● CI" "✗ review" \
    "PR #4 " "○ CI unknown" "PR #5 " "● CI" "● review" "● merged"
}

a_forks_branch_of_the_same_name_is_not_the_topics() {
  topic w1 feat/x working
  github open feat/x 9 theirs '{"isCrossRepository": true}'
  report 113 22
  lacks "#9"
}

blocked_topics_come_first_then_working_ones() {
  topic w1 feat/a idle; topic w2 feat/b working; topic w3 feat/c blocked
  report 113 22
  has "1 NEEDS YOU"
  in_order feat-c "NEEDS YOU" feat-b WORKING feat-a IDLE
}

the_first_tabs_agent_leads_and_the_others_are_a_count() {
  worktree feat/x; workspace w1 "$path" feat-x
  in_tab w1 10 feat-x-docs blocked; in_tab w1 2 feat-x working; in_tab w1 3 feat-x-tests idle
  report 113 22
  [[ $(row feat-x) == *"WORKING   0m  +2 helpers" ]] || fail "$out"
  lacks feat-x-docs
}

only_this_repos_topics_are_listed() {
  not_workers blocked
  workspace w1 "$T/elsewhere" theirs idle "$T/code/other/.git"; in_tab w1 1 theirs blocked
  echo '{"workspace_id": "w2", "label": "plain"}' >>"$FAKE/workspaces"
  echo '{"workspace_id": "w1", "tab_id": "w1:t1", "number": 1}' >>"$FAKE/tabs"
  report 113 22
  has "0 open"; has "nothing open"
  lacks theirs; lacks plain; lacks "NEEDS YOU"
}

many_topics_get_a_line_each_and_none_vanishes() {
  local n
  for n in 1 2 3 4 5 6 7 8; do topic "w$n" "feat/t$n" idle; done
  topic w9 feat/busy working; topic w10 feat/stuck blocked
  github open feat/busy 7 busy "$(checks SUCCESS)"
  report 100 22
  in_order feat-stuck feat-busy "●─●─●─◉─○" "#7" feat-t1 feat-t8
  lacks more
  report 100 8
  in_order "10 open" feat-stuck feat-busy feat-t1 "+5 more"
  equals "$(wc -l <<<"$out" | tr -d ' ')" 7
  report 100 3
  in_order "10 open" "+10 more, 1 waiting on you"
}

a_narrow_pane_is_cut_to_its_width() {
  topic w1 feat/x blocked
  github merged feat/old 11 "$(printf 'é%.0s' {1..200})"
  report 40 22
  in_order "NEEDS YOU" feat-x
  python3 -I -c 'import sys; sys.exit(max(len(l.rstrip("\n")) for l in open(sys.argv[1], encoding="utf-8")) > 40)' <(echo "$out") || fail "too wide: $out"
}

titles_cannot_send_escape_codes() {
  github merged feat/old 11 $'red \033[31m title'
  report 113 22
  has "red [31m title"
}

github_out_of_reach_still_shows_the_topics() {
  topic w1 feat/x working
  touch "$FAKE/gh-down"
  report 113 22
  has "gh can't read GitHub"; has feat-x
}

without_a_repository_its_workers_are_listed() {
  mkdir "$T/desk"; cd "$T/desk" || exit 1
  in_tab wD 1 desk-coord working; in_tab wD 2 trip-ideas blocked; in_tab wX 1 other working
  HERDR_WORKSPACE_ID=wD report 113 22 --no-repo
  in_order "1 open" trip-ideas "NEEDS YOU"
  lacks desk-coord; lacks other; lacks merged; lacks "PR"
  not_called "gh "
}

once_writes_nothing() {
  topic w1 feat/x working
  report 113 22; usage 113 22
  [[ ! -e $HOME/.claude/herdr-coord ]] || fail "it wrote $(find "$HOME/.claude/herdr-coord")"
}

# The real loop, in a terminal of its own, ended after three seconds by a signal.
live() {
  python3 -I - "$pane" "$@" <<'PY'
import fcntl, os, pty, select, signal, struct, sys, termios, time
pid, tty = pty.fork()
if not pid:
    os.execv(sys.argv[1], sys.argv[1:])
fcntl.ioctl(tty, termios.TIOCSWINSZ, struct.pack('HHHH', 22, 113, 0, 0))
end, out, sent = time.time() + 3, b'', False
while True:
    if select.select([tty], [], [], 0.1)[0]:
        try:
            data = os.read(tty, 65536)
        except OSError:
            break
        if not data:
            break
        out += data
    if time.time() > end and not sent:
        os.kill(pid, signal.SIGTERM); sent = True
sys.stdout.buffer.write(out)
sys.exit(os.waitstatus_to_exitcode(os.waitpid(pid, 0)[1]) if hasattr(os, 'waitstatus_to_exitcode') else 0)
PY
}

the_live_panes_give_the_terminal_back() {
  topic w1 feat/x working
  local screen
  for screen in report usage; do
    passes live "$screen"
    [[ $out == $'\033[?1049h\033[?25l'* ]] || fail "$screen didn't take the screen"
    [[ $out == *$'\033[?25h\033[?1049l' ]] || fail "$screen didn't give the screen back"
  done
}

minutes_are_kept_over_a_restart() {
  topic w1 feat/x idle
  passes live report
  local file="$HOME/.claude/herdr-coord/state/app.report.json"
  jq 'map_values(. - 4500)' "$file" >"$T/earlier"; cp "$T/earlier" "$file"
  report 113 22
  [[ $(row feat-x) == *"IDLE   1h 15m" ]] || fail "$out"
}

# --- The usage ---

# limits <minutes since> <rate_limits>
limits() {
  mkdir -p "$HOME/.claude/herdr-coord/state"
  jq -nc --argjson ago "$1" --argjson limits "$2" '{at: (now - $ago * 60), rate_limits: $limits}' >"$HOME/.claude/herdr-coord/state/limits.json"
}
in_minutes() { echo $(( $(/bin/date +%s) + $1 * 60 + 30 )); }

both_limits_show_with_their_age_and_reset() {
  limits 4 "{\"five_hour\":{\"used_percentage\":42.4,\"resets_at\":$(in_minutes 130)},\"seven_day\":{\"used_percentage\":91,\"resets_at\":$(in_minutes 3000)}}"
  usage 113 22
  in_order "updated 4m ago" "5 hours" "42%" "resets in 2h 10m" week "91%" "resets in 2d 2h"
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
  log="$HOME/.claude/projects/$(sed 's/[^a-zA-Z0-9]/-/g' <<<"$1")/${2:-s1}.jsonl"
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
  tokens feat-x 3.0M; tokens fix-y 500
  in_order feat-x fix-y
  lacks secret
}

a_message_logged_in_parts_counts_once() {
  logs "$(trees app)/feat-x"
  reply m1 0 1000 0 10; reply m1 0 1000 0 500; reply m1 0 1000 0 2000
  logs "$(trees app)/feat-x" resumed
  reply m1 0 1000 0 2000
  usage 113 22
  tokens feat-x 3k
}

subagents_count_for_their_topic() {
  logs "$(trees app)/feat-x"
  reply m1 0 1000 0 0
  mkdir -p "${log%.jsonl}/subagents"
  log="${log%.jsonl}/subagents/agent-1.jsonl"
  reply m2 0 4000 0 0
  usage 113 22
  tokens feat-x 5k
}

other_days_and_broken_lines_do_not_count() {
  logs "$(trees app)/feat-x"
  reply m1 0 9000 0 0 2020-01-01T00:00:00.000Z
  { echo '{"type": "assistant", "usage"'; echo '["usage"]'; echo '{"type":"assistant","message":{"usage":null}}'; } >>"$log"
  reply m2 0 1000 0 0
  printf '{"type":"assistant","usage' >>"$log"
  usage 113 22
  tokens feat-x 1k
}

a_project_named_app_does_not_count_app_two() {
  logs "$(trees app)/feat-x"; reply m1 0 1000 0 0
  logs "$(trees app-two)/feat-x"; reply m2 0 2000 0 0
  # Claude Code gives these two one log folder: only the logs tell them apart.
  logs "$(trees app-two)/x" theirs; reply m3 0 4000 0 0
  logs "$(trees app)/two-x" ours; reply m4 0 8000 0 0
  logs "$repo"; reply m5 0 16000 0 0
  usage 113 22
  tokens feat-x 1k; tokens two-x 8k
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

only_what_was_added_is_read() {
  logs "$(trees app)/feat-x"; reply m1 0 1000 0 0
  passes python3 -I - "$root/dashboard/dashboard.py" "$(trees app)" "$log" <<'PY'
import importlib.util, json, sys
spec = importlib.util.spec_from_file_location('dashboard', sys.argv[1])
sys.dont_write_bytecode = True
d = importlib.util.module_from_spec(spec); spec.loader.exec_module(d)
tokens, log = d.Tokens(sys.argv[2], True), sys.argv[3]
tokens.look()
line = open(log, encoding='utf-8').read().splitlines()[-1].replace('m1', 'm2') + '\n'
parsed, real = [], json.loads
d.json.loads = lambda text: parsed.append(text) or real(text)
def add(text):
    with open(log, 'a', encoding='utf-8') as f: f.write(text)
    tokens.look()
add(line[:40]); add(line[40:]); tokens.look()
print(len(parsed), tokens.totals[0][2])
PY
  equals "$out" "1 2000"
}

a_small_pane_keeps_the_limits_and_adds_up_the_rest() {
  local n
  limits 1 "{\"five_hour\":{\"used_percentage\":42,\"resets_at\":$(in_minutes 130)},\"seven_day\":{\"used_percentage\":91,\"resets_at\":$(in_minutes 3000)}}"
  for n in 1 2 3 4 5 6 7 8 9; do logs "$(trees app)/feat-t$n"; reply "m$n" 0 "${n}000" 0 0; done
  usage 100 13
  in_order "42%" "91%" "tokens today" feat-t9 feat-t8 feat-t7 feat-t6 "5 others" "15k" active
  equals "$(wc -l <<<"$out" | tr -d ' ')" 12
  usage 100 7
  in_order "42%" "91%" "tokens today 45k"
  usage 100 4
  in_order "42%" "91%"
}

# --- Its tools ---

a_missing_python_is_named() {
  mkdir "$T/bin"
  printf '#!/bin/sh\nexit 1\n' >"$T/bin/python3"; chmod +x "$T/bin/python3"
  PATH="$T/bin:$PATH" exits 1 "$pane" usage
  has "The usage pane can't run without: python3"
}

wrong_calls_print_the_usage() {
  exits 2 "$pane"
  exits 2 "$pane" graph
  exits 1 "$pane" report --nonsense
  has "usage: dashboard.py"
}

check each_topic_has_its_status_and_stages
check ci_and_review_show_as_they_are
check a_forks_branch_of_the_same_name_is_not_the_topics
check blocked_topics_come_first_then_working_ones
check the_first_tabs_agent_leads_and_the_others_are_a_count
check only_this_repos_topics_are_listed
check many_topics_get_a_line_each_and_none_vanishes
check a_narrow_pane_is_cut_to_its_width
check titles_cannot_send_escape_codes
check github_out_of_reach_still_shows_the_topics
check without_a_repository_its_workers_are_listed
check once_writes_nothing
check the_live_panes_give_the_terminal_back
check minutes_are_kept_over_a_restart
check both_limits_show_with_their_age_and_reset
check an_absent_limit_is_said_not_shown_as_zero
check a_limit_past_its_reset_has_no_number
check without_any_numbers_it_says_when_they_come
check todays_tokens_are_counted_per_topic
check a_message_logged_in_parts_counts_once
check subagents_count_for_their_topic
check other_days_and_broken_lines_do_not_count
check a_project_named_app_does_not_count_app_two
check without_a_repository_the_folder_itself_counts
check only_what_was_added_is_read
check a_small_pane_keeps_the_limits_and_adds_up_the_rest
check a_missing_python_is_named
check wrong_calls_print_the_usage
finish
