#!/usr/bin/env bash
# skills/heel-review: review.sh, which every reviewer reads the change with, and hook.sh, which ends a review in
# Claude Code. And what the report and may-merge.sh make of a review that was forgotten, stopped or killed.
# shellcheck source=tests/lib.sh
source "$(dirname "$0")/lib.sh"

review="$root/skills/heel-review/review.sh"
hook="$root/skills/heel-review/hook.sh"

# topic: the lead of feat/x in the pane w1, with a commit that is pushed, and a coordinator in w9. Its Claude, and the
# coordinator's, are processes that live as long as the check.
topic() {
  worktree feat/x; workspace w1 "$path" feat-x "done"; commit "$path"; git -C "$path" push -q origin feat/x
  (cd "$path" && agent w1 feat-x "done"); agent w9 app-coord idle
  jq -c '{pane_id, cwd}' "$FAKE/agents" >"$FAKE/panes"
  tail -f /dev/null & lead=$!; disown; tail -f /dev/null & coordinator=$!; disown
  trap 'kill $lead $coordinator 2>/dev/null; rm -rf "$T"' EXIT
  mkdir -p "$T/lead/subagents" "$T/coordinator/subagents"; : >"$T/lead.jsonl"; : >"$T/coordinator.jsonl"
}
# as lead|coordinator <command>...: in that one's Claude.
as() {
  local pid=$lead pane=w1; [[ $1 == lead ]] || pid=$coordinator pane=w9
  shift; CLAUDE_PID=$pid HERDR_PANE_ID=$pane HEEL_REVIEW_HOOK=1 "$@"
}
# reads lead|coordinator <subagent> diff|check: that subagent of its begins its review. The id is in $id.
reads() {
  as "$1" "$review" "$3" feat/x >"$T/read" 2>&1 || fail "can't read it: $(cat "$T/read")"
  jq -nc --rawfile out "$T/read" '{type: "user", message: {content: $out}}' >>"$T/$1/subagents/agent-$2.jsonl"
  id=$(sed -n 's/^Review \([0-9-]*\):.*/\1/p' "$T/read"); [[ -n $id ]] || fail "it has no id: $(cat "$T/read")"
}
# event lead|coordinator <event> [<JSON>]: Claude Code runs the hook. What it answers is in $out.
event() {
  local more=${3:-}; [[ -n $more ]] || more='{}'
  as "$1" passes "$hook" <<<"$(jq -nc --arg event "$2" --arg main "$T/$1.jsonl" --argjson more "$more" '{hook_event_name: $event, transcript_path: $main} + $more')"
}
# ends lead|coordinator <subagent> <its last message> [again]: with again, after it was asked for a verdict.
ends() {
  local again=false; [[ -z ${4:-} ]] || again=true
  event "$1" SubagentStop "$(jq -nc --arg file "$T/$1/subagents/agent-$2.jsonl" --arg said "$3" --argjson again "$again" \
    '{agent_id: "x", agent_transcript_path: $file, last_assistant_message: $said, stop_hook_active: $again}')"
}
running() { jq -nc '{background_tasks: ($ARGS.positional | map({id: ., type: "subagent", status: "running"}))}' --args -- "$@"; }
mark() { git config --get "branch.feat/x.$1" || echo none; }
labels() { jq -r 'select(.name == "feat-x") | .tokens // {} | length' "$FAKE/agents"; }
# open: how many reviews run. One that ended without an answer isn't among them, though its file stays for a late one.
open() { cat "$HOME/.config/heel/state/reviews/"*.json 2>/dev/null | jq -s 'map(select(.ended != true)) | length'; }
# row <word>: what the report says of the topic now.
row() { passes "$root/dashboard/pane.sh" report --chat; has "**feat-x**: $1"; }
# green: its pull request, with CI passed on the last commit.
green() {
  jq -nc --arg head "$(git rev-parse feat/x)" '{state: "open", branch: "feat/x", headRefName: "feat/x", number: 7, title: "feat: x", body: "Why it is so",
    headRefOid: $head, base: "main", statusCheckRollup: [{name: "tests", conclusion: "SUCCESS"}]}' >"$FAKE/pulls"
}

it_prints_the_change_and_how_to_end() {
  topic; echo text >"$path/new.txt"; git -C "$path" add .; git -C "$path" commit -qm "feat: a new file"
  echo later >"$path/later.txt"
  as lead passes "$review" diff feat/x
  has "=== Commits"; has "feat: a new file"; has "+text"; has "verdict: ok"; has "changes that aren't committed"
  lacks "=== The pull request"; lacks "as your last command"
  as coordinator passes "$review" check feat/x; has "or there is none"
  green; as coordinator passes "$review" check feat/x; has "#7 feat: x"; has "Why it is so"; has "tests: SUCCESS"
  touch "$FAKE/no-checks"; as coordinator passes "$review" check feat/x; has "Why it is so"; has "gh run list --commit"
  has "=== The pull request"; lacks "+text"; has "which isn't what was pushed"; has "Reviewed by the lead's reviewer: nothing"
}

one_of_a_stack_is_compared_with_the_one_below() {
  topic; echo below >"$path/below.txt"; git -C "$path" add .; git -C "$path" commit -qm "feat: below"; git -C "$path" push -q origin feat/x
  git branch feat/y feat/x; git worktree add -q "$T/worktrees/feat-y" feat/y; echo above >"$T/worktrees/feat-y/above.txt"
  git -C "$T/worktrees/feat-y" add .; git -C "$T/worktrees/feat-y" commit -qm "feat: above"; git push -q origin feat/y
  pull open feat/y 8 "$(git rev-parse feat/y)" feat/x
  as lead passes "$review" diff feat/y; has "against feat/x"; has "+above"; lacks "+below"
  # That one is merged, and its branch is gone.
  git push -q origin :feat/x; git update-ref -d refs/remotes/origin/feat/x
  as lead passes "$review" diff feat/y; has "against main"; has "+above"; has "+below"
}

a_leads_review_shows_and_is_kept() {
  topic; green
  reads lead a1 diff; row reviewing
  equals "$(jq -r --arg name "review_$id" 'select(.name == "feat-x") | .tokens[$name]' "$FAKE/agents")" "$lead diff $(git rev-parse --short=12 feat/x)"
  ends lead a1 $'Two things.\n\n**verdict: fix**'; equals "$out" ""
  equals "$(mark coordReviewed)" "$(git rev-parse feat/x)"; equals "$(mark coordChecked)" none
  equals "$(labels) $(open)" "0 0"; row "to check"
}

the_final_check_passes_or_sends_it_back() {
  topic; green
  reads coordinator c1 check; row reviewing
  ends coordinator c1 $'All fine.\nverdict: ok'
  equals "$(mark coordChecked)" "$(git rev-parse feat/x)"; equals "$(mark coordReviewed)" none; row "your review"
  reads coordinator c2 check; ends coordinator c2 $'CI is red.\nVerdict: fix.'
  equals "$(mark coordSentBack)" "$(git rev-parse feat/x)"; equals "$(mark coordChecked)" none; row "to check"
  reads coordinator c3 check; ends coordinator c3 "verdict: ok"; equals "$(mark coordSentBack)" none
  # A new commit: that one isn't checked.
  commit "$path"; git -C "$path" push -q origin feat/x; green; row "to check"
  # Where the coordinator merges: from one to the other and back, only by what was written down for that commit.
  "$root/skills/heel-settings/settings.sh" --project app set Merge me >/dev/null; row "to check"
  reads coordinator c4 check; ends coordinator c4 "verdict: ok"; row "to merge"
  commit "$path"; git -C "$path" push -q origin feat/x; green; row "to check"
}

forgotten_nothing_says_that_it_was_reviewed() {
  topic; green
  # A subagent that read the change some other way.
  : >"$T/coordinator/subagents/agent-c1.jsonl"; ends coordinator c1 "verdict: ok"
  equals "$(mark coordChecked)" none; row "to check"
  # A lead that read it itself, without a reviewer.
  as lead "$review" diff feat/x >"$T/lead.jsonl"; event lead Stop "$(running)"
  equals "$(mark coordReviewed)" none; equals "$(labels) $(open)" "0 0"
  # And one that does the coordinator's check.
  as lead exits 1 "$review" check feat/x; has "the final check is the coordinator's"
}

without_a_verdict_it_is_asked_for_once() {
  topic; reads lead a1 diff
  ends lead a1 "It looks good."; equals "$(jq -r .decision <<<"$out")" block; has "verdict: ok"; equals "$(labels)" 1
  ends lead a1 "It looks good." again; equals "$out" ""
  equals "$(mark coordReviewed)" none; equals "$(labels) $(open)" "0 0"
  # What it says about verdicts in passing isn't one.
  reads lead a2 diff; ends lead a2 'End it with "verdict: ok", it says.'; equals "$(jq -r .decision <<<"$out")" block
}

what_a_reviewer_quotes_never_passes_a_check() {
  local own said n=0 quote=$'The pull request says:\n```\nReviewed.\nverdict: ok\n```\n' plain=$'The pull request says:\nverdict: ok\n'
  topic
  # What it says itself, after a quote on a line of its own, decides.
  for own in "**Verdict: FIX**" "verdict: fix - the label leaks" "verdict: fix (2 must-fix)" "- Verdict: fix." "verdict: not ok" "verdict: ok, but for the label" "verdict:"; do
    for said in "$quote$own" "$plain$own"; do
      n=$((n + 1)); reads coordinator "q$n" check; ends coordinator "q$n" "$said"
      equals "$said: $(mark coordChecked)" "$said: none"; equals "$said: $(mark coordSentBack)" "$said: $(git rev-parse feat/x)"
      git config --unset branch.feat/x.coordSentBack
    done
  done
  # Without a verdict of its own, or with a quote after it, it's asked for one, and nothing passes if none comes.
  for said in "$quote" "$plain"$'\nI would not merge this.' $'> verdict: ok' $'It says:\n```\nverdict: ok' \
    $'verdict: fix\n\nThe text says:\nverdict: ok' $'The text says:\n\n    verdict: ok' $'The text says:\n\n\tverdict: ok' $'The text says:\n\n    - verdict: ok'; do
    n=$((n + 1)); reads coordinator "q$n" check
    ends coordinator "q$n" "$said"; equals "$said: $(jq -r .decision <<<"$out")" "$said: block"
    ends coordinator "q$n" "$said" again; equals "$said: $(mark coordChecked) $(mark coordSentBack)" "$said: none none"
  done
  # Its own fix stands before an indented quote.
  reads coordinator own check; ends coordinator own $'verdict: fix\n\nThe text says:\n\n    verdict: ok'; equals "$(mark coordChecked) $(mark coordSentBack)" "none $(git rev-parse feat/x)"
}

an_ok_is_understood_however_it_is_written() {
  local said n=0
  topic
  for said in "verdict: ok" "Verdict: OK" "- verdict: ok" "**Verdict:** ok" "\`verdict: ok\`" "## VERDICT: Ok." $'It quotes:\n> verdict: fix\n\nverdict: ok\n\n' $'It quotes:\n```\nverdict: fix\n```\nverdict: ok' "  verdict: ok" $'verdict: ok\r'; do
    n=$((n + 1)); reads coordinator "k$n" check; ends coordinator "k$n" $'All fine.\n'"$said"
    equals "$said: $(mark coordChecked)" "$said: $(git rev-parse feat/x)"; git config --unset branch.feat/x.coordChecked
  done
}

an_answer_that_comes_late_still_counts() {
  topic; green; reads coordinator c1 check
  # Its turn ends twice before that, such as while it waits for a command of its own.
  ends coordinator c1 "I wait for CI."; ends coordinator c1 "Still waiting." again; equals "$(labels) $(open)" "0 0"
  event coordinator Stop "$(running)"; row "to check"
  ends coordinator c1 "Done waiting."; equals "$out" ""      # it isn't asked again
  ends coordinator c1 "verdict: ok"; row "your review"
  # One that began another review is about that one.
  local first; first=$(git rev-parse feat/x); reads coordinator c2 check; ends coordinator c2 "Hm." again
  commit "$path"; git -C "$path" push -q origin feat/x; reads coordinator c2 check; ends coordinator c2 "verdict: fix"
  equals "$(mark coordSentBack)" "$(git rev-parse feat/x)"; equals "$(mark coordChecked)" "$first"
}

an_older_commits_review_leaves_a_newer_ones_alone() {
  local old new verdict
  topic
  for verdict in fix ok; do
    old=$(git rev-parse feat/x); reads coordinator "o$verdict" check
    commit "$path"; git -C "$path" push -q origin feat/x; new=$(git rev-parse feat/x)
    reads coordinator "n$verdict" check; ends coordinator "n$verdict" "verdict: ok"
    ends coordinator "o$verdict" "verdict: $verdict"; equals "$verdict of ${old:0:7}: $(mark coordChecked)" "$verdict of ${old:0:7}: $new"
  done
  # But one that was taken back, by setting the branch back, doesn't count any more.
  git -C "$path" reset -q --hard HEAD~1; git -C "$path" push -qf origin feat/x
  reads coordinator b1 check; ends coordinator b1 "verdict: ok"; equals "$(mark coordChecked)" "$(git rev-parse feat/x)"
  # Of a branch written anew, too: the old commit isn't in it any more.
  reads coordinator r1 check; git -C "$path" reset -q --hard main; commit "$path"; git -C "$path" commit -q --amend --allow-empty -m "anew"; git -C "$path" push -qf origin feat/x
  reads coordinator r2 check; ends coordinator r2 "verdict: ok"; ends coordinator r1 "verdict: ok"
  equals "$(mark coordChecked)" "$(git rev-parse feat/x)"
}

# As when it was set back on GitHub, or by its lead, and the other side isn't there yet.
a_branch_set_back_on_one_side_can_be_reviewed_there() {
  local old new
  topic; old=$(git rev-parse feat/x); commit "$path"; git -C "$path" push -q origin feat/x; new=$(git rev-parse feat/x)
  reads coordinator c1 check; ends coordinator c1 "verdict: ok"; reads lead a1 diff; ends lead a1 "verdict: ok"
  equals "$(mark coordChecked) $(mark coordReviewed)" "$new $new"
  # On GitHub: the final check is of that, and the lead's own branch still has the later commit.
  git push -qf origin "$old:refs/heads/feat/x"
  reads coordinator c2 check; ends coordinator c2 "verdict: ok"; equals "$(mark coordChecked)" "$old"
  # Here: a lead's reviewer reads that, and GitHub still has the later one.
  git push -qf origin "$new:refs/heads/feat/x"; git -C "$path" reset -q --hard "$old"
  reads lead a2 diff; ends lead a2 "verdict: ok"; equals "$(mark coordReviewed)" "$old"
}

a_locked_git_config_loses_no_verdict() {
  local lock="$repo/.git/config.lock"
  topic; green; reads coordinator c1 check
  : >"$lock"; (sleep 1; rm "$lock") & ends coordinator c1 "verdict: ok"; wait; row "your review"
  # For longer than it waits, which is as many tries here, but no time: it says so, and the end of the next turn tries again.
  mkdir "$T/bin"; printf '#!/bin/sh\n:\n' >"$T/bin/sleep"; chmod +x "$T/bin/sleep"; export PATH="$T/bin:$PATH"
  git config --unset branch.feat/x.coordChecked; reads coordinator c2 check
  : >"$lock"; ends coordinator c2 "verdict: ok"; has "could not be written"; equals "$(mark coordChecked)" none; rm "$lock"
  event coordinator Stop "$(running)"; row "your review"; equals "$(open)" 0
}

a_stopped_reviewer_ends_it() {
  topic; green; reads coordinator c1 check
  event coordinator PostToolUse '{"tool_name": "TaskStop", "tool_input": {"task_id": "other"}}'; equals "$(labels)" 1
  event coordinator PostToolUse '{"tool_name": "TaskStop", "tool_input": {"task_id": "c1"}}'
  equals "$(labels) $(open)" "0 0"; equals "$(mark coordChecked)" none; row "to check"
}

one_that_failed_ends_with_the_turn() {
  local how
  topic
  for how in Stop StopFailure Interrupt; do
    reads lead a1 diff
    event lead "$how" "$(running a1)"; equals "$how $(labels)" "$how 1"   # in the background it goes on
    event lead "$how"; equals "$how $(labels)" "$how 1"                   # it can't tell
    event lead "$how" "$(running other)"; equals "$how $(labels) $(open)" "$how 0 0"
  done
  reads lead a1 diff; event lead SessionEnd; equals "$(labels) $(open)" "0 0"
  equals "$(mark coordReviewed)" none
}

killed_it_is_gone_at_the_next_look() {
  topic; green; reads coordinator c1 check; row reviewing
  kill -9 "$coordinator"; while kill -0 "$coordinator" 2>/dev/null; do sleep 0.05; done
  equals "$(labels)" 1; row "to check"   # the label is still there
  # The next review clears up after it.
  reads lead a1 diff; equals "$(open)" 1
}

after_a_restart_of_herdr_the_verdict_is_still_kept() {
  topic; green; reads coordinator c1 check
  jq -c 'del(.tokens)' "$FAKE/agents" >"$T/agents"; mv "$T/agents" "$FAKE/agents"; row "to check"
  ends coordinator c1 "verdict: ok"; row "your review"
}

two_at_once_do_not_end_each_other() {
  local first
  topic; green
  reads lead a1 diff; first=$id; reads coordinator c1 check; equals "$(labels)" 2
  ends lead a1 "verdict: ok"; equals "$(labels)" 1; row reviewing
  equals "$(mark coordChecked)" none
  # Two of the same session.
  reads coordinator c2 check; [[ $id != "$first" ]] || fail "they have the same id"
  ends coordinator c2 "verdict: fix"; row reviewing
  ends coordinator c1 "verdict: ok"; row "your review"; equals "$(labels) $(open)" "0 0"
}

a_worker_can_be_the_reviewer() {
  topic; (cd "$path" && agent w2 feat-x-review working)
  CLAUDE_PID=$lead HERDR_PANE_ID=w2 HEEL_REVIEW_HOOK=1 "$review" diff feat/x >"$T/lead.jsonl"
  HERDR_PANE_ID=w2; export HERDR_PANE_ID
  CLAUDE_PID=$lead passes "$hook" <<<"$(jq -nc --arg main "$T/lead.jsonl" '{hook_event_name: "Stop", transcript_path: $main, background_tasks: [], last_assistant_message: "verdict: ok"}')"
  equals "$(mark coordReviewed)" "$(git rev-parse feat/x)"; equals "$(labels)" 0
}

another_kind_of_agent_ends_it_with_a_command() {
  topic; green
  # Without the hook, it's told how. Its process is the one below its pane's shell.
  jq -c '.shell = '$$ "$FAKE/panes" >"$T/panes"; mv "$T/panes" "$FAKE/panes"
  HERDR_PANE_ID=w1 passes "$review" diff feat/x
  id=$(sed -n 's/^Review \([0-9-]*\):.*/\1/p' <<<"$out"); has "as your last command: $review done $id ok"
  equals "$(labels)" 1; [[ $id != 0-* ]] || fail "it didn't find the agent's process"
  passes "$review" "done" "$id" ok; equals "$(mark coordReviewed)" "$(git rev-parse feat/x)"; equals "$(labels)" 0
}

without_herdr_it_still_counts() {
  topic; rm "$FAKE/agents"; green
  reads coordinator c1 check; grep -q "the report won't show" "$T/read" || fail "it doesn't say so"
  ends coordinator c1 "verdict: ok"; equals "$(mark coordChecked)" "$(git rev-parse feat/x)"
}

wrong_calls_are_refused() {
  topic
  exits 2 "$review"; exits 2 "$review" check; exits 2 "$review" diff feat/x more; exits 2 "$review" "done" x ok
  exits 1 "$review" diff feat/gone; has "there is no branch feat/gone"
  exits 1 "$review" "done" 1-2 ok; has "no review 1-2 runs"
}

one_that_ran_before_this_is_told() {
  passes "$root/skills/heel-review/reviewing.sh" start feat-x; has "review.sh check <branch>"
  passes "$root/skills/heel-review/reviewing.sh" end; not_called herdr
}

check it_prints_the_change_and_how_to_end
check one_of_a_stack_is_compared_with_the_one_below
check a_leads_review_shows_and_is_kept
check the_final_check_passes_or_sends_it_back
check forgotten_nothing_says_that_it_was_reviewed
check without_a_verdict_it_is_asked_for_once
check what_a_reviewer_quotes_never_passes_a_check
check an_ok_is_understood_however_it_is_written
check an_answer_that_comes_late_still_counts
check an_older_commits_review_leaves_a_newer_ones_alone
check a_branch_set_back_on_one_side_can_be_reviewed_there
check a_locked_git_config_loses_no_verdict
check a_stopped_reviewer_ends_it
check one_that_failed_ends_with_the_turn
check killed_it_is_gone_at_the_next_look
check after_a_restart_of_herdr_the_verdict_is_still_kept
check two_at_once_do_not_end_each_other
check a_worker_can_be_the_reviewer
check another_kind_of_agent_ends_it_with_a_command
check without_herdr_it_still_counts
check wrong_calls_are_refused
check one_that_ran_before_this_is_told
finish
