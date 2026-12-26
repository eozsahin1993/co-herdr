#!/usr/bin/env bash
# dashboard/pane.sh report
# shellcheck source=tests/lib.sh
source "$(dirname "$0")/lib.sh"
# shellcheck source=tests/screen.sh
source "$(dirname "$0")/screen.sh"

# report <columns> <rows> [<flag>]: one frame, without colors.
report() { COLUMNS=$1 LINES=$2 passes "$pane" report --once ${3:+"$3"}; }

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

the_stages_fit_the_width() {
  topic w1 feat/x working
  github open feat/x 12345 x
  local width
  for width in 72 80 100 140; do
    report "$width" 22
    in_order "PR #12345" "CI unknown" "○ merged"
  done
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
  report 113 22
  [[ ! -e $HOME/.claude/herdr-coord ]] || fail "it wrote $(find "$HOME/.claude/herdr-coord")"
}

minutes_are_kept_over_a_restart() {
  topic w1 feat/x idle
  passes live report
  local file="$HOME/.claude/herdr-coord/state/app.report.json"
  jq 'map_values(. - 4500)' "$file" >"$T/earlier"; cp "$T/earlier" "$file"
  report 113 22
  [[ $(row feat-x) == *"IDLE   1h 15m" ]] || fail "$out"
}

it_gives_the_terminal_back() {
  topic w1 feat/x working
  passes live report
  [[ $out == $'\033[?1049h\033[?25l'* ]] || fail "it didn't take the screen"
  [[ $out == *$'\033[?25h\033[?1049l' ]] || fail "it didn't give the screen back"
}

check each_topic_has_its_status_and_stages
check ci_and_review_show_as_they_are
check a_forks_branch_of_the_same_name_is_not_the_topics
check blocked_topics_come_first_then_working_ones
check the_first_tabs_agent_leads_and_the_others_are_a_count
check only_this_repos_topics_are_listed
check many_topics_get_a_line_each_and_none_vanishes
check the_stages_fit_the_width
check a_narrow_pane_is_cut_to_its_width
check titles_cannot_send_escape_codes
check github_out_of_reach_still_shows_the_topics
check without_a_repository_its_workers_are_listed
check once_writes_nothing
check minutes_are_kept_over_a_restart
check it_gives_the_terminal_back
finish
