#!/usr/bin/env bash
# skills/heel-watch/hook.sh and turn.sh: what is written down about the turns of a lead or a worker
# shellcheck source=tests/lib.sh
source "$(dirname "$0")/lib.sh"
# shellcheck source=tests/turns.sh
source "$(dirname "$0")/turns.sh"

a_turn_is_written_down() {
  lead; equals "$(kept '[.version, .agent, .role, .turn, .owed]')" '[1,"feat-x","lead",null,null]'
  asks; equals "$(kept '[.turn.n, .turn.by, .turn.ended, .owed]')" '[1,"coordinator",null,true]'
  stop "The tests run." "$job"
  equals "$(kept '[.turn.how, .turn.waits, .turn.said, .turn.ended != null]')" '["done",[{"type":"shell","what":"npm test"}],"The tests run.",true]'
  itself; stop; sent_back; has "$handover ready"
}

nobody_else_can_read_it() { lead; asks; [[ $(find "$TURN_FILE" -perm 600) ]] || fail "$(ls -l "$TURN_FILE")"; }

git_never_sees_it_and_it_goes_with_the_worktree() {
  lead; asks; equals "$(git status --porcelain)" ""
  cd "$repo" || exit 1; git worktree remove "$path"; [[ ! -e $TURN_FILE ]] || fail "it's still there"
}

# After a `git pull` that changed the program, until the new one is here: a merge goes by what the user wrote.
without_the_program_nobody_knows_who_wrote() {
  lead; asks; cp "$TURN_FILE" "$T/kept"
  local copy="$T/copy"; mkdir -p "$copy/dashboard"; cp -R "$root/agents" "$root/bin" "$root/skills" "$copy/"
  cp -R "$root"/dashboard/{*.sh,Cargo.*,src} "$copy/dashboard/"; hook="$copy/skills/heel-watch/hook.sh"
  export HEEL_FETCH_PAUSE=0 HEEL_PANES_URL="file://$T/none"
  local one wrote='{"hook_event_name": "UserPromptSubmit", "prompt": "wait"}'
  # What isn't the user's word changes nothing.
  for one in '{"hook_event_name": "Stop", "last_assistant_message": "UserPromptSubmit"}' '{"hook_event_name": "SessionStart", "source": "resume"}' \
    '{"hook_event_name": "UserPromptSubmit", "prompt": "<task-notification>it ended"}' '{"hook_event_name": "UserPromptSubmit", "prompt": "From the coordinator: go on"}'; do
    exits 1 "$hook" <<<"$one"; cmp "$T/kept" "$TURN_FILE" || fail "it changed: $one"
  done
  nobody_knows() { [[ -e $TURN_FILE && ! -s $TURN_FILE ]] || fail "$1: $(cat "$TURN_FILE")"; }
  for one in "$wrote" '{"hook_event_name": "PostToolUse", "tool_name": "AskUserQuestion"}' '{"hook_event_name": "SessionStart", "source": "clear"}' '{"hook_event_name": "UserPromptSubmit"' ""; do
    cp "$T/kept" "$TURN_FILE"; exits 1 "$hook" <<<"$one"; nobody_knows "$one"
  done
  # shellcheck disable=SC2016
  talks() { ( cd "$repo" && bash -c 'set -euo pipefail; source "$0"; turn_talks' "$watch/turn.sh" ); }
  [[ $(talks) == *"nobody knows whether the user wrote to feat-x"* ]] || fail "$(talks)"
  rm "$TURN_FILE"; exits 1 "$hook" <<<"$wrote"; nobody_knows "without a file"
  cp "$T/kept" "$TURN_FILE"; HEEL_ONLY_IN=/nowhere exits 1 "$hook" <<<"$wrote"; cmp "$T/kept" "$TURN_FILE" || fail "it changed one that isn't its own"
  # Beside a session that a restart had cut off: it isn't woken into the old work, and what the user wrote meanwhile stays.
  jq -c '.cut = 5' "$T/kept" >"$TURN_FILE"; cp "$TURN_FILE" "$T/cut"; TURN_BEGUN_AFTER=0 exits 1 "$hook" begun <<<'{"hook_event_name": "SessionStart", "source": "resume"}'; cmp "$T/cut" "$TURN_FILE" || fail "it changed"
  exits 1 "$hook" <<<"$wrote"; publish "$copy"; TURN_BEGUN_AFTER=0 passes "$hook" begun <<<'{"hook_event_name": "SessionStart", "source": "resume"}'; nobody_knows begun
  passes "$hook" <<<'{"hook_event_name": "Stop"}'; [[ $(talks) == *"the user wrote to it at"* ]] || fail "$(talks)"
  rm "$copy"/dashboard/bin/heel-*; cp "$T/kept" "$TURN_FILE"
  passes "$hook" <<<"$wrote"; equals "$(kept '[.turn.n, .turn.by, .user_wrote > .ordered]')" '[1,"user",true]'
  # The coordinator's next word ends that, as ever.
  asks; equals "$(talks)" ""
}

# That never ends, so nobody waits for it.
a_schedule_is_no_wait() {
  lead; local again='session_crons: [{id: "a", prompt: "look at the build", recurring: true}]'
  asks; event Stop "{$again}"; sent_back; event Stop "{$again}"; let_go
  WAIT_LOOK_MS=1 passes "$wait_agent" feat-x; has "feat-x settled, without a handover, though it was asked for one"
  asks; passes "$handover" answered </dev/null; event Stop "{$again}"; let_go
  prompt "look at the build"; event Stop "{$again}"; let_go; prompt "look at the build"; event Stop "{$again}"; let_go
  passes "$wait_agent" feat-x --now; has "feat-x settled"; has "as answered, which doesn't count any more"
  commit "$path" "fixed"; event Stop "{$again}"; sent_back
}

# In its pane. It goes on with what the coordinator asked for, and the coordinator is told their words.
an_answer_to_its_question_is_kept() {
  lead; asks
  event PostToolUse '{tool_name: "AskUserQuestion", tool_response: {answers: {"Which color?": "green, and wait for me", "Which parts?": ["a", "b"]}, annotations: {"Which color?": {notes: "a light one"}}}}'
  passes "$handover" answered </dev/null; stop; passes "$wait_agent" feat-x; has 'the user answered its question "Which color?" with "green, and wait for me · a light one"'
  asks; stop; passes "$wait_agent" feat-x --now; lacks "answered its question"
}

what_the_user_tells_a_worker_reaches_its_lead() {
  lead; export HEEL_WORKER=1; prompt "You are a worker of feat-x: write the tests"; stop "Written."; passes "$wait_agent" feat-x; lacks "the user wrote"
  prompt "leave the old ones"; stop "OK."; passes "$wait_agent" feat-x; has "the user wrote to it at "; has "after its lead last did"
  prompt "From your lead: go on"; stop "Done."; passes "$wait_agent" feat-x; lacks "the user wrote"
}

# A lead of this repo runs these tests, and has a file of its own.
the_tests_leave_the_callers_own_file_alone() {
  lead; asks; cp "$TURN_FILE" "$T/kept"
  # Nor may anything of its herdr or git get in, which could be about another repo. One after the other: with
  # the first still there, the tests would go on with the second.
  # shellcheck disable=SC2016
  local left='source "$1/tests/lib.sh"; compgen -e | grep -E "^(TURN_|CLAUDE_PID$|HERDR_|GIT_)"'
  equals "$(HEEL_WORKER=1 HERDR_PANE_ID=w9 bash -c "$left" test-x.sh "$root")" ""
  equals "$(GIT_DIR=/nowhere/.git GIT_WORK_TREE=/nowhere bash -c "$left" test-x.sh "$root")" ""
  # Nor does anything else that runs in a test write outside its folder.
  mkdir "$T/only"; HEEL_ONLY_IN="$T/only" stop; cmp "$T/kept" "$TURN_FILE" || fail "it was written to"
}

nor_a_worker_or_a_session_without_a_file_for_it() {
  lead; export HEEL_WORKER=1; asks; stop; let_go; equals "$(kept .role)" '"worker"'
  unset HEEL_WORKER; asks
  ( unset TURN_FILE; stop; let_go ) || exit 1
}

two_at_once_lose_nothing() {
  lead; asks; local text
  for text in one two three four; do prompt "$text" & done
  "$handover" answered </dev/null >/dev/null &
  wait
  equals "$(kept '[.version, .handover.state, .user_wrote != null, .turn.n]')" '[1,"answered",true,1]'
}

a_file_of_another_version_isnt_read() {
  lead; asks; jq -c '.version = 2 | .turn.said = "new"' "$TURN_FILE" >"$T/new"; mv "$T/new" "$TURN_FILE"
  passes "$wait_agent" feat-x; equals "$(head -1 <<<"$out")" "feat-x settled"; lacks "new"
}

# The one hook: what the heel-review skill's says about a reviewer comes first, and that turn goes on.
a_reviewer_without_a_verdict_is_asked_for_it() {
  lead; export HEEL_WORKER=1 HERDR_PANE_ID=w2; asks
  local reviews; reviews="$(bash -c 'source "$1"; echo "$data"' _ "$root/bin/installed.sh")/state/reviews"; mkdir -p "$reviews"; echo "Review $CLAUDE_PID-11:" >"$T/chat.jsonl"
  jq -nc '{kind: "diff", by: "w2", pane: "w1", branch: "feat/x", commit: "abc", repo: "x"}' >"$reviews/$CLAUDE_PID-11.json"
  event Stop "{stop_hook_active: false, last_assistant_message: \"Fine.\", background_tasks: [], transcript_path: \"$T/chat.jsonl\"}"
  equals "$(jq -r .decision <<<"$out")" block; has "verdict"; equals "$(kept .turn.ended)" null
}

# start-lead.sh and start-worker.sh say which file is whose, and Claude Code gets one hook for it all.
a_session_gets_one_hook_and_its_file() {
  passes "$root/skills/heel-kickoff/start-lead.sh" fix/x; cd "$HOME/.herdr/worktrees/app/fix-x" || exit 1
  workspace w1 "$PWD" fix-x; agent w1 fix-x working
  HERDR_WORKSPACE_ID=w1 passes "$root/skills/heel-kickoff/start-worker.sh" tests
  local name settings
  for name in fix-x fix-x-tests; do
    settings=$(session_settings "$name")
    equals "$(jq -r .env.TURN_FILE <<<"$settings")" "$repo/.git/worktrees/fix-x/turns/$name.json"
    equals "$(jq -c '[.hooks[][].hooks[].command] | unique' <<<"$settings")" "[\"'$watch/hook.sh'\",\"'$watch/hook.sh' begun\"]"
    equals "$(jq -c '.hooks | keys' <<<"$settings")" '["Interrupt","PostToolUse","SessionEnd","SessionStart","Stop","StopFailure","SubagentStop","UserPromptSubmit"]'
  done
}

check a_turn_is_written_down
check nobody_else_can_read_it
check git_never_sees_it_and_it_goes_with_the_worktree
check without_the_program_nobody_knows_who_wrote
check a_schedule_is_no_wait
check an_answer_to_its_question_is_kept
check what_the_user_tells_a_worker_reaches_its_lead
check the_tests_leave_the_callers_own_file_alone
check nor_a_worker_or_a_session_without_a_file_for_it
check two_at_once_lose_nothing
check a_file_of_another_version_isnt_read
check a_reviewer_without_a_verdict_is_asked_for_it
check a_session_gets_one_hook_and_its_file
finish
