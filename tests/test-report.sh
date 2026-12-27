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

merge_is() { "$root/skills/coh-settings/settings.sh" --project app set Merge "$1" >/dev/null; }

each_topic_is_one_row_under_the_stage_names() {
  merge_is me
  topic w1 feat/x working; topic w2 fix/y "done"
  github open fix/y 12 "fix: y" "$(checks SUCCESS)"
  github merged feat/old 11 "feat: old"
  report 113 22
  has "2 open · 1 recently merged"
  equals "$(grep -c "work    PR      CI      review  merged" <<<"$out")" 1
  equals "$(row feat-x)" "▌ ▸ feat-x        working      ◉━━━━━━━○───────○───────○───────○  0m"
  equals "$(row fix-y)" "▌ ✓ fix-y         done         ●━━━━━━━●━━━━━━━●━━━━━━━◉───────○  0m  #12"
  in_order "work    PR" feat-x fix-y merged "#11" "feat: old"
}

ci_and_review_show_as_they_are() {
  topic w1 feat/a idle; topic w2 feat/b idle; topic w3 feat/c idle; topic w4 feat/d idle; topic w5 feat/e idle
  github open feat/a 1 a "$(checks FAILURE)"
  github open feat/b 2 b "$(checks "")"
  github open feat/c 3 c "$(checks SUCCESS | jq -c '.reviewDecision = "CHANGES_REQUESTED"')"
  github open feat/d 4 d
  github merged feat/e 5 e
  report 80 22
  [[ $(row feat-a) == *"●━●━✗─○─○  0m  #1" ]] || fail "$out"
  [[ $(row feat-b) == *"●━●━◉─○─○  0m  #2" ]] || fail "$out"
  [[ $(row feat-c) == *"●━●━●━✗─○  0m  #3" ]] || fail "$out"
  [[ $(row feat-d) == *"●━●─?─○─○  0m  #4" ]] || fail "$out"
  [[ $(row feat-e) == *"●━●━●━●━●  0m  #5" ]] || fail "$out"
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
  has "1 needs you"
  in_order feat-c "needs you" feat-b working feat-a idle
}

the_first_tabs_agent_leads_and_the_others_are_a_count() {
  worktree feat/x; workspace w1 "$path" feat-x
  in_tab w1 10 feat-x-docs blocked; in_tab w1 2 feat-x working; in_tab w1 3 feat-x-tests idle
  report 113 22
  # A worker that waits shows on its lead's row, without the lead's name in front.
  [[ $(row feat-x) == *"needs you "*"  0m  +2" ]] || fail "$out"
  has "worker docs waits for an answer"
  lacks feat-x-docs
}

only_this_repos_topics_are_listed() {
  not_topics blocked
  workspace w1 "$T/elsewhere" theirs idle "$T/code/other/.git"; in_tab w1 1 theirs blocked
  echo '{"workspace_id": "w2", "label": "plain"}' >>"$FAKE/workspaces"
  echo '{"workspace_id": "w1", "tab_id": "w1:t1", "number": 1}' >>"$FAKE/tabs"
  report 113 22
  has "0 open"; has "nothing open"
  lacks theirs; lacks plain; lacks "needs you"
}

topics_that_do_not_fit_are_counted() {
  local n
  for n in 1 2 3 4 5 6 7 8; do topic "w$n" "feat/t$n" idle; done
  topic w9 feat/busy working; topic w10 feat/stuck blocked
  report 100 22
  in_order feat-stuck feat-busy feat-t1 feat-t8
  lacks more
  report 100 9
  in_order "10 open" "work    PR" feat-stuck feat-busy feat-t1 "+5 more"
  equals "$(wc -l <<<"$out" | tr -d ' ')" 8
  report 100 3
  in_order "10 open" "+10 more, 1 waiting on you"
}

the_merged_list_goes_by_merge_time() {
  topic w1 feat/x idle
  github merged feat/x 3 "second life" '{"mergedAt": "2026-03-09T00:00:00Z"}'
  github merged feat/new 9 "opened last" '{"mergedAt": "2026-03-01T00:00:00Z"}'
  github merged feat/x 5 "first life" '{"mergedAt": "2026-02-01T00:00:00Z"}'
  report 113 22
  [[ $(row feat-x) == *"●━━━━━━━●  0m  #3" ]] || fail "$out"
  in_order merged "#3 " "#9 " "#5 "
  called "--search sort:updated-desc"
}

the_last_ten_merged_show_as_far_as_there_is_room() {
  topic w1 feat/x working
  local n
  for n in 10 11 12 13 14 15 16 17 18 19 20 21; do github merged "feat/m$n" "$n" "merge $n" "{\"mergedAt\": \"2026-03-${n}T00:00:00Z\"}"; done
  report 113 40
  in_order feat-x merged "#21 " "#12 "
  lacks "#11 "
  report 113 10
  in_order feat-x merged "#21 " "#19 "
  lacks "#18 "
}

reviews_for_the_user_come_after_blocked_and_before_working() {
  merge_is me
  topic w1 feat/a idle; topic w2 feat/b working; topic w3 feat/z idle; topic w4 feat/y blocked
  github open feat/z 1 z "$(checks SUCCESS)"
  git config branch.feat/z.coordReview you
  report 113 22
  in_order feat-y "needs you" feat-z "your review" feat-b working feat-a idle
  report 113 3
  has "+4 more, 2 waiting on you"
}

the_users_own_review_has_a_label() {
  merge_is me
  topic w1 feat/a idle; topic w2 feat/b idle; topic w3 feat/c "done"; topic w4 feat/d idle
  topic w5 feat/e working; topic w6 feat/f blocked; topic w7 feat/g idle; topic w8 feat/h idle
  local branch
  for branch in a c d e f g h; do git config "branch.feat/$branch.coordReview" you; done
  github open feat/a 1 a "$(checks SUCCESS)"
  github open feat/b 2 b "$(checks SUCCESS)"   # not marked as the user's
  github open feat/c 3 c "$(checks "")"        # checks still running
  github open feat/d 4 d "$(checks FAILURE)"
  github open feat/e 5 e "$(checks SUCCESS)"
  github open feat/f 6 f "$(checks SUCCESS)"
  github open feat/g 7 g "$(checks SUCCESS | jq -c '.reviewDecision = "APPROVED"')"
  report 113 40                                # feat/h has no pull request
  [[ $(row feat-a) == *" your review  ●"* && $(row feat-c) == *" your review  ●"* ]] || fail "$out"
  equals "$(grep -c "your review" <<<"$out")" 2
}

with_merge_you_every_open_pull_request_is_the_users() {
  topic w1 feat/a idle
  github open feat/a 1 a "$(checks SUCCESS)"
  report 113 22; has "your review"   # not set: you is the default
  merge_is you
  report 113 22; has "your review"
  merge_is me
  report 113 22; lacks "your review"; has idle
}

a_long_name_is_cut_and_the_rest_stays() {
  topic w1 feat/a-name-as-long-as-herdr-takes working
  github open feat/a-name-as-long-as-herdr-takes 12345 x "$(checks SUCCESS)"
  report 113 22
  in_order "feat-a-name-as-long-as-herd… " "◉━━━━━━━○  0m  #12345"
  report 60 22
  in_order "feat-a-name-as-lon… " "●━●━●━" "0m  #12345"
}

# log <folder> <session> <content>: what Claude last wrote there.
log() {
  local file="$HOME/.claude/projects/${1//[^a-zA-Z0-9]/-}/$2.jsonl"
  mkdir -p "$(dirname "$file")"
  jq -nc --argjson content "$3" '{type: "assistant", message: {content: $content}}' >>"$file"
}
# session <workspace> <session> [<title>]: gives the agent there a session and a title.
session() {
  jq -c --arg ws "$1" --arg id "$2" --arg title "${3:-}" --arg cwd "$path" 'if .workspace_id == $ws
    then . + {cwd: $cwd, agent_session: {value: $id}, terminal_title_stripped: $title} else . end' "$FAKE/agents" >"$T/agents"
  mv "$T/agents" "$FAKE/agents"
}

what_each_is_doing_goes_under_it() {
  topic w1 feat/a working; session w1 s1 $'Dark mode\033[31m in the settings'
  topic w2 feat/b blocked; session w2 s2 "Login"
  log "$path" s2 '[{"type":"tool_use","id":"t1","name":"Bash","input":{}}]'
  log "$path" s2 '[{"type":"tool_result","tool_use_id":"t1"}]'
  log "$path" s2 '[{"type":"tool_use","id":"t2","name":"AskUserQuestion","input":{"questions":[{"question":"Keep people signed in?"}]}}]'
  topic w3 feat/c blocked; session w3 s3
  log "$path" s3 '[{"type":"tool_use","id":"t1","name":"Bash","input":{"command":"a secret"}}]'
  topic w4 feat/d idle; session w4 s4 feat-d
  report 80 22
  in_order feat-b "asks: Keep people signed in?" feat-c "asks to use Bash" feat-a "Dark mode[31m in the settings" feat-d
  lacks secret; lacks "signed in for"
  equals "$(grep -c '^▌   ' <<<"$out")" 3
  report 30 22; has "asks: Keep people signed…"
  report 80 8     # no room for all of them: then none
  in_order feat-b feat-c feat-a feat-d
  equals "$(grep -c '^▌   ' <<<"$out" || true)" 0
}

the_colors_are_those_of_herdrs_theme() {
  passes python3 -I - "$root/dashboard" "$T/config.toml" <<'PY'
import os, sys
sys.path.insert(0, sys.argv[1]); sys.dont_write_bytecode = True
import dashboard as d
os.environ['HERDR_CONFIG_PATH'] = sys.argv[2]
def red(text):
    open(sys.argv[2], 'w').write(text)
    d.wear(d.theme.settings(d.theme.config_path()))
    return '%02x%02x%02x' % d.RED
print(red(''), red('[theme]\nname = "nord" # mine'), red('[theme]\nname = "Rose Pine"\n[theme.custom]\nred = "#123"'),
      red('[theme]\nname = "terminal"'), red('[theme]\nname = "new-one"\n[theme.custom]\nred = "reset"'),
      red('[theme]\nauto_switch = true\ndark_name = "dracula"'))
PY
  equals "$out" "f38ba8 bf616a 112233 ff5555 f38ba8 ff5555"
}

a_narrow_pane_is_cut_to_its_width() {
  topic w1 feat/x blocked
  github merged feat/old 11 "$(printf 'é%.0s' {1..200})"
  report 40 22
  in_order "needs you" feat-x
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

without_a_repository_its_agents_are_listed() {
  mkdir "$T/desk"; cd "$T/desk" || exit 1
  in_tab wD 1 desk-coord working; in_tab wD 2 trip-ideas blocked; in_tab wX 1 other working
  HERDR_WORKSPACE_ID=wD report 113 22 --no-repo
  in_order "1 open" trip-ideas "needs you"
  lacks desk-coord; lacks other; lacks merged; lacks "PR"
  not_called "gh "
}

once_writes_nothing() {
  topic w1 feat/x working
  report 113 22
  [[ ! -e $HOME/.claude/co-herdr ]] || fail "it wrote $(find "$HOME/.claude/co-herdr")"
}

minutes_are_kept_over_a_restart() {
  topic w1 feat/x idle
  local file="$HOME/.claude/co-herdr/state/app.report.json"
  passes live report "$file"
  jq 'map_values(. - 4500)' "$file" >"$T/earlier"; cp "$T/earlier" "$file"
  report 113 22
  [[ $(row feat-x) == *"idle "*"  1h 15m" ]] || fail "$out"
}

# A line that is erased before it's written again flickers: herdr can show what is in between.
a_redraw_never_shows_a_line_missing_or_cut() {
  passes python3 -I - "$root/dashboard" <<'PY'
import re, sys
sys.path.insert(0, sys.argv[1])
import dashboard as d
COLS, ROWS = 20, 6
def play(out, screen):
    """The screen after each piece of out, as a terminal of that size would have it."""
    row = col = 0
    for place, erase, other, text in re.findall(r'\033\[(\d+);1H|\033\[([JK])|(\033\[[0-9;?]*[a-zA-Z])|([^\033])', out):
        if place:
            row, col = int(place) - 1, 0
        elif text:
            screen[row][col] = text
            col += 1
        elif erase:
            at = min(col, COLS - 1)  # after a full line the cursor stays on the last column
            screen[row][at:] = ' ' * (COLS - at)
            if erase == 'J':
                screen[row + 1:] = [[' '] * COLS for _ in screen[row + 1:]]
        yield screen
def text(lines):
    return [list(''.join(part[0] for part in line).ljust(COLS)[:COLS]) for line in lines] + [[' '] * COLS] * (ROWS - len(lines))
def frame(*lines):
    return [[d.s(line, (1, 2, 3))] if line else [] for line in lines]
frames = [frame('a title', '', 'tokens 10', 'x' * 20), frame('a title', '', 'tokens 9', 'y' * 20),
          frame('a title', 'z' * 25, 'tokens 9'), frame('a longer title', 'z', '', '', 'w', 'last')]
for old in frames:
    for new in frames:
        out = d.changes(new, old, COLS, ROWS)
        if old == new:
            assert out == '', repr(out)
            continue
        assert out.startswith('\033[?2026h') and out.endswith('\033[?2026l') and out.count('\033[?2026') == 2, repr(out)
        before, after, screen = text(old), text(new), text(old)
        for screen in play(out, [list(line) for line in before]):
            for r in range(ROWS):  # each character is the old one or the new one, never a gap
                assert all(c in (a, b) for c, a, b in zip(screen[r], before[r], after[r])), (old, new, screen[r])
        assert screen == after, (old, new, screen)
        same = [r + 1 for r in range(min(len(old), len(new))) if old[r] == new[r]]
        assert not any(f'\033[{r};1H' in out for r in same), 'an unchanged line was written again'
        # After a new size anything can be there.
        for screen in play(d.changes(new, None, COLS, ROWS), [['#'] * COLS for _ in range(ROWS)]):
            pass
        assert screen == after, (new, screen)
PY
}

the_screen_is_never_cleared() {
  topic w1 feat/x working
  passes live report
  has $'\033[?2026h'; lacks $'\033[2J'
}

it_gives_the_terminal_back() {
  topic w1 feat/x working
  passes live report
  [[ $out == $'\033[?1049h\033[?25l'* ]] || fail "it didn't take the screen"
  [[ $out == *$'\033[?25h\033[?1049l' ]] || fail "it didn't give the screen back"
}

check each_topic_is_one_row_under_the_stage_names
check ci_and_review_show_as_they_are
check a_forks_branch_of_the_same_name_is_not_the_topics
check blocked_topics_come_first_then_working_ones
check the_first_tabs_agent_leads_and_the_others_are_a_count
check only_this_repos_topics_are_listed
check topics_that_do_not_fit_are_counted
check the_merged_list_goes_by_merge_time
check the_last_ten_merged_show_as_far_as_there_is_room
check reviews_for_the_user_come_after_blocked_and_before_working
check the_users_own_review_has_a_label
check with_merge_you_every_open_pull_request_is_the_users
check a_long_name_is_cut_and_the_rest_stays
check what_each_is_doing_goes_under_it
check the_colors_are_those_of_herdrs_theme
check a_narrow_pane_is_cut_to_its_width
check titles_cannot_send_escape_codes
check github_out_of_reach_still_shows_the_topics
check without_a_repository_its_agents_are_listed
check once_writes_nothing
check minutes_are_kept_over_a_restart
check a_redraw_never_shows_a_line_missing_or_cut
check the_screen_is_never_cleared
check it_gives_the_terminal_back
finish
