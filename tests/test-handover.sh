#!/usr/bin/env bash
# skills/coh-watch/handover.sh, and what wait-agent.sh says about an agent that has the hook
# shellcheck source=tests/lib.sh
source "$(dirname "$0")/lib.sh"
# shellcheck source=tests/turns.sh
source "$(dirname "$0")/turns.sh"

# done_topic: feat/x with a commit that is pushed, reviewed and green, as #7.
done_topic() {
  lead; GIT_COMMITTER_DATE="2020-01-01T00:00:00Z" commit "$path"; head=$(git rev-parse HEAD)
  git config branch.feat/x.coordReviewed "$head"
  pull open feat/x 7 "$head"; ci completed success
  asks
}
ci() { jq -nc --arg status "$1" --arg conclusion "$2" '[{workflowName: "checks", event: "pull_request", status: $status, conclusion: $conclusion, databaseId: 1}]' >"$FAKE/runs"; }
fields=$'user: People stay signed in.\nThey can try it on the test site.\ntested: login tests: 14 passed\nreview: two findings, both fixed\nopen: nothing'
ready() { run "$handover" ready <<<"${1:-$fields}"; }
handed_over() { [[ $status -eq 0 ]] || fail "refused: $out"; }
refused() { [[ $status -eq 1 ]] || fail "not refused: $out"; has "$1"; equals "$(kept .handover)" null; }

ready_has_the_fields_and_looks_up_the_rest() {
  done_topic; ready; handed_over; has "your report in plain words"
  equals "$(kept '.handover | del(.at)')" "$(jq -nc --arg c "${head:0:7}" '{user: "People stay signed in.\nThey can try it on the test site.", tested: "login tests: 14 passed",
    review: "two findings, both fixed", open: "nothing", state: "ready", facts: ["#7", "CI green", "commit \($c)", "reviewed at \($c)"]}')"
  stop; let_go
}

ready_is_refused_until_all_is_right() {
  done_topic; echo x >new; ready; refused "1 files have changes that aren't committed"; rm new
  git config branch.feat/x.coordReviewed "$(git rev-parse main)"; commit "$path"; ready; refused "#7 is at ${head:0:7}, and the branch here at"
  git reset -q --hard "$head"; ci completed failure; ready; refused "CI isn't green: checks is failure"
  ci in_progress ""; ready; refused "CI still runs: checks"
  ci completed success; git config --unset branch.feat/x.coordReviewed; ready; refused "no review of feat/x is known"
  : >"$FAKE/pulls"; ready; refused "no open pull request from feat/x"
  stop; sent_back
}

all_that_is_missing_is_said_at_once() {
  done_topic; ready $'hello\nopen: x'; refused "no field starts with: hello"; has "user: is missing"; has "tested: is missing"; has "review: is missing"
  ready "user: $(printf 'x%.0s' {1..801})"; refused "user has 801 characters"
}

without_ci_only_an_older_commit_is_ready() {
  done_topic; rm "$FAKE/runs"; ready; handed_over; has "no CI run"
  asks; commit "$path"; jq -c --arg head "$(git rev-parse HEAD)" '.headRefOid = $head' "$FAKE/pulls" >"$T/pulls"; mv "$T/pulls" "$FAKE/pulls"
  ready; refused "which is new"
}

without_agents_that_review_there_is_no_review_to_name() {
  done_topic; "$root/skills/coh-settings/settings.sh" set Review none >/dev/null; git config --unset branch.feat/x.coordReviewed
  ready $'user: x\ntested: y'; handed_over; equals "$(kept .handover.review)" '"none by an agent, as the project has it"'
}

a_github_out_of_reach_is_said() {
  done_topic; touch "$FAKE/gh-down"; ready; refused "feat/x isn't pushed: it's at ${head:0:7} here, and at no commit in the remote"
  git push -q origin feat/x; ready; handed_over; has "GitHub couldn't be read"; lacks "nor whether"
  asks; git remote set-url origin "$T/nowhere"; ready; handed_over; has "nor whether it's pushed"
}

a_review_of_a_commit_that_was_taken_back_counts() {
  done_topic; commit "$path"; git config branch.feat/x.coordReviewed "$(git rev-parse HEAD)"; git reset -q --hard "$head"; ready; handed_over
}

ready_is_on_a_branch() { done_topic; git checkout -q --detach; ready; refused "no branch is checked out here"; }

answered_needs_nothing_and_stuck_says_why() {
  lead; asks; passes "$handover" answered </dev/null; asks
  exits 1 "$handover" stuck </dev/null; has "open: is missing"
  passes "$handover" stuck <<<$'user: The export is not possible yet.\nopen: no access to the bank'
  equals "$(kept '[.handover.state, .handover.open]')" '["stuck","no access to the bank"]'
}

a_worker_is_told_that_its_last_message_counts() { lead; HERDR_COORD_WORKER=1 exits 1 "$handover" answered </dev/null; has "your last message is what your lead gets"; }

an_agent_without_the_hook_can_hand_over_too() {
  lead; rm "$TURN_FILE"; unset TURN_FILE CLAUDE_PID; HERDR_PANE_ID=w1 passes "$handover" answered <<<"open: nothing"
  passes "$wait_agent" feat-x; equals "$(head -1 <<<"$out")" "feat-x settled"
  printf 'jq -c ".handover.at = 5" %q >%q; mv %q %q\n' "$repo/.git/worktrees/feat-x/turns/feat-x.json" "$T/n" "$T/n" "$repo/.git/worktrees/feat-x/turns/feat-x.json" >"$FAKE/meanwhile"
  passes "$wait_agent" feat-x; equals "$(head -1 <<<"$out")" "feat-x answered"
}

wrong_calls_print_the_usage() { exits 2 "$handover"; exits 2 "$handover" finished; has "handover.sh ready"; exits 2 "$wait_agent" feat-x --later; }

# --- What the wait says ---

# says <line>...: the first lines of what wait-agent.sh prints.
says() { passes "$wait_agent" feat-x; equals "$(head -$# <<<"$out")" "$(printf '%s\n' "$@")"; }

the_wait_prints_what_was_handed_over() {
  done_topic; ready; stop "A long report for the user."
  says "feat-x ready" "#7 · CI green · commit ${head:0:7} · reviewed at ${head:0:7}" "for the user: People stay signed in." \
    "They can try it on the test site." "tested: login tests: 14 passed" "review: two findings, both fixed" "open: nothing"
  lacks "A long report"; not_called "agent read"
  sleep 0.1; prompt "wait, one more thing"; stop; passes "$wait_agent" feat-x; has "the user wrote to it at"; has ", after that"
}

an_answer_comes_with_it() { lead; asks "why?"; passes "$handover" answered </dev/null; stop "Because of the cache."; passes "$wait_agent" feat-x; has "it said: Because of the cache."
  prompt "thanks"; stop "You're welcome."; passes "$wait_agent" feat-x; has "it said: Because of the cache."; }

# herdr says done for one that was killed.
a_killed_lead_is_dead_and_not_done() {
  lead "done"; ( exit ) & CLAUDE_PID=$!; wait; asks
  local gone=$CLAUDE_PID; CLAUDE_PID=$$ asks  # it lives as the wait starts
  printf 'jq -c ".pid = %s" %q >%q; mv %q %q\n' "$gone" "$TURN_FILE" "$T/n" "$T/n" "$TURN_FILE" >"$FAKE/meanwhile"
  exits 1 "$wait_agent" feat-x; has "feat-x died: its process ended in the middle of its turn"
}

a_job_of_its_own_is_waited_for() {
  lead; asks; stop "CI runs" "$job"
  # The screen shows no job, and its next turn is too short for herdr to see.
  cat >"$FAKE/meanwhile" <<END
printf '%s' '{"hook_event_name": "UserPromptSubmit", "prompt": "<task-notification>"}' | "$hook"
"$handover" answered </dev/null >/dev/null
printf '%s' '{"hook_event_name": "Stop", "last_assistant_message": "It is green.", "background_tasks": []}' | "$hook"
END
  WAIT_START_MS=1 passes "$wait_agent" feat-x --next; equals "$(head -1 <<<"$out")" "feat-x answered"
}

a_server_that_goes_on_doesnt_hide_a_handover() { lead; asks; passes "$handover" answered </dev/null; stop "x" "$job"; says "feat-x answered"; }

an_error_and_esc_are_said() {
  lead; asks; event StopFailure '{error: "rate_limit"}'; says "feat-x failed: rate_limit"
  asks; event Interrupt '{}'; says "feat-x stopped: someone pressed Esc in its pane"
  asks; stop; stop "I forgot."; says "feat-x settled, without a handover, though it was asked for one" "it said: I forgot."
}

a_workers_report_comes_whole() {
  lead; export HERDR_COORD_WORKER=1; asks; stop "$(printf 'line %s\\n' {1..149})"
  passes "$wait_agent" feat-x; has "it said: line 1"; has "line 149"
  commit "$path"; passes "$wait_agent" feat-x --commit; equals "$(head -1 <<<"$out")" "feat-x settled, without a new commit and a clean tree"
}

a_hook_that_says_nothing_holds_nobody_up() { lead; asks; WAIT_HOOK_LOOKS=1 passes "$wait_agent" feat-x; has "Its hook didn't say how its turn ended"; }

now_says_it_without_a_wait() {
  lead; asks; passes "$wait_agent" feat-x --now; equals "$out" "feat-x is in the middle of a turn"
  passes "$handover" answered </dev/null; stop "Yes."; passes "$wait_agent" feat-x --now; equals "$(head -1 <<<"$out")" "feat-x answered"
  not_called "agent wait"
  # Continued without its options, so without the hook: what is written down is old.
  jq -c '.pid = 0' "$TURN_FILE" >"$T/old"; mv "$T/old" "$TURN_FILE"
  screen w1 "⏺ My report."; passes "$wait_agent" feat-x --now; has "and may have gone on since:"; has "feat-x answered"; has "no hook now"; has "⏺ My report."
  rm "$TURN_FILE"; passes "$wait_agent" feat-x --now; lacks answered; has "no hook now"; has "⏺ My report."
}

check ready_has_the_fields_and_looks_up_the_rest
check ready_is_refused_until_all_is_right
check all_that_is_missing_is_said_at_once
check without_ci_only_an_older_commit_is_ready
check without_agents_that_review_there_is_no_review_to_name
check a_github_out_of_reach_is_said
check a_review_of_a_commit_that_was_taken_back_counts
check ready_is_on_a_branch
check answered_needs_nothing_and_stuck_says_why
check a_worker_is_told_that_its_last_message_counts
check an_agent_without_the_hook_can_hand_over_too
check wrong_calls_print_the_usage
check the_wait_prints_what_was_handed_over
check an_answer_comes_with_it
check a_killed_lead_is_dead_and_not_done
check a_job_of_its_own_is_waited_for
check a_server_that_goes_on_doesnt_hide_a_handover
check an_error_and_esc_are_said
check a_workers_report_comes_whole
check a_hook_that_says_nothing_holds_nobody_up
check now_says_it_without_a_wait
finish
