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
  equals "$(row fix-y)" "▌ ✓ fix-y         to check     ●━━━━━━━●━━━━━━━●━━━━━━━◉───────○  0m  #12"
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

# runs <commit> <status> <conclusion>...: workflow runs, older than those before.
runs() {
  local commit=$1 n; shift
  while [[ $# -gt 0 ]]; do
    # Each of a workflow of its own, and the newest has the highest number.
    n=$(cat "$T/runs" 2>/dev/null | wc -l | tr -d ' ')
    jq -nc --arg sha "$commit" --arg status "$1" --arg end "$2" --argjson n "$n" \
      '{headSha: $sha, status: $status, conclusion: $end, workflowName: "w\($n)", event: "pull_request", databaseId: (900 - $n)}' >>"$T/runs"
    shift 2
  done
  jq -s . "$T/runs" >"$FAKE/runs"
}
# workflow <text under on:>: the project has a workflow with that, on its default branch.
workflow() {
  mkdir -p .github/workflows; printf 'name: checks\non:\n%s\njobs:\n' "$1" >.github/workflows/checks.yml
  git add .github; git commit -qm "ci"; git push -q origin main
}
# unreadable <branch> <number>: a topic whose pull request's checks the token can't read.
unreadable() {
  topic "w$2" "feat/$1" idle
  github open "feat/$1" "$2" "$1" "{\"headRefOid\": \"sha-$1\"}"
  touch "$FAKE/no-checks"
}

without_the_checks_ci_is_what_the_workflow_runs_say() {
  unreadable a 1; unreadable b 2; unreadable c 3; unreadable d 4; unreadable e 5; unreadable f 6; unreadable g 7
  runs sha-a in_progress ""
  runs sha-b completed success completed skipped completed neutral
  runs sha-c completed failure
  runs sha-d completed success completed failure completed success
  runs sha-e completed success queued "" completed failure
  runs sha-g completed cancelled
  runs sha-old completed failure   # of no pull request
  report 80 22
  [[ $(row feat-a) == *"●━●━◉─○─○  0m  #1" ]] || fail "running" "$out"
  [[ $(row feat-b) == *"●━●━●━◉─○  0m  #2" ]] || fail "passed" "$out"
  [[ $(row feat-c) == *"●━●━✗─○─○  0m  #3" ]] || fail "failed" "$out"
  [[ $(row feat-d) == *"●━●━✗─○─○  0m  #4" ]] || fail "one of several failed" "$out"
  [[ $(row feat-e) == *"●━●━◉─○─○  0m  #5" ]] || fail "one of several still runs" "$out"
  [[ $(row feat-f) == *"●━●─○─○─○  0m  #6" ]] || fail "no runs" "$out"
  [[ $(row feat-g) == *"●━●━✗─○─○  0m  #7" ]] || fail "cancelled" "$out"
  equals "$(grep -c "^gh run list" "$FAKE/calls")" 1
  lacks "can't read GitHub"
}

# cancelled <run> <steps of a job>...: that run was cancelled, and its jobs got that far.
cancelled() {
  local run=$1; shift
  printf '%s\n' "$@" | jq -sc 'map({conclusion: "cancelled", steps: [range(.) | {name: "a step"}]})' >"$FAKE/jobs-$run"
}
# check_of <run> <conclusion>: a job of that run, as a check.
check_of() { jq -nc --arg run "$1" --arg end "$2" '{conclusion: $end, detailsUrl: "https://github.com/example/app/actions/runs/\($run)/job/7"}'; }
# checked <branch> <number> <check>...: a topic whose pull request has those, on the commit sha-a.
checked() {
  topic "w$2" "feat/$1" idle
  github open "feat/$1" "$2" "$1" "{\"headRefOid\": \"sha-a\", \"statusCheckRollup\": [$(IFS=,; echo "${*:3}")]}"
}

a_run_cancelled_before_it_began_did_not_fail_and_did_not_pass() {
  merge_is you
  cancelled 81 0 0; cancelled 82 0 3
  checked a 1 "$(check_of 81 CANCELLED)" "$(check_of 81 CANCELLED)" "$(check_of 80 SUCCESS)"
  checked b 2 "$(check_of 82 CANCELLED)"                            # it ran for three steps
  checked c 3 "$(check_of 81 CANCELLED)" "$(check_of 80 FAILURE)"
  checked d 4 "$(check_of 81 CANCELLED)" "$(check_of 80 "")"
  checked e 5 "$(check_of 89 CANCELLED)"                            # gh can't read its jobs
  checked f 6 '{"conclusion": "CANCELLED", "detailsUrl": "https://example.com/7"}'
  github open feat/elsewhere 7 elsewhere "{\"statusCheckRollup\": [$(check_of 99 CANCELLED)]}"
  report 80 22
  [[ $(row feat-a) == *"⊘ feat-a"*"CI not run   ●━●━⊘─○─○  0m  #1" ]] || fail "$out"
  [[ $(row feat-b) == *"CI failed    ●━●━✗─○─○  0m  #2" ]] || fail "$out"
  [[ $(row feat-c) == *"CI failed    ●━●━✗─○─○  0m  #3" ]] || fail "$out"
  [[ $(row feat-d) == *"CI running   ●━●━◉─○─○  0m  #4" ]] || fail "$out"
  [[ $(row feat-e) == *"CI failed    ●━●━✗─○─○  0m  #5" ]] || fail "$out"
  [[ $(row feat-f) == *"CI failed    ●━●━✗─○─○  0m  #6" ]] || fail "$out"
  # A call for each run, and none for a pull request without a worktree here.
  equals "$(grep "^gh run view" "$FAKE/calls" | sort)" $'gh run view 81 --json jobs\ngh run view 82 --json jobs\ngh run view 89 --json jobs'
  passes "$pane" report --chat
  has "- **feat-a**: CI not run · #1"$'\n'
  has "- **feat-b**: CI failed · #2"$'\n'
  # A worker that is at it is work too.
  in_tab w1 2 feat-a-ci working; in_tab w2 2 feat-b-ci working
  report 80 22
  [[ $(row feat-a) == *"▸ feat-a"*"working      ●━●━⊘━○─○  0m  #1  +1" ]] || fail "$out"
  [[ $(row feat-b) == *"▸ feat-b"*"fixing CI    ●━●━✗━○─○  0m  #2  +1" ]] || fail "$out"
}

a_cancelled_workflow_run_is_told_apart_without_the_checks_too() {
  unreadable a 1; unreadable b 2; unreadable c 3
  runs sha-a completed cancelled completed success; runs sha-b completed cancelled; runs sha-c completed cancelled in_progress ""
  jq -c '[.[] | if .headSha == "sha-a" then .databaseId = 81 elif .headSha == "sha-b" then .databaseId = 82 else .databaseId = 83 end]' "$FAKE/runs" >"$T/ids"
  mv "$T/ids" "$FAKE/runs"
  cancelled 81 0; cancelled 82 1
  report 80 22
  [[ $(row feat-a) == *"●━●━⊘─○─○  0m  #1" ]] || fail "$out"
  [[ $(row feat-b) == *"●━●━✗─○─○  0m  #2" ]] || fail "$out"
  [[ $(row feat-c) == *"●━●━◉─○─○  0m  #3" ]] || fail "$out"
  not_called "gh run view 83"
}

# replaced <run> <end> <run> <end>...: runs of one workflow, on the same event.
replaced() {
  local all=()
  while [[ $# -gt 0 ]]; do
    all+=("$(jq -nc --argjson id "$1" --arg end "$2" '{databaseId: $id, workflowName: "checks", event: "pull_request", status: (if $end == "" then "in_progress" else "completed" end), conclusion: $end}')"); shift 2
  done
  printf '%s\n' "${all[@]}" | jq -s 'map(.headSha = "sha-a")' >"$FAKE/runs"
}
named() { check_of "$1" "$2" | jq -c '.workflowName = "checks"'; }

only_the_last_run_of_a_workflow_counts() {
  replaced 90 SUCCESS 81 CANCELLED 80 FAILURE
  checked a 1 "$(named 80 FAILURE)" "$(named 90 SUCCESS)"
  checked b 2 "$(named 81 CANCELLED)" "$(named 90 SUCCESS)"
  checked c 3 "$(named 80 FAILURE)" "$(named 90 SUCCESS)" '{"conclusion": "FAILURE"}'   # one that isn't GitHub's own
  checked d 4 "$(named 80 FAILURE)" "$(named 80 SUCCESS)"                                # two jobs of the same run
  checked e 5 "$(named 90 SUCCESS)" "$(named 90 SUCCESS)"
  report 80 22
  [[ $(row feat-a) == *"●━●━●━◉─○  0m  #1" ]] || fail "$out"
  [[ $(row feat-b) == *"●━●━●━◉─○  0m  #2" ]] || fail "$out"
  [[ $(row feat-c) == *"●━●━✗─○─○  0m  #3" ]] || fail "$out"
  [[ $(row feat-d) == *"●━●━✗─○─○  0m  #4" ]] || fail "$out"
  [[ $(row feat-e) == *"●━●━●━◉─○  0m  #5" ]] || fail "$out"
  equals "$(grep -c "^gh run list" "$FAKE/calls")" 3   # for a, b and c
  not_called "gh run view"
  # Runs of the same workflow for another event count too, as they do for may-merge.sh. So 90 replaces none, and the
  # cancelled 81 is the last one of the others, though a has no check of it.
  jq -c '.[0].event = "push"' "$FAKE/runs" >"$T/other"; mv "$T/other" "$FAKE/runs"
  report 80 22
  [[ $(row feat-a) == *"●━●━✗─○─○  0m  #1" && $(row feat-b) == *"●━●━✗─○─○  0m  #2" ]] || fail "$out"
  # The last run may have no checks yet, or never get any. It counts all the same.
  replaced 95 "" 90 SUCCESS 80 FAILURE
  report 80 22; [[ $(row feat-a) == *"●━●━◉─○─○  0m  #1" ]] || fail "$out"
  replaced 95 FAILURE 90 SUCCESS 80 FAILURE
  report 80 22; [[ $(row feat-a) == *"●━●━✗─○─○  0m  #1" ]] || fail "$out"
  # Nor is it done once its first job has passed: the next one has a check only when it begins.
  replaced 90 "" 80 FAILURE
  report 80 22; [[ $(row feat-a) == *"CI running   ●━●━◉─○─○  0m  #1" ]] || fail "$out"
  # And if gh can't say, none is taken for replaced.
  touch "$FAKE/no-runs"
  report 80 22; [[ $(row feat-a) == *"●━●━✗─○─○  0m  #1" ]] || fail "$out"
}

# As when a new branch begins at the commit of another one, and its next push ends the run there.
another_branchs_run_of_the_same_commit_does_not_count() {
  replaced 95 CANCELLED 90 SUCCESS
  jq -c '.[0].headBranch = "feat/other" | .[1].headBranch = "feat/a" | map(.event = "push")' "$FAKE/runs" >"$T/other"; mv "$T/other" "$FAKE/runs"
  checked a 1 "$(named 95 CANCELLED)" "$(named 90 SUCCESS)"
  report 80 22; [[ $(row feat-a) == *"●━●━●━◉─○  0m  #1" ]] || fail "$out"
  # Also for a token that can't read checks.
  touch "$FAKE/no-checks"; workflow "  pull_request:"
  report 80 22; [[ $(row feat-a) == *"●━●━●━◉─○  0m  #1" ]] || fail "$out"
}

only_the_last_run_counts_without_the_checks_too() {
  workflow "  pull_request:"
  unreadable a 1
  replaced 90 SUCCESS 80 FAILURE
  report 80 22; [[ $(row feat-a) == *"●━●━●━◉─○  0m  #1" ]] || fail "$out"
  replaced 90 "" 80 FAILURE
  report 80 22; [[ $(row feat-a) == *"●━●━◉─○─○  0m  #1" ]] || fail "$out"
  replaced 90 FAILURE 80 SUCCESS
  report 80 22; [[ $(row feat-a) == *"●━●━✗─○─○  0m  #1" ]] || fail "$out"
}

without_the_runs_either_ci_is_unknown() {
  unreadable a 1; touch "$FAKE/no-runs"
  report 80 22   # nothing says that there's any
  [[ $(row feat-a) == *" ●━━━━━━━●━━━━━━━◉───────○  0m  #1" ]] || fail "$out"
  workflow "  pull_request:"
  report 80 22
  [[ $(row feat-a) == *"●━●─?─○─○  0m  #1" ]] || fail "$out"
  lacks "can't read GitHub"
}

runs_that_do_not_fit_in_one_list_are_asked_for_by_commit() {
  unreadable half 1; unreadable old 2; unreadable none 3; unreadable busy 4
  github open feat/elsewhere 5 elsewhere '{"headRefOid": "sha-elsewhere"}'   # no worktree: no topic
  # One made after the oldest run of the list: that one has all its runs.
  topic w6 feat/new idle
  local new n; new=$(GIT_COMMITTER_DATE="2026-03-02T00:00:00Z" git commit-tree -m new "HEAD^{tree}")
  github open feat/new 6 new "{\"headRefOid\": \"$new\"}"
  runs "$new" completed success
  runs sha-half completed success
  runs sha-busy in_progress ""
  for ((n = 0; n < 97; n++)); do echo '{"headSha": "sha-other", "status": "completed", "conclusion": "success"}'; done >>"$T/runs"
  runs sha-half completed failure   # past the end of the list, and others are between the two
  runs sha-old completed success
  jq -c '.[] | .createdAt = "2026-03-01T00:00:00Z"' "$FAKE/runs" >"$T/runs"; jq -s . "$T/runs" >"$FAKE/runs"
  report 80 22
  [[ $(row feat-half) == *"●━●━✗─○─○  0m  #1" ]] || fail "$out"
  [[ $(row feat-old) == *"●━●━●━◉─○  0m  #2" ]] || fail "$out"
  [[ $(row feat-none) == *"●━●─○─○─○  0m  #3" ]] || fail "$out"
  [[ $(row feat-busy) == *"●━●━◉─○─○  0m  #4" ]] || fail "$out"
  [[ $(row feat-new) == *"●━●━●━◉─○  0m  #6" ]] || fail "$out"
  equals "$(grep -c "^gh run list" "$FAKE/calls")" 4   # the list, half, old and none
  not_called "--commit sha-elsewhere"; not_called "--commit $new"
}

a_token_that_reads_checks_does_not_ask_for_runs() {
  topic w1 feat/a idle
  github open feat/a 1 a "$(checks SUCCESS)"
  runs sha-a completed failure
  report 80 22
  [[ $(row feat-a) == *"●━●━●━◉─○  0m  #1" ]] || fail "$out"
  not_called "gh run list"
  equals "$(grep -c "^gh " "$FAKE/calls")" 2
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
  git config branch.feat/z.coordReview you; passed feat/z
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
  github open feat/c 3 c "$(checks "")"        # not its turn yet: checks still run
  github open feat/d 4 d "$(checks FAILURE)"
  github open feat/e 5 e "$(checks SUCCESS)"
  github open feat/f 6 f "$(checks SUCCESS)"
  github open feat/g 7 g "$(checks SUCCESS | jq -c '.reviewDecision = "APPROVED"')"
  passed feat/a feat/b feat/c feat/d feat/e feat/f feat/g
  report 113 40                                # feat/h has no pull request
  [[ $(row feat-a) == *" your review  ●"* && $(row feat-c) == *" CI running   ●"* ]] || fail "$out"
  # feat/g is approved, so it's theirs to merge. The other green one is the coordinator's to merge.
  equals "$(grep "your review" <<<"$out" | awk '{print $3}' | paste -sd' ' -)" "feat-a feat-g"
  [[ $(row feat-b) == *" to merge     ●"* && $(row feat-h) == *" idle  "* ]] || fail "$out"
}

# Never only "idle" or "done", once there's a green pull request.
a_finished_topic_says_whose_turn_it_is() {
  local n
  merge_is you
  for n in 1 2 3 4 5 6; do topic "w$n" "feat/t$n" "done"; git -C "$path" commit -q --allow-empty -m one; github open "feat/t$n" "$n" t "$(checks SUCCESS)"; done
  passed feat/t1 feat/t2 feat/t3 feat/t4 feat/t5 feat/t6
  git config --unset branch.feat/t1.coordChecked                                       # not checked
  git -C "$T/worktrees/feat-t2" commit -q --allow-empty -m two                         # only an older commit is, and the last one is pushed
  jq -c --arg head "$(git rev-parse feat/t2)" 'if .number == 2 then .headRefOid = $head else . end' "$FAKE/pulls" >"$T/pulls"; mv "$T/pulls" "$FAKE/pulls"
  git config --unset branch.feat/t3.coordChecked; git config branch.feat/t3.coordSentBack "$(git rev-parse feat/t3)"
  git config branch.feat/t5.coordMergeWords "ship it"
  git config branch.feat/t6.coordHold true
  report 80 30
  for n in 1 2 3; do [[ $(row "feat-t$n") == "▌ ✓ feat-t$n       to check     ●"* ]] || fail "feat-t$n" "$out"; done
  [[ $(row feat-t5) == "▌ ✓ feat-t5       to merge     ●"* ]] || fail "$out"
  [[ $(row feat-t4) == *" your review  "* && $(row feat-t6) == *" on hold      "* ]] || fail "$out"
  in_order feat-t4 feat-t6 feat-t1 feat-t2 feat-t3 feat-t5
  has "no coordinator is running"
  # It runs in a worktree of the repo too.
  worktree app; workspace wC "$path" app-coord idle; in_tab wC 1 app-coord idle
  report 80 30; lacks "no coordinator is running"; lacks app-coord
  # Where it's the coordinator that merges, nothing is the user's.
  merge_is me; report 80 30; [[ $(row feat-t4) == *" to merge     "* ]] || fail "$out"
}

# What GitHub said before the push is about an older commit: no "your review" for one that nobody has looked at.
after_a_push_the_old_green_is_not_shown() {
  merge_is you; topic w1 feat/a "done"; commit "$path"; git -C "$path" push -q origin feat/a
  github open feat/a 1 a "$(checks SUCCESS)"; passed feat/a
  live report "$T/done" >"$T/screen" & local screen=$!
  sleep 4; commit "$path"; git -C "$path" push -q origin feat/a; sleep 11; touch "$T/done"; wait "$screen"
  out=$(cat "$T/screen"); in_order "your review" "CI running"
  # It asks at once, and not for ever: a pull request can be ahead of what was pushed from here.
  local asked; asked=$(grep -c "^gh pr list --state open" "$FAKE/calls")
  (( asked >= 2 && asked <= 7 )) || fail "GitHub was asked $asked times"
}

# reviewed <branch> [<commit>]: agents have reviewed that one, or its last.
reviewed() { git config "branch.$1.coordReviewed" "$(git rev-parse "${2:-$1}")"; }
# at_head <branch> <more fields>: with the branch's last commit.
at_head() { jq -c --arg head "$(git rev-parse "$1")" '.headRefOid = $head' <<<"${2:-"{}"}"; }

the_bar_has_the_steps_of_the_project() {
  merge_is me
  topic w1 feat/a working; topic w2 feat/b idle; topic w3 feat/c idle
  github open feat/b 2 b; github merged feat/c 3 c
  # Without CI, whether its pull requests can be read or not.
  sed -i.bak 's/"title"/"statusCheckRollup":[],"title"/' "$FAKE/pulls"
  report 113 22
  has "work    PR      review  merged"; lacks "CI"
  [[ $(row feat-a) == *" ◉━━━━━━━○───────○───────○  0m" ]] || fail "$out"
  [[ $(row feat-b) == *" ●━━━━━━━●━━━━━━━◉───────○  0m  #2" ]] || fail "$out"
  [[ $(row feat-c) == *" ●━━━━━━━●━━━━━━━●━━━━━━━●  0m  #3" ]] || fail "$out"
  passes "$pane" report --chat
  has "- **feat-b**: to check · #2"$'\n'; has "- **feat-a**: working · no pull request yet"; lacks "CI"
  # It gets a workflow for releases: still none. Then one for pull requests, and no run has begun.
  workflow $'  push:\n    tags: ["v*"]'
  report 113 22; has "work    PR      review  merged"
  workflow $'  pull_request:'
  report 113 22; has "work    PR      CI      review  merged"
  [[ $(row feat-b) == *" ●━━━━━━━●───────○───────○───────○  0m  #2" ]] || fail "$out"
  touch "$FAKE/gh-down"; git remote set-url origin https://github.com/example/app.git
  report 113 22; has "work    PR      CI      review  merged"; has "gh can't read GitHub"
}

ci_that_leaves_no_file_is_known_by_its_checks() {
  topic w1 feat/a working; topic w2 feat/b idle
  github open feat/b 2 b '{"statusCheckRollup": []}'
  report 70 22; [[ $(row feat-a) == *" ◉━○─○─○  0m" ]] || fail "$out"
  github merged feat/old 1 old "$(checks SUCCESS)"
  report 70 22; [[ $(row feat-a) == *" ◉━○─○─○─○  0m" ]] || fail "one merged before had some" "$out"
}

the_review_fills_for_the_last_commit_only() {
  merge_is you
  topic w1 feat/a idle; topic w2 feat/b idle; topic w3 feat/c idle; topic w4 feat/d idle; topic w5 feat/e working; topic w6 feat/f idle
  git -C "$T/worktrees/feat-b" commit -q --allow-empty -m one
  reviewed feat/a; reviewed feat/b feat/b~1; reviewed feat/d; reviewed feat/e; labelled w4
  github open feat/a 1 a "$(at_head feat/a "$(checks SUCCESS)")"
  github open feat/b 2 b "$(at_head feat/b "$(checks SUCCESS)")"     # one commit later
  github open feat/c 3 c "$(at_head feat/c "$(checks SUCCESS)")"
  github open feat/d 4 d "$(at_head feat/d "$(checks SUCCESS)")"     # and it's reviewed again
  github open feat/e 5 e "$(at_head feat/a "$(checks SUCCESS)")"
  github open feat/f 6 f "$(checks SUCCESS | jq -c '.reviewDecision = "APPROVED"')"
  git -C "$T/worktrees/feat-e" commit -q --allow-empty -m "not pushed"; reviewed feat/e
  local head; head=$(git rev-parse feat/c); passed feat/c   # the final check is a look at it too
  report 80 22
  [[ $(row feat-a) == *"to check     ●━●━●━●─○"* ]] || fail "$out"
  [[ $(row feat-b) == *"to check     ●━●━●━◉─○"* ]] || fail "$out"
  [[ $(row feat-c) == *"your review  ●━●━●━●─○"* ]] || fail "$out"
  [[ $(row feat-d) == *"reviewing    ●━●━●━◉━○"* ]] || fail "$out"
  [[ $(row feat-e) == *"working      ●━●━●━◉━○"* ]] || fail "$out"
  [[ $(row feat-f) == *"to check     ●━●━●━●─○"* ]] || fail "$out"
  passes "$pane" report --chat
  has "- **feat-a**: to check · #1 CI passed, reviewed"
  has "- **feat-b**: to check · #2 CI passed"$'\n'
  has "- **feat-c**: your review · #3 CI passed, reviewed"
  has "- **feat-f**: to check · #6 CI passed, approved"
  # Where the user wants no review by agents, only theirs is one.
  "$root/skills/coh-settings/settings.sh" --project app set Review none >/dev/null
  report 80 22; [[ $(row feat-c) == *"your review  ●━●━●━◉─○"* ]] || fail "$head" "$out"
}

the_bar_fills_from_left_to_right() {
  local n=0 end branch
  for end in "" FAILURE SUCCESS; do
    n=$((n + 1)); branch=feat/t$n; topic "w$n" "$branch" idle; reviewed "$branch"
    github open "$branch" "$n" t "$(at_head "$branch" "$(checks "$end")")"
  done
  topic w4 feat/t4 idle; reviewed feat/t4; github open feat/t4 4 t "$(at_head feat/t4 '{"statusCheckRollup": []}')"
  topic w5 feat/t5 idle; github open feat/t5 5 t "$(checks "" | jq -c '.reviewDecision = "APPROVED"')"
  topic w6 feat/t6 idle; github open feat/t6 6 t "$(checks "" | jq -c '.reviewDecision = "CHANGES_REQUESTED"')"
  topic w7 feat/t7 working; reviewed feat/t7
  report 80 22
  [[ $(row feat-t1) == *" ●━●━◉─○─○  "* ]] || fail "$out"
  [[ $(row feat-t2) == *" ●━●━✗─○─○  "* ]] || fail "$out"
  [[ $(row feat-t3) == *" ●━●━●━●─○  "* ]] || fail "$out"
  [[ $(row feat-t4) == *" ●━●─○─○─○  "* ]] || fail "$out"
  [[ $(row feat-t5) == *" ●━●━◉─○─○  "* ]] || fail "$out"
  [[ $(row feat-t6) == *" ●━●━◉─✗─○  "* ]] || fail "what went wrong still shows" "$out"
  [[ $(row feat-t7) == *" ◉━○─○─○─○  "* ]] || fail "$out"
  passes "$pane" report --chat
  has "- **feat-t1**: CI running · #1"$'\n'
}

without_github_git_says_how_far_it_is() {
  local each
  merge_is you; touch "$FAKE/not-github"
  for each in "1 working" "2 idle" "3 idle" "4 idle" "5 blocked" "6 idle" "7 idle" "8 idle"; do topic "w${each% *}" "feat/t${each% *}" "${each#* }"; done
  for each in 1 3 4 5 6 7; do git -C "$T/worktrees/feat-t$each" commit -q --allow-empty -m "feat: t$each"; done   # 2 and 8 have none
  git config branch.feat/t4.coordChecked "$(git rev-parse feat/t4)"; labelled w6
  git merge -q --no-ff -m "Merge branch 'feat/t7'" feat/t7
  git -C "$T/worktrees/feat-t8" merge -q --ff-only main     # it only follows, and has done nothing
  topic w9 feat/t9 idle; git -C "$T/worktrees/feat-t9" commit -q --allow-empty -m "a try"; git -C "$T/worktrees/feat-t9" reset -q --hard main
  report 113 30
  has "9 open · 1 recently merged · not on GitHub"; lacks "gh can't read"
  has "work    review  merged"
  [[ $(row feat-t1) == *"working      ◉━━━━━━━○───────○  0m" ]] || fail "$out"
  [[ $(row feat-t2) == *"idle         ◉───────○───────○  0m" ]] || fail "$out"
  [[ $(row feat-t3) == *"to check     ●━━━━━━━◉───────○  0m" ]] || fail "$out"
  [[ $(row feat-t4) == *"your review  ●━━━━━━━●───────○  0m" ]] || fail "$out"
  [[ $(row feat-t5) == *"needs you    ◉───────○───────○  0m" ]] || fail "$out"
  [[ $(row feat-t6) == *"reviewing    ●━━━━━━━◉━━━━━━━○  0m" ]] || fail "$out"
  [[ $(row feat-t7) == *"idle         ●━━━━━━━●━━━━━━━●  0m" ]] || fail "$out"
  [[ $(row feat-t8) == *"idle         ◉───────○───────○  0m" ]] || fail "$out"
  [[ $(row feat-t9) == *"idle         ◉───────○───────○  0m" ]] || fail "$out"
  has "  ✓ feat: t7"
  passes "$pane" report --chat
  has "**app** · 9 open · 1 needs you · not on GitHub"
  has "- **feat-t2**: idle"$'\n'; has "- **feat-t4**: your review · reviewed"$'\n'; has "- **feat-t7**: idle · merged"$'\n'
  has "- feat: t7"; lacks "pull request"
}

a_remote_that_is_a_folder_is_not_github() {
  topic w1 feat/x working
  touch "$FAKE/gh-down"   # nor can gh be asked
  report 113 22
  has "not on GitHub"; has "work    review  merged"; lacks "gh can't"
  touch "$FAKE/not-github"; rm "$FAKE/gh-down"; git remote set-url origin https://gitlab.com/example/app.git
  report 113 22; has "not on GitHub"
}

only_commits_still_on_a_branch_can_be_merged() {
  local n tree
  touch "$FAKE/not-github"
  made() { git -C "$tree" commit -q --allow-empty -m "$1"; }
  for n in 1 2 3 4 5 6; do
    topic "w$n" "feat/t$n" idle; tree="$T/worktrees/feat-t$n"; made "one $n"
    case $n in
      1) made two; git -C "$tree" reset -q --hard HEAD~1; git merge -q --no-ff -m "Merge it" "feat/t$n" ;;
      2) git -C "$tree" switch -q -C "feat/t$n" main ;;                          # thrown away, from here on
      3) git -C "$tree" switch -q --detach; git branch -q -f "feat/t$n" main; git -C "$tree" switch -q "feat/t$n" ;;
      4) git -C "$tree" rebase -q main; git merge -q "feat/t$n" ;;               # its commit is another one now
      5) git -C "$tree" reset -q --hard main; git -C "$tree" rebase -q main ;;
      6) git merge -q --no-ff -m "Merge it" "feat/t$n"; git -C "$tree" reset -q --hard main ;;   # it follows after its merge
    esac
  done
  report 113 30
  for n in 1 4 6; do [[ $(row "feat-t$n") == *" ●━━━━━━━●━━━━━━━●  0m" ]] || fail "$n isn't merged" "$out"; done
  for n in 2 3 5; do [[ $(row "feat-t$n") == *" ◉───────○───────○  0m" ]] || fail "$n has nothing" "$out"; done
}

what_was_merged_without_github_is_from_git() {
  local n
  git remote remove origin; touch "$FAKE/gh-down"   # git alone tells that there's no GitHub
  for n in 1 2; do
    git worktree add -q -b "feat/m$n" "$T/m$n"; GIT_COMMITTER_DATE="2026-03-0${n}T00:00:00Z" git -C "$T/m$n" commit -q --allow-empty -m "feat: m$n"
  done
  git merge -q feat/m1                                   # only ahead: that leaves no commit
  GIT_COMMITTER_DATE="2026-03-03T00:00:00Z" git merge -q -m "Merge it" feat/m2
  git commit -q --allow-empty -m "by hand"
  report 50 22
  has "not on GitHub"
  in_order merged "✓ feat: m2" "✓ feat: m1"
  lacks "by hand"; lacks "Merge it"; lacks "can't read"
}

in_a_narrow_pane_fewer_steps_leave_room_for_the_names() {
  topic w1 feat/a-longer-name working
  workflow "  pull_request:"
  report 50 22; has "feat-a-long… "
  touch "$FAKE/not-github"
  report 50 22; has "feat-a-longe… "
}

# below <pane> <command>...: a shell in that pane, and below it what an agent there runs, for as long as $T/go exists.
# $shell is that shell, and $T/pid-<pane> has the command's process.
below() {
  local at=$1; shift
  : >"$T/go"
  if [[ ! -e $T/bin/serve ]]; then   # only once: a shell reads its script while it runs
    mkdir -p "$T/bin" "$T/tests"
    # shellcheck disable=SC2016  # $T is set there too
    printf '%s\n' 'echo $$ >"$T/pid-$PANE"' 'while [[ -e $T/go ]]; do sleep 0.1; done' | tee "$T/tests/run.sh" >"$T/bin/serve"
  fi
  # shellcheck disable=SC2016
  (cd "$T" && exec env T="$T" PANE="$at" bash -c '"$@"; :' agent bash -c '"$@"; :' tool "$@") 2>/dev/null & shell=$!
  jq -nc --arg pane "$at" --argjson shell "$shell" '{pane_id: $pane, shell: $shell, runs: ""}' >>"$FAKE/panes"
  for _ in {1..400}; do [[ ! -s $T/pid-$at ]] || return 0; sleep 0.05; done
  fail "nothing runs in $at"
}

while_tests_run_the_row_says_so() {
  local n shell
  merge_is you
  topic w1 feat/a working; topic w2 feat/b idle; topic w3 feat/c idle; topic w4 feat/d blocked
  topic w5 feat/e idle; topic w6 feat/f working; topic w7 feat/g working
  in_tab w2 2 feat-b-docs working
  labelled w5
  for n in 3 4 5; do github open "feat/$(tr 3-5 c-e <<<"$n")" "$n" x "$(checks SUCCESS)"; done
  github open feat/f 6 x "$(checks FAILURE)"
  below w1:p1 bash tests/run.sh; below w2:p2 bash tests/run.sh          # its worker does
  for n in 3 4 5 6; do below "w$n:p1" bash tests/run.sh; done          # 3: the lead's turn is over, and they go on
  below w7:p1 bash bin/serve tests/run.sh
  report 113 40
  [[ $(row feat-a) == *"▸ feat-a"*"running tests ◉━━━━━━━○───────○"* ]] || fail "$out"
  [[ $(row feat-b) == *"▸ feat-b"*"running tests ◉"*"+1" ]] || fail "$out"
  [[ $(row feat-c) == *"▸ feat-c"*"running tests ●"* ]] || fail "$out"
  [[ $(row feat-d) == *"needs you    ●"* && $(row feat-e) == *"reviewing    ●"* ]] || fail "$out"
  [[ $(row feat-f) == *"fixing CI    ●"* && $(row feat-g) == *"working      ◉"* ]] || fail "$out"
  passes "$pane" report --chat
  has "- **feat-a**: running tests · no pull request yet"$'\n'; has "- **feat-c**: running tests · #3 CI passed"$'\n'
  # Killed: nobody could have said so.
  kill -9 "$(cat "$T/pid-w1:p1")"; wait "$(jq -r 'select(.pane_id == "w1:p1") | .shell' "$FAKE/panes")"
  report 113 40
  [[ $(row feat-a) == *"working      ◉"* && $(row feat-c) == *"running tests ●"* ]] || fail "$out"
  # Once that commit is checked, it's the user's turn, whatever still runs.
  passed feat/c; report 113 40
  [[ $(row feat-c) == *"your review  ●"* && $(row feat-b) == *"running tests ◉"* ]] || fail "$out"
  # Over.
  rm "$T/go"; wait
  report 113 40; lacks "running tests"
  [[ $(row feat-c) == *"your review  ●"* ]] || fail "$out"
}

after_a_restart_of_herdr_its_new_shells_are_asked_for() {
  herdr_socket; topic w1 feat/a working
  local shell; below w1:p1 bash bin/serve
  live report "$T/done" >"$T/screen" & local screen=$!
  asked() { grep -c "^pane.process_info" "$FAKE/looked" 2>/dev/null; }
  for _ in {1..80}; do [[ $(asked) == 0 ]] || break; sleep 0.1; done
  sleep 6; equals "$(asked)" 1     # the second look knows it
  rm "$T/go" "$FAKE/panes" "$T/pid-w1:p1"; wait "$shell"
  below w1:p1 bash tests/run.sh
  sleep 6; touch "$T/done"; wait "$screen"
  out=$(cat "$T/screen"); in_order "working" "running tests"
}

# labelled <workspace> [<process>]: its lead's pane has the label of review.sh, for a reviewer of that process, or of one that lives.
labelled() {
  jq -c --arg id "$1:p1" --arg pid "${2:-$$}" 'if .pane_id == $id then .tokens = {working: "working", "review_7-1": "\($pid) check 3f2a1c9"} else . end' "$FAKE/agents" >"$T/agents"
  mv "$T/agents" "$FAKE/agents"
}

a_row_says_more_exactly_what_goes_on() {
  merge_is you
  topic w1 feat/a working;  github open feat/a 1 a "$(checks "")"
  topic w2 feat/b working;  github open feat/b 2 b "$(checks FAILURE)"
  topic w3 feat/c "done";   github open feat/c 3 c "$(checks "")"
  topic w4 feat/d idle;     github open feat/d 4 d "$(checks FAILURE)"
  topic w5 feat/e "done";   github open feat/e 5 e "$(checks SUCCESS)"; passed feat/e
  topic w6 feat/f "done";   github open feat/f 6 f "$(checks FAILURE)"; in_tab w6 2 feat-f-tests working
  topic w7 feat/g working;  labelled w7
  topic w8 feat/h "done";   github open feat/h 8 h "$(checks SUCCESS)"; labelled w8
  topic w9 feat/i working;  github open feat/i 9 i "$(checks FAILURE)"; labelled w9
  topic wA feat/j blocked;  labelled wA
  report 80 30
  [[ $(row feat-a) == "▌ ▸ feat-a        working      "* ]] || fail "$out"
  [[ $(row feat-b) == "▌ ▸ feat-b        fixing CI    ●━●━✗━○─○"* ]] || fail "$out"
  [[ $(row feat-c) == "▌ ▸ feat-c        CI running   ●━●━◉─○─○"* ]] || fail "$out"
  [[ $(row feat-d) == "▌ ✗ feat-d        CI failed    ●━●━✗─○─○"* ]] || fail "$out"
  [[ $(row feat-e) == "▌ ✓ feat-e        your review  ●━●━●━●─○"* ]] || fail "$out"
  [[ $(row feat-f) == "▌ ▸ feat-f        fixing CI    ●━●━✗━○─○  0m  #6  +1" ]] || fail "a worker is at it" "$out"
  [[ $(row feat-g) == "▌ ▸ feat-g        reviewing    ◉━○─○─○─○"* ]] || fail "$out"
  [[ $(row feat-h) == "▌ ▸ feat-h        reviewing    ●━●━●━◉━○"* ]] || fail "$out"
  [[ $(row feat-i) == "▌ ▸ feat-i        reviewing    ●━●━✗━○─○"* ]] || fail "$out"
  [[ $(row feat-j) == "▌ ! feat-j        needs you    "* ]] || fail "$out"
  # What the user has to do, what goes on by itself, and the rest. What failed isn't the user's.
  has "1 needs you"
  in_order feat-j feat-e feat-a feat-b feat-c feat-f feat-g feat-h feat-i feat-d
  passes "$pane" report --chat
  in_order "1 needs you" "- **feat-j**: needs you" "- **feat-e**: your review · #5 CI passed, reviewed" "- **feat-a**: working · #1 CI running" \
    "- **feat-b**: fixing CI · #2 CI failed" "- **feat-c**: CI running · #3"$'\n' "- **feat-f**: fixing CI · #6 CI failed · +1 worker" "- **feat-g**: reviewing · no pull request yet" \
    "- **feat-h**: reviewing · #8 CI passed" "- **feat-i**: reviewing · #9 CI failed" "- **feat-d**: CI failed · #4"
}

without_a_lead_ci_is_still_told() {
  merge_is me
  local n=0 end
  for end in "" FAILURE SUCCESS; do
    n=$((n + 1)); worktree "feat/t$n"; workspace "w$n" "$path" "feat-t$n"
    github open "feat/t$n" "$n" t "$(checks "$end")"
  done
  report 80 22
  [[ $(row feat-t1) == *" CI running  "* && $(row feat-t2) == *" CI failed  "* && $(row feat-t3) == *" to check     "* ]] || fail "$out"
}

a_review_has_a_time_of_its_own() {
  topic w1 feat/x working; labelled w1
  local file="$HOME/.config/heel/state/app.report.json"
  passes live report "$file"
  jq 'map_values(. - 600) | ."w1 feat-x working 1" -= 3900' "$file" >"$T/earlier"; cp "$T/earlier" "$file"
  report 113 22
  [[ $(row feat-x) == *"reviewing "*"  10m" ]] || fail "$out"
  # Its process is gone, and the label isn't: the row goes on as before.
  sleep 0 & local gone=$!; wait "$gone"; labelled w1 "$gone"
  report 113 22
  [[ $(row feat-x) == *"working "*"  1h 15m" ]] || fail "$out"
}

with_merge_you_every_open_pull_request_is_the_users() {
  topic w1 feat/a idle
  github open feat/a 1 a "$(checks SUCCESS)"; passed feat/a
  report 113 22; has "your review"   # not set: you is the default
  merge_is you
  report 113 22; has "your review"
  merge_is me
  report 113 22; lacks "your review"; has "to merge"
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
  equals "$(grep -c '^    [Da]' <<<"$out")" 3
  equals "$(grep -c '▌' <<<"$out")" 4     # the mark is on the first line of each only
  report 30 22; has "asks: Keep people signed…"
  report 80 8     # no room for all of them: then none
  in_order feat-b feat-c feat-a feat-d
  equals "$(grep -c '^    [Da]' <<<"$out" || true)" 0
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
  touch "$FAKE/gh-down"; git remote set-url origin git@github.com:example/app.git
  report 113 22
  has "gh can't read GitHub"; has feat-x; lacks "not on GitHub"
  git remote set-url origin work:example/app.git   # a name from the user's ssh settings: it may be GitHub
  report 113 22; has "gh can't read GitHub"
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
  [[ ! -e $HOME/.config/heel ]] || fail "it wrote $(find "$HOME/.config/heel")"
}

minutes_are_kept_over_a_restart() {
  topic w1 feat/x idle
  local file="$HOME/.config/heel/state/app.report.json"
  passes live report "$file"
  jq 'map_values(. - 4500)' "$file" >"$T/earlier"; cp "$T/earlier" "$file"
  report 113 22
  [[ $(row feat-x) == *"idle "*"  1h 15m" ]] || fail "$out"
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


it_moves_unless_the_setting_is_off() {
  topic w1 feat/x working; topic w2 feat/y blocked
  local value
  for value in "" on sometimes; do   # not set, on, and one it doesn't know
    [[ -z $value ]] || by_hand Animations "$value"
    LIVE_SECONDS=5 passes live report   # so that a short pause of a busy machine doesn't count
    has ⠹; has ⠴
    (( $(redraws) > 22 )) || fail "$value: only $(redraws) redraws"
  done
  for value in off Off; do
    by_hand Animations "$value"
    passes live report
    has ▸; lacks ⠋; lacks ⠹
    (( $(redraws) <= 4 )) || fail "$value: $(redraws) redraws"
  done
}

an_open_pane_follows_the_setting() {
  topic w1 feat/x working
  animations_are off
  live report "$T/done" >"$T/screen" & local screen=$!
  # This project's own one goes, and the one for all projects counts, also when that changes.
  sleep 3; "$root/skills/coh-settings/settings.sh" --project app remove Animations >/dev/null
  sleep 7; "$root/skills/coh-settings/settings.sh" --shared set Animations off >/dev/null
  sleep 7; touch "$T/done"; wait "$screen"
  out=$(cat "$T/screen")
  in_order ▸ ⠹ ▸
  out=${out##*▸}   # from then on it stands still
  lacks ⠋; lacks ⠹; lacks ⠴
}

an_open_pane_keeps_claudes_theme_like_herdrs() {
  local file="$HOME/.claude/themes/co-herdr-theme.json"
  animations_are off; mkdir -p "$HOME/.config/herdr"
  passes live report
  [[ ! -e $file ]] || fail "it wrote a theme that no session uses"
  mkdir -p "$HOME/.claude/themes"; echo '{"name": "mine"}' >"$file"
  passes live report
  equals "$(cat "$file")" '{"name": "mine"}'
  passes "$program" theme claude
  live report "$T/done" >"$T/screen" & local screen=$!
  sleep 1; printf '[theme]\nname = "nord"\n' >"$HOME/.config/herdr/config.toml"
  sleep 7; touch "$T/done"; wait "$screen"
  equals "$(jq -r .overrides.claude "$file")" "#81a1c1"
}

a_hidden_report_stands_still_and_is_up_to_date() {
  topic w1 feat/x working
  herdr_socket; touch "$FAKE/hidden"
  live report "$T/done" >"$T/screen" & local screen=$!
  sleep 3; topic w2 feat/new idle
  sleep 6; touch "$T/done"; wait "$screen"
  out=$(cat "$T/screen"); has feat-new
  (( $(redraws) <= 8 )) || fail "$(redraws) redraws while hidden"   # moving, it would be over 60
}

printing_it_once_stands_still() {
  topic w1 feat/x working
  animations_are on
  report 113 22
  has "▌ ▸ feat-x"
}

# opened: the pages that the browser was asked for, one per line.
opened() { cat "$T/opened" 2>/dev/null; }
# focused: the panes that herdr was asked to go to.
focused() { grep agent.focus "$FAKE/told" 2>/dev/null | jq -r .params.target; }
# attached <line>...: the processes on this computer, each with its number, its parent's and its command.
attached() {
  printf '%s\n' "$@" >"$T/processes"
  printf '#!/bin/sh\ncat "%s"\n' "$T/processes" >"$T/bin/ps"
  chmod +x "$T/bin/ps"
}
# clickable: two topics, one with a pull request, and a merged one whose lead is gone. The browser is a file.
clickable() {
  animations_are off; herdr_socket
  mkdir "$T/bin"
  printf '#!/bin/sh\nprintf "%%s\\n" "$@" >>"%s"\n' "$T/opened" >"$T/bin/open"
  chmod +x "$T/bin/open"; cp "$T/bin/open" "$T/bin/xdg-open"
  attached "9 1 herdr"
  export PATH="$T/bin:$PATH"
  topic w1 feat/x working; topic w2 fix/y idle
  worktree feat/gone; workspace w3 "$path" feat-gone
  jq -nc '{workspace_id: "w3", tab_id: "w3:t1", number: 1}' >>"$FAKE/tabs"
  github open fix/y 12 "fix: y" '{"url": "https://github.com/example/app/pull/12"}'
  github merged feat/gone 11 "feat: gone" '{"url": "https://github.com/example/app/pull/11"}'
}

a_click_goes_to_the_lead_or_the_pull_request() {
  clickable
  # The last two are the topic without a lead, and its line in the list of merged ones.
  passes clicks row feat-x number "#12" row fix-y row "feat-gone " row "feat: gone" term
  equals "$(focused)" $'w1:p1\nw2:p1'
  equals "$(opened)" $'https://github.com/example/app/pull/12\nhttps://github.com/example/app/pull/11\nhttps://github.com/example/app/pull/11'
}

# herdr passes what is copied (OSC 52) on to the computer of the one who clicked.
a_click_from_another_computer_copies_the_address() {
  local url=https://github.com/example/app/pull/12
  clickable
  attached "9 1 /usr/bin/herdr remote-client-bridge"
  passes clicks number "#12" row "copied: $url" term
  equals "$(cat "$FAKE/copied")" "$url"
  equals "$(opened)" ""
  # Someone sits here too, and herdr doesn't say who clicked.
  attached "9 1 /usr/bin/herdr remote-client-bridge" "10 1 herdr"
  passes clicks number "#12" row "copied: $url" term
  equals "$(cat "$FAKE/copied")" "$url"$'\n'"$url"
  equals "$(opened)" "$url"
}

a_click_after_a_new_size_goes_to_what_is_there_now() {
  clickable
  passes clicks row feat-x size 62 9 number "#12" size 113 22 row fix-y term
  equals "$(focused)" $'w1:p1\nw2:p1'
  equals "$(opened)" "https://github.com/example/app/pull/12"
}

a_drag_the_wheel_keys_and_the_headings_do_nothing() {
  clickable
  passes clicks drag feat-x wheel fix-y wheel "feat: gone" row "work    PR" row "3 open" row "merged" keys $'x\r\x1a\x1b[A' term
  equals "$(focused)$(opened)" ""
}

# However it ends, the shell left behind gets no codes from the mouse.
the_mouse_is_given_back() {
  clickable
  local how
  for how in int term kill; do
    passes clicks row feat-x "$how"
    has "\\x1b[?1006l\\x1b[?1000l\\x1b[?2031l\\x1b[0m\\x1b[?25h\\x1b[?1049l"
    [[ $how == kill ]] || lacks "not as before"   # a shell sets its input again by itself
  done
}

# in_terminal <screen>: that pane, in a terminal that is dark and turns light once the pane is drawn in dark. Prints
# how often it was asked, and which of herdr's default themes the pane was drawn in, by the color of its small print.
in_terminal() {
  python3 -I - "$pane" "$1" <<'PY'
import fcntl, os, pty, re, select, signal, struct, sys, termios, time
DRAWN = {b'38;2;127;132;156m': 'dark', b'38;2;140;143;161m': 'light'}
pid, tty = pty.fork()
if not pid:
    os.execv(sys.argv[1], sys.argv[1:])
fcntl.ioctl(tty, termios.TIOCSWINSZ, struct.pack('HHHH', 22, 113, 0, 0))
out, light, asked, drawn, end = b'', 1, 0, [], time.time() + 8
while time.time() < end:
    if not select.select([tty], [], [], 0.1)[0]:
        continue
    data = os.read(tty, 65536)
    out += data
    for _ in re.findall(rb'\x1b\[\?996n', data):
        asked += 1
        os.write(tty, b'\x1b[?997;%dn\x1b]11;rgb:10/10/10\x1b\\' % light)
    for color in re.findall(b'|'.join(DRAWN), data):
        if drawn[-1:] != [DRAWN[color]]:
            drawn.append(DRAWN[color])
            end = min(end, time.time() + 1.5)
    if drawn and light == 1:
        light = 2
        end = time.time() + 3
        os.write(tty, b'\x1b[?997;2n')
os.kill(pid, signal.SIGTERM)
while True:
    try:
        data = os.read(tty, 65536)
    except OSError:
        break
    if not data:
        break
    out += data
print('asked' if asked else 'not asked', *drawn, 'echoed' if b'997;' in out else '', 'told to stop' if b'\x1b[?2031l' in out else '')
PY
}

a_pane_switches_with_the_terminal_and_asks_it_only_if_it_has_to() {
  local config="$HOME/.config/herdr/config.toml" which
  mkdir -p "$(dirname "$config")"; echo $'[theme]\nauto_switch = true' >"$config"
  for which in report usage; do
    [[ ! -e $HOME/.config/heel/state ]] || mv "$HOME/.config/heel/state" "$T/before-$which"
    equals "$(in_terminal "$which")" "asked dark light  told to stop"
  done
  # What has no terminal goes by what a pane heard last.
  passes "$program" theme claude
  equals "$(jq -r .base "$HOME/.claude/themes/co-herdr-theme.json")" light
  equals "$("$program" theme | grep yellow)" "yellow #df8e1d"
  echo $'[theme]\nname = "catppuccin"' >"$config"
  equals "$(in_terminal report)" "not asked dark  told to stop"
}

# typed_after <screen> [silent]: what a shell gets as typed after Ctrl-C ended that pane while a slow terminal was still
# saying its colors, or while one that never does was asked, and how it ended.
typed_after() {
  python3 -I - "$pane" "$1" "${2:-}" <<'PY'
import fcntl, os, pty, re, select, signal, struct, sys, termios, time
pid, tty = pty.fork()
if not pid:
    signal.signal(signal.SIGINT, signal.SIG_DFL)
    os.execvp('bash', ['bash', '-c', 'trap : INT; "$1" "$2"; echo "ended $?"; IFS= read -rs -t 3 -n 1 typed; printf "typed: %q." "$typed"', '-', *sys.argv[1:3]])
fcntl.ioctl(tty, termios.TIOCSWINSZ, struct.pack('HHHH', 22, 113, 0, 0))
out, answers, next_one, end = b'', None, 0, time.time() + 15
while time.time() < end and b'typed: ' not in out:
    if answers and time.time() > next_one:
        os.write(tty, answers.pop(0))
        next_one = time.time() + 0.05
    if not select.select([tty], [], [], 0.01)[0]:
        continue
    try:
        out += os.read(tty, 65536)
    except OSError:
        break
    if answers is None and b'\x1b]4;15;?' in out:
        answers = [b'\x1b]%d;rgb:10/10/10\x1b\\' % n for n in (10, 11)] + [b'\x1b]4;%d;rgb:10/10/10\x1b\\' % n for n in range(16)]
        if sys.argv[3]:
            answers = []
        next_one = time.time() + 0.3   # the first one comes after Ctrl-C
        os.write(tty, b'\x03')
print(*re.findall(rb'ended \d+|typed: [^.]*', out), 'echoed' if b'rgb:' in out else '')
PY
}

a_slow_terminals_answers_are_not_typed_into_the_shell() {
  mkdir -p "$HOME/.config/herdr"; echo $'[theme]\nname = "terminal"' >"$HOME/.config/herdr/config.toml"
  local which
  for which in report usage; do
    equals "$(typed_after "$which")" "b'ended 0' b\"typed: ''\" "
  done
  equals "$(typed_after report silent)" "b'ended 0' b\"typed: ''\" "
}

a_theme_that_only_herdr_knows_is_named() {
  topic w1 feat/x working
  mkdir -p "$HOME/.config/herdr"; echo $'[theme]\nname = "aurora"' >"$HOME/.config/herdr/config.toml"
  report 113 22
  has "1 open · herdr's theme aurora is new here: coh update"
  # herdr doesn't know it either, and has its default then.
  echo 'unknown theme name theme.name = "aurora"; using "catppuccin"; valid themes: catppuccin' >"$FAKE/config-problem"
  report 113 22
  lacks aurora
}

# In a pane without anything to click, the mouse stays herdr's.
the_usage_leaves_the_mouse_alone() {
  passes live usage
  lacks "[?1000h"
}

state_file() { git -C "$repo" config coord.queue abc; mkdir -p "$HOME/.config/heel/state"; echo "$HOME/.config/heel/state/queue.abc.json"; }
limit_is() { "$root/skills/coh-settings/settings.sh" --project app set Workers "$1" >/dev/null; }

a_topic_that_waits_for_another_says_for_which() {
  topic w1 feat/a working; topic w2 feat/b idle; topic w3 feat/c "done"
  "$root/skills/coh-watch/topic.sh" feat/b waits feat/a >/dev/null
  report 113 22
  equals "$(row feat-b)" "▌ · feat-b        waiting      ◉───────○───────○───────○  0m"
  in_order feat-a feat-b "    for feat-a" feat-c
  report 57 22; [[ $(row feat-b) == "▌ · feat-b        waiting      ◉─○─○─○  0m"* ]] || fail "$out"; has "    for feat-a"
  report 80 22 --chat; has "- **feat-b**: waiting · for feat-a · no pull request yet"; has "- **feat-c**: done · no pull request yet"
  # Its lead works all the same, or is gone.
  jq -c 'if .name == "feat-b" then .agent_status = "working" else . end' "$FAKE/agents" >"$T/agents"; cp "$T/agents" "$FAKE/agents"
  report 113 22; [[ $(row feat-b) == *" working "* ]] || fail "$out"; lacks "for feat-a"
  jq -c 'select(.name != "feat-b")' "$T/agents" >"$FAKE/agents"
  report 113 22; [[ $(row feat-b) == *" waiting "* ]] || fail "$out"; has "    for feat-a"; has "no coordinator is running"
}

the_wait_ends_with_the_merge_and_not_with_anything_else() {
  topic w1 feat/a idle; topic w2 feat/b idle; commit "$T/worktrees/feat-a"
  "$root/skills/coh-watch/topic.sh" feat/b waits feat/a >/dev/null
  local at='"mergedAt": "2099-01-01T00:00:00Z", "closedAt": "2099-01-01T00:00:00Z"'
  github closed feat/a 1 a '{"closedAt": "2099-01-01T00:00:00Z"}'
  report 113 22; [[ $(row feat-b) == *" waiting "* ]] || fail "$out"; has "    for feat-a, closed without a merge"
  rm "$FAKE/pulls"; git -C "$T/worktrees/feat-a" branch -m feat/better; report 113 22; has "    for feat-a"
  git -C "$T/worktrees/feat-a" branch -m feat/a
  github merged feat/a 2 a "{$at, \"mergeCommit\": {\"oid\": \"0123456789012345678901234567890123456789\"}}"
  report 113 22; [[ $(row feat-b) == *" idle "* ]] || fail "$out"; has "    feat-a is merged, so it can go on"
  report 80 22 --chat; has "- **feat-b**: idle · feat-a is merged, so it can go on · no pull request yet"
  # The report only looks: that is still for the coordinator to be told.
  passes "$root/skills/coh-watch/waiting.sh"; has "go    feat/b"
}

a_queued_topic_is_below_the_others_with_the_reason() {
  limit_is 1; topic w1 feat/z working
  jq -n '[{branch: "fix/late", at: (now - 720), brief: "x"}, {branch: "docs/api", at: (now - 60), brief: "y"}]' >"$(state_file)"
  report 113 22
  has "1 open"
  equals "$(row fix-late)" "▌ · fix-late      queued       ○───────○───────○───────○  12m"
  # In their order, not by name.
  in_order feat-z fix-late "    limited by Busy at once (1)" docs-api "    limited by Busy at once (1)"
  report 57 22; [[ $(row fix-late) == "▌ · fix-late      queued       ○─○─○─○  12m"* ]] || fail "$out"; has "    limited by Busy at once (1)"
  report 80 22 --chat; has "- **fix-late**: queued for 12m · limited by Busy at once (1)"
  # Where they don't all fit, they are counted.
  report 57 4; has "+2 more"
  # A place that nobody has given away yet shows, for as many as there are.
  jq -c '.agent_status = "done"' "$FAKE/agents" >"$T/agents"; mv "$T/agents" "$FAKE/agents"
  report 113 22; in_order fix-late "there's a place for it now" docs-api "limited by Busy at once (1)"; has "no coordinator is running"
  # Begun, it's a topic like the others, also if it was started without the queue.
  topic w2 fix/late working
  report 113 22; equals "$(grep -c fix-late <<<"$out")" 1; [[ $(row fix-late) == *" working "* ]] || fail "$out"
}

queued_topics_alone_are_no_empty_report() {
  jq -n '[{branch: "fix/late", at: now, brief: "x"}]' >"$(state_file)"
  report 113 22; has "0 open"; lacks "nothing open"; has "there's a place for it now"
  report 80 22 --chat; lacks "Nothing open."; has "- **fix-late**: queued"
}

# One whose start was cut off has a worktree, but no busy lead: the place is still its. One that has its brief waits for nothing.
the_places_are_counted_as_the_script_does() {
  limit_is 1; topic w1 fix/late idle
  jq -n '[{branch: "fix/sent", at: now, brief: "x", sent: true}, {branch: "fix/late", at: now, brief: "x"}, {branch: "docs/api", at: now, brief: "y"}]' >"$(state_file)"
  report 113 22; lacks fix-sent; equals "$(grep -c fix-late <<<"$out")" 1; in_order docs-api "limited by Busy at once (1)"; lacks "there's a place"
}

# In a folder of the same name, or with none that waits here.
the_queue_of_another_repository_does_not_show() {
  jq -n '[{branch: "fix/late", at: now, brief: "x"}]' >"$(state_file)"
  git config coord.queue other; report 113 22; lacks fix-late
  git config --unset coord.queue; report 113 22; lacks fix-late
}

nothing_shows_or_is_asked_without_a_wait_or_a_queue() {
  topic w1 feat/a idle; limit_is 3; : >"$FAKE/calls"
  report 113 22; lacks waiting; lacks queued; not_called "--state all"
}

check a_click_goes_to_the_lead_or_the_pull_request
check a_click_from_another_computer_copies_the_address
check a_click_after_a_new_size_goes_to_what_is_there_now
check a_drag_the_wheel_keys_and_the_headings_do_nothing
check the_mouse_is_given_back
check the_usage_leaves_the_mouse_alone
check a_pane_switches_with_the_terminal_and_asks_it_only_if_it_has_to
check a_slow_terminals_answers_are_not_typed_into_the_shell
check a_theme_that_only_herdr_knows_is_named
check it_moves_unless_the_setting_is_off
check an_open_pane_follows_the_setting
check an_open_pane_keeps_claudes_theme_like_herdrs
check a_hidden_report_stands_still_and_is_up_to_date
check printing_it_once_stands_still
check each_topic_is_one_row_under_the_stage_names
check ci_and_review_show_as_they_are
check without_the_checks_ci_is_what_the_workflow_runs_say
check a_run_cancelled_before_it_began_did_not_fail_and_did_not_pass
check a_cancelled_workflow_run_is_told_apart_without_the_checks_too
check only_the_last_run_of_a_workflow_counts
check another_branchs_run_of_the_same_commit_does_not_count
check only_the_last_run_counts_without_the_checks_too
check without_the_runs_either_ci_is_unknown
check runs_that_do_not_fit_in_one_list_are_asked_for_by_commit
check a_token_that_reads_checks_does_not_ask_for_runs
check a_forks_branch_of_the_same_name_is_not_the_topics
check blocked_topics_come_first_then_working_ones
check the_first_tabs_agent_leads_and_the_others_are_a_count
check only_this_repos_topics_are_listed
check topics_that_do_not_fit_are_counted
check the_merged_list_goes_by_merge_time
check the_last_ten_merged_show_as_far_as_there_is_room
check reviews_for_the_user_come_after_blocked_and_before_working
check the_users_own_review_has_a_label
check a_finished_topic_says_whose_turn_it_is
check after_a_push_the_old_green_is_not_shown
check the_bar_has_the_steps_of_the_project
check ci_that_leaves_no_file_is_known_by_its_checks
check the_review_fills_for_the_last_commit_only
check the_bar_fills_from_left_to_right
check without_github_git_says_how_far_it_is
check a_remote_that_is_a_folder_is_not_github
check only_commits_still_on_a_branch_can_be_merged
check what_was_merged_without_github_is_from_git
check in_a_narrow_pane_fewer_steps_leave_room_for_the_names
check while_tests_run_the_row_says_so
check after_a_restart_of_herdr_its_new_shells_are_asked_for
check a_row_says_more_exactly_what_goes_on
check without_a_lead_ci_is_still_told
check a_review_has_a_time_of_its_own
check with_merge_you_every_open_pull_request_is_the_users
check a_long_name_is_cut_and_the_rest_stays
check what_each_is_doing_goes_under_it
check a_narrow_pane_is_cut_to_its_width
check titles_cannot_send_escape_codes
check github_out_of_reach_still_shows_the_topics
check without_a_repository_its_agents_are_listed
check once_writes_nothing
check minutes_are_kept_over_a_restart
check the_screen_is_never_cleared
check it_gives_the_terminal_back
check a_topic_that_waits_for_another_says_for_which
check the_wait_ends_with_the_merge_and_not_with_anything_else
check a_queued_topic_is_below_the_others_with_the_reason
check queued_topics_alone_are_no_empty_report
check the_places_are_counted_as_the_script_does
check the_queue_of_another_repository_does_not_show
check nothing_shows_or_is_asked_without_a_wait_or_a_queue
finish
