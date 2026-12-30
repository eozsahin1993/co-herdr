#!/usr/bin/env bash
# skills/heel-review: review.sh, which every reviewer reads the change with, and hook.sh, which ends a review in
# Claude Code, with the real git and real processes. And what the report makes of a review that runs, was forgotten or
# killed. All else about them is in dashboard/src/review/tests/.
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
  # That one is asked something, and finds a mistake.
  ends coordinator c1 "Because of that test."; equals "$(mark coordChecked)" "$(git rev-parse feat/x)"
  ends coordinator c1 $'It never runs.\nverdict: fix'; equals "$(mark coordChecked) $(mark coordSentBack)" "none $(git rev-parse feat/x)"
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
}

# This process changes the file of the review, and the program waits until it's done with that.
what_a_reviewer_says_next_is_seen() {
  local state="$HOME/.config/heel/state" file head pid
  says() { jq -c "$1" "$file" >"$T/new"; mv "$T/new" "$file"; }
  topic; head=$(git rev-parse feat/x); reads coordinator c1 check; file="$state/reviews/$id.json"
  # Git has the ok by now, and its file is about to go.
  says '.said = "ok" | .said_at = .at + 5000'; ln -s "$$ " "$state/review-file.lock"
  event coordinator Stop & pid=$!
  until [[ $(mark coordChecked) == "$head" && $(mark coordVerdict) == "$head ok "* ]]; do sleep 0.05; done; sleep 0.3
  [[ -e $file ]] || fail "the file went while it was changed"
  says '.said = "fix" | .said_at += 5000'; rm "$state/review-file.lock"; wait "$pid"
  equals "$(mark coordChecked) $(mark coordSentBack)" "none $head"; equals "$(jq -c '[.told, .said]' "$file")" "[true,null]"
  # A verdict comes while something else is written there.
  reads coordinator c2 check; file="$state/reviews/$id.json"; ln -s "$$ " "$state/review-file.lock"
  ends coordinator c2 "verdict: fix" & pid=$!
  sleep 0.5; equals "$(jq -r .said "$file")" null; says '.kind = "diff"'; rm "$state/review-file.lock"; wait "$pid"
  equals "$(mark coordReviewed)" "$head"
  # Or just as the session ends: then it waits for the next look.
  reads coordinator c3 check; file="$state/reviews/$id.json"; ln -s "$$ " "$state/review-file.lock"
  event coordinator SessionEnd & pid=$!
  sleep 1; says '.said = "fix" | .said_at = .at'; rm "$state/review-file.lock"; wait "$pid"; equals "$(jq -r .said "$file")" fix
}

killed_it_is_gone_at_the_next_look() {
  topic; green; reads coordinator c1 check; row reviewing
  kill -9 "$coordinator"; while kill -0 "$coordinator" 2>/dev/null; do sleep 0.05; done
  equals "$(labels)" 1; row "to check"   # the label is still there
  # The next review clears up after it.
  reads lead a1 diff; equals "$(open)" 1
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

# As at most ends of a turn, which wait for it.
without_a_review_the_hook_starts_no_program() {
  topic; green; as coordinator bash -x "$hook" >"$T/said" 2>&1 <<<'{"hook_event_name": "Stop"}'; ! grep run_program "$T/said" || fail "it starts one"
  # A lead that read the change itself, without a reviewer: then it does, and ends that one.
  as lead "$review" diff feat/x >"$T/lead.jsonl"; row reviewing
  as lead bash -x "$hook" >"$T/said" 2>&1 <<<'{"hook_event_name": "Stop", "background_tasks": []}'; grep -q run_program "$T/said" || fail "it doesn't start"
  equals "$(git config --get branch.feat/x.coordReviewed) $(open)" " 0"; row "to check"
}

# As after an update, before the new program is there. What such a reviewer says may be a no.
without_the_program_an_earlier_ok_does_not_count_any_more() {
  topic; export HEEL_PANES_URL="file://$T/none"; local with=$hook without="$T/heel/skills/heel-review/hook.sh"; mkdir -p "$T/heel/skills" "$T/heel/dashboard"
  cp -R "$root/bin" "$root/agents" "$T/heel/"; cp -R "$root/skills/heel-review" "$T/heel/skills/"
  cp -R "$root"/dashboard/{*.sh,Cargo.*,src} "$T/heel/dashboard/"
  local head; head=$(git rev-parse feat/x)
  reads coordinator c check; ends coordinator c "verdict: ok"; equals "$(mark coordChecked)" "$head"
  # Nothing of it is a reviewer's, so nothing waits.
  reads lead a diff; hook=$without; SECONDS=0
  event lead SubagentStop; equals "$out" ""; event lead Stop '{"last_assistant_message": "I wait for the verdict"}'; equals "$out" ""
  (( SECONDS < 6 )) || fail "it waited for $SECONDS seconds"
  REVIEW_WAITS=1 ends lead a "verdict: ok"; has "does not count"; has "$T/heel/dashboard/fetch.sh"; equals "$(jq -r 'keys[]' <<<"$out")" systemMessage
  equals "$(mark coordReviewed) $(mark coordChecked)" "none $head"
  reads coordinator d check; local waits="$HOME/.config/heel/state/reviews/1-1.json"; jq -c '.said = "ok"' "$HOME/.config/heel/state/reviews/$id.json" >"$T/said"; cp "$T/said" "$waits"
  REVIEW_WAITS=1 ends coordinator d "verdict: fix"; has "does not count"; equals "$(mark coordChecked) $(mark coordSentBack)" "none none"
  [[ ! -e $waits ]] || fail "an ok that git couldn't take yet would still count"
  # Also one that git couldn't take before, or can't now.
  git config branch.feat/x.coordChecked "$head"; local file="$HOME/.config/heel/state/reviews/$id.json"
  jq -c '.said = "fix"' "$file" >"$T/said"; cp "$T/said" "$file"; event coordinator Stop; equals "$(mark coordChecked)" none
  git config branch.feat/x.coordChecked "$head"; : >"$repo/.git/config.lock"; event coordinator Stop; has "An earlier ok still counts"
  rm "$repo/.git/config.lock"; event coordinator Stop; equals "$out $(mark coordChecked)" " none"
  # A worker that reviews by itself is told once.
  jq -c '.by = "w1:p2"' "$HOME/.config/heel/state/reviews/$lead-"*.json >"$T/said"; cp "$T/said" "$(ls "$HOME/.config/heel/state/reviews/$lead-"*.json)"
  cp "$T/lead/subagents/agent-a.jsonl" "$T/lead.jsonl"
  worker() { CLAUDE_PID=$lead HERDR_PANE_ID=w1:p2 REVIEW_WAITS=1 passes "$hook" <<<"$(jq -nc --arg main "$T/lead.jsonl" '{hook_event_name: "Stop", transcript_path: $main}')"; }
  worker; has "does not count"; worker; equals "$out" ""
  jq -c '.said = null' "$file" >"$T/said"; cp "$T/said" "$file"; : >"$T/lead.jsonl"
  hook=$with; event coordinator Stop '{"background_tasks": []}'; event lead Stop '{"background_tasks": []}'; equals "$(open)" 0
}

# The older one of the same reviewer is over, and its answer isn't for that.
the_program_can_come_while_the_hook_waits() {
  topic; mkdir -p "$T/heel/skills" "$T/heel/dashboard"
  cp -R "$root/bin" "$root/agents" "$T/heel/"; cp -R "$root/skills/heel-review" "$T/heel/skills/"
  cp -R "$root"/dashboard/{*.sh,Cargo.*,src} "$T/heel/dashboard/"
  # shellcheck disable=SC2016  # it's for that script
  printf '%s\n' '#!/usr/bin/env bash' 'source "${0%/*}/binary.sh"; sleep 0.5; mv "${0%/*}/../../program" "$program"' >"$T/heel/dashboard/fetch.sh"
  ln -s "$(bash -c 'source "$1"; echo "$program"' _ "$root/dashboard/binary.sh")" "$T/program"
  reads coordinator c check; reads coordinator c diff; hook="$T/heel/skills/heel-review/hook.sh"
  ends coordinator c "well"; has '"decision":"block"'
  ends coordinator c "verdict: ok" again; equals "$out" ""; equals "$(mark coordReviewed) $(mark coordChecked)" "$(git rev-parse feat/x) none"
}

one_that_ran_before_this_is_told() {
  passes "$root/skills/heel-review/reviewing.sh" start feat-x; has "review.sh check <branch>"
  passes "$root/skills/heel-review/reviewing.sh" end; not_called herdr
}

check it_prints_the_change_and_how_to_end
check one_of_a_stack_is_compared_with_the_one_below
check a_leads_review_shows_and_is_kept
check the_final_check_passes_or_sends_it_back
check an_older_commits_review_leaves_a_newer_ones_alone
check a_branch_set_back_on_one_side_can_be_reviewed_there
check a_locked_git_config_loses_no_verdict
check what_a_reviewer_says_next_is_seen
check killed_it_is_gone_at_the_next_look
check another_kind_of_agent_ends_it_with_a_command
check without_a_review_the_hook_starts_no_program
check without_the_program_an_earlier_ok_does_not_count_any_more
check the_program_can_come_while_the_hook_waits
check one_that_ran_before_this_is_told
finish
