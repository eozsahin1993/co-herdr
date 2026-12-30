#!/usr/bin/env bash
# skills/heel-watch/hook.sh and turn.sh: what is written down about the turns of a lead or a worker
# shellcheck source=tests/lib.sh
source "$(dirname "$0")/lib.sh"
# shellcheck source=tests/turns.sh
source "$(dirname "$0")/turns.sh"

a_turn_is_written_down() {
  lead; equals "$(kept '[.version, .agent, .role, .turn, .owed]')" '[1,"feat-x","lead",null,false]'
  asks; equals "$(kept '[.turn.n, .turn.by, .turn.ended, .owed]')" '[1,"coordinator",null,true]'
  stop "The tests run." "$job"
  equals "$(kept '[.turn.how, .turn.waits, .turn.said, .turn.ended != null]')" '["done",[{"type":"shell","what":"npm test"}],"The tests run.",true]'
  prompt "<task-notification>it ended</task-notification>"; equals "$(kept '[.turn.n, .turn.by, .owed]')" '[2,"itself",true]'
  event StopFailure '{error: "rate_limit"}'; equals "$(kept '[.turn.how, .turn.why]')" '["failed","rate_limit"]'
  prompt "hello"; event Interrupt '{reason: "stop"}'; equals "$(kept '[.turn.by, .turn.how, .user_wrote != null]')" '["user","stopped",true]'
}

nobody_else_can_read_it() { lead; asks; [[ $(find "$TURN_FILE" -perm 600) ]] || fail "$(ls -l "$TURN_FILE")"; }

git_never_sees_it_and_it_goes_with_the_worktree() {
  lead; asks; equals "$(git status --porcelain)" ""
  cd "$repo" || exit 1; git worktree remove "$path"; [[ ! -e $TURN_FILE ]] || fail "it's still there"
}

a_lead_that_forgets_is_sent_back_once() {
  lead; asks; stop; sent_back
  equals "$(kept .turn.ended)" null  # its turn goes on
  stop; let_go; equals "$(kept .turn.how)" '"done"'
  prompt "<task-notification>x</task-notification>"; stop; let_go
  asks "and this"; stop; sent_back; stop; let_go
}

a_long_brief_counts_as_the_coordinators() {
  lead; prompt $'\n\n<pasted_content id="ab12">\nFrom the coordinator: you are the lead'; stop; sent_back
}

# What it handed over is out of date then. Each time it does that again, and no more often.
one_that_goes_on_after_it_handed_over_is_asked_once_more() {
  lead; asks; passes "$handover" answered </dev/null; stop; let_go
  itself; stop; sent_back; passes "$handover" answered </dev/null; stop; let_go
  itself; stop; sent_back; stop "I forget."; let_go
  itself; stop; let_go; itself; stop; let_go
  asks; passes "$handover" answered </dev/null; stop; let_go; prompt "thanks"; stop; let_go; itself; stop; let_go
}

the_users_own_chat_is_never_sent_back() {
  lead; prompt "what does this do?"; stop; let_go
  asks; prompt "use blue instead"; stop; let_go
  prompt "<task-notification>x</task-notification>"; stop; let_go
  asks; event SessionStart '{source: "clear"}'; prompt "hi"; stop; let_go
}

nor_one_that_waits_or_is_on_hold() {
  lead; asks; stop "waiting" "$job"; let_go
  git config branch.feat/x.coordHold true; asks; stop; let_go
  git config --unset branch.feat/x.coordHold
}

# That never ends, so nobody waits for it. A wake-up that comes once does.
a_schedule_doesnt_keep_it_from_being_sent_back() {
  lead; local again='session_crons: [{id: "a", prompt: "look at the build", recurring: true}]' once='session_crons: [{id: "b", prompt: "/loop", recurring: false}]'
  asks; event Stop "{$once}"; let_go
  asks; event Stop "{$again}"; sent_back; event Stop "{$again}"; let_go
  WAIT_LOOK_MS=1 passes "$wait_agent" feat-x; has "feat-x settled, without a handover, though it was asked for one"
  itself; event Stop "{$again, background_tasks: $job}"; equals "$(kept '.turn.waits | length')" 2
}

# Each time that begins a turn, a handover before it is out of date: then that is said, but not asked for again.
nor_does_a_schedule_have_it_hand_over_each_time() {
  lead; local again='session_crons: [{id: "a", prompt: "look at the build", recurring: true}]'
  asks; passes "$handover" answered </dev/null; event Stop "{$again}"; let_go
  prompt "look at the build"; event Stop "{$again}"; let_go; prompt "look at the build"; event Stop "{$again}"; let_go
  passes "$wait_agent" feat-x --now; has "feat-x settled"; has "as answered, which doesn't count any more"
  asks; event Stop "{$again}"; sent_back  # but once if it never did
  # Nor is it let go if there is more to say: a new commit, a word of the coordinator, or a wake-up that it had set itself.
  asks; passes "$handover" answered </dev/null; event Stop "{$again}"; prompt "look at the build"; commit "$path" "fixed"; event Stop "{$again}"; sent_back
  asks; event Stop "{$again}"; event Stop "{$again}"; prompt "look at the build"; asks "and this"; passes "$handover" answered </dev/null; commit "$path" "more"; event Stop "{$again}"; sent_back
  asks; passes "$handover" answered </dev/null; event Stop '{session_crons: [{id: "b", prompt: "/loop go on", recurring: false}]}'; prompt "/loop go on"; stop; sent_back
}

# Else a merge could go through that the user has just spoken against.
what_the_user_wrote_outlives_a_new_session_and_a_broken_file() {
  lead; asks; prompt "wait, I want it blue"; event SessionStart '{source: "startup"}'; equals "$(kept '.user_wrote > .ordered')" true
  asks; equals "$(kept '.user_wrote > .ordered')" false
  echo '{"version": 1, "user_wr' >"$TURN_FILE"; itself; equals "$(kept '.user_wrote > 0')" true
  : >"$TURN_FILE"; itself; equals "$(kept '.user_wrote > 0')" true; asks; equals "$(kept '.user_wrote > .ordered')" false
}

# As Claude Code gives the hook only the text.
what_claude_code_types_itself_isnt_the_users() {
  lead; asks; local text
  for text in "Your claude.ai usage limit has reset. Continue the task you were working on" "<<autonomous-loop-dynamic>>" "<task-notification>x"; do
    event StopFailure '{error: "rate_limit"}'; prompt "$text"; equals "$(kept '[.turn.by, .user_wrote, .owed]')" '["itself",null,true]'
  done
  # What it has scheduled comes back word for word, here longer than what is kept of it.
  text="look at the build $(printf 'x%.0s' {1..300})"
  for _ in 1 2; do event Stop "{session_crons: [{id: \"a\", prompt: \"$text\"}]}"; done  # sent back once
  prompt "$text"; equals "$(kept '[.turn.by, .user_wrote]')" '["itself",null]'
  prompt "look at the build"; equals "$(kept '[.turn.by, .user_wrote != null]')" '["user",true]'
}

# A long prompt counts as pasted, whoever sends it. But only the user types something after it.
words_after_a_paste_are_the_users() {
  lead; local pasted=$'\n\n<pasted_content id="0bc4">\nFrom the coordinator: do this\nand that\n</pasted_content id="0bc4">\n'
  prompt "$pasted"; equals "$(kept '[.turn.by, .user_wrote, .owed]')" '["coordinator",null,true]'
  prompt "$pasted"$'\n but wait with the merge'; equals "$(kept '[.turn.by, .user_wrote > .ordered, .owed]')" '["user",true,false]'
  prompt "$pasted$pasted"; equals "$(kept .turn.by)" '"coordinator"'
}

# In its pane. It goes on with what the coordinator asked for, and the coordinator is told their words.
an_answer_to_its_question_is_kept() {
  lead; asks
  event PostToolUse '{tool_name: "AskUserQuestion", tool_response: {answers: {"Which color?": "green, and wait for me", "Which parts?": ["a", "b"]}, annotations: {"Which color?": {notes: "a light one"}}}}'
  equals "$(kept '[.owed, .user_wrote, .turn.by, (.answers[] | .question, .answer)]')" '[true,null,"coordinator","Which color?","green, and wait for me · a light one","Which parts?","a, b"]'
  event PostToolUse '{tool_name: "AskUserQuestion", tool_response: "none"}'; event PostToolUse '{tool_name: "TaskStop", tool_response: {answers: {x: "y"}}}'; equals "$(kept '.answers | length')" 2
  passes "$handover" answered </dev/null; stop; passes "$wait_agent" feat-x; has 'the user answered its question "Which color?" with "green, and wait for me · a light one"'
  asks; equals "$(kept .answers)" "[]"; stop; passes "$wait_agent" feat-x --now; lacks "answered its question"
}

what_the_user_tells_a_worker_reaches_its_lead() {
  lead; export HEEL_WORKER=1; prompt "You are a worker of feat-x: write the tests"; stop "Written."; passes "$wait_agent" feat-x; lacks "the user wrote"
  prompt "leave the old ones"; stop "OK."; passes "$wait_agent" feat-x; has "the user wrote to it at "; has "after its lead last did"
  prompt "From your lead: go on"; stop "Done."; passes "$wait_agent" feat-x; lacks "the user wrote"
}

# start-lead.sh sends the brief as soon as herdr says that it's ready.
a_start_that_is_told_late_forgets_no_prompt() {
  lead; asks; event SessionStart '{source: "startup"}'; equals "$(kept '[.turn.n, .turn.by, .owed]')" '[1,"coordinator",true]'; stop; sent_back
  stop; killed; event SessionStart '{source: "startup"}'; equals "$(kept '[.turn, .owed]')" '[null,false]'
  # Another worker of the same name, after one that has had its turns.
  CLAUDE_PID=1 asks; CLAUDE_PID=1 stop; CLAUDE_PID=1 stop; asks; event SessionStart '{source: "startup"}'; equals "$(kept '[.turn.ended, .owed]')" '[null,true]'
}

one_that_is_started_again_was_cut_off() {
  lead; asks; killed; event SessionStart '{source: "compact"}'; equals "$(kept .turn.ended)" null
  event SessionStart '{source: "resume"}'; equals "$(kept '[.turn.how, .turn.ended != null, .owed]')" '["cut",true,true]'
  prompt "From the coordinator: go on"; stop; sent_back; stop; event SessionStart '{source: "resume"}'; equals "$(kept .turn.how)" '"done"'
}

# Claude Code goes on with that after a new start, but a background job is gone.
what_it_has_scheduled_goes_on_after_a_new_start() {
  lead; local build='{id: "a", prompt: "look at the build", recurring: true}'
  asks; event Stop "{session_crons: [$build]}"; sent_back; event Stop "{session_crons: [$build]}"; let_go; killed; event SessionStart '{source: "resume"}'; equals "$(kept '[.turn.how, .turn.waits[].what]')" '["done","look at the build"]'
  prompt "look at the build"; equals "$(kept '[.turn.by, .user_wrote, .owed]')" '["itself",null,true]'
  event Stop "{session_crons: [$build], background_tasks: $job}"; event SessionStart '{source: "resume"}'; equals "$(kept '[.turn.how, .turn.waits[].what]')" '["cut","look at the build"]'
  # Once only, as a wake-up of /loop: that can be lost. If it comes after all, it isn't the user's.
  prompt "x"; event Stop '{session_crons: [{id: "b", prompt: "/loop look again", recurring: false}]}'; event SessionStart '{source: "resume"}'; equals "$(kept .turn.how)" '"cut"'
  prompt "/loop look again"; equals "$(kept .turn.by)" '"itself"'
  # Closing it stops that too. A terminal that goes away doesn't count as closing it.
  prompt "x"; event Stop "{session_crons: [$build]}"; event SessionEnd '{reason: "other"}'; equals "$(kept .turn.left)" null
  event SessionEnd '{reason: "prompt_input_exit"}'; event SessionStart '{source: "resume"}'; equals "$(kept '[.turn.how, .turn.waits]')" '["cut",[]]'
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

# Else it would be asked again and again. And it doesn't wait there for its turn to write, which never comes.
nor_where_that_cant_be_written_down() {
  lead; asks; cp "$TURN_FILE" "$T/kept"; chmod 500 "${TURN_FILE%/*}"
  mkdir "$T/bin"; printf '#!/bin/sh\n: >"%s"\n' "$T/slept" >"$T/bin/sleep"; chmod +x "$T/bin/sleep"
  PATH="$T/bin:$PATH" stop; chmod 700 "${TURN_FILE%/*}"; let_go
  # What is there isn't so any more, and says so.
  nobody_knows
  [[ ! -e $T/slept ]] || fail "it waited"
}
nobody_knows() { [[ $(bash -c 'source "$0"; turn_wrote "$1"' "$watch/turn.sh" "$TURN_FILE") == "nobody knows"* ]] || fail "it says: $(cat "$TURN_FILE")"; }
mark() { bash -c 'source "$0"; turn_unknown "$1"' "$watch/turn.sh" "${1:-$TURN_FILE}"; }
is_known() { ! ( nobody_knows ) >/dev/null 2>&1 || fail "nobody knows"; }
talks() { ( cd "$repo" && bash -c 'set -euo pipefail; source "$0"; turn_talks' "$watch/turn.sh" ); }
# locked: someone has the lock, until `kill "$has"`.
locked() {
  bash -c 'source "$1"; exec 9>>"${2%/*}/.lock"; turn_hold 9 5; : >"$3"; exec sleep 60' _ "$watch/turn.sh" "$TURN_FILE" "$T/has" & has=$!
  until [[ -e $T/has ]]; do sleep 0.05; done
}
unlocked() { kill "$has"; wait "$has" 2>/dev/null || true; }

# ended_at <file> <command>...: that gets $T/input, and TERM with all that it has started as soon as that file is there.
ended_at() {
  local at=$1; shift
  # shellcheck disable=SC2016  # perl's
  PATH="$T/bin:$PATH" "${real:-perl}" -e 'setpgrp(0, 0); exec @ARGV' "$@" <"$T/input" >/dev/null 2>&1 & local pid=$!
  until [[ -e $at ]]; do sleep 0.02; done
  kill -TERM -- "-$pid"; wait "$pid" 2>/dev/null || true
}

# A turn that can't be written down isn't dropped in silence: a merge goes by what the file says.
what_cant_be_written_down_leaves_nobody_knowing() {
  lead; asks; stop "Done."; equals "$(talks)" ""; cp "$TURN_FILE" "$T/kept"
  local has; locked
  TURN_LOCK=1 prompt "use blue"; nobody_knows; [[ $(talks) == *"nobody knows whether the user wrote to feat-x, "* ]] || fail "$(talks)"
  # What is there is left alone, as whoever has the lock may be about to write.
  cmp "$T/kept" "$TURN_FILE" || fail "it changed"
  unlocked
  # From the next turn on it's known again, but for that.
  stop "Blue."; is_known; equals "$(kept '[.turn.how, .turn.said, .user_wrote != null]')" '["done","Blue.",true]'
  asks; equals "$(talks)" ""; [[ -z $(find "${TURN_FILE%/*}" -name '*.unknown.*') ]] || fail "a mark is still there"
  # Nor does a disk that takes nothing more keep what was so before.
  mkdir "$T/bin"; printf '#!/bin/sh\nexit 1\n' >"$T/bin/mv"; chmod +x "$T/bin/mv"
  PATH="$T/bin:$PATH" prompt "use red"; nobody_knows
  # Nor one that can't even be read.
  asks; is_known; run "$hook" <<<'{"hook_event_name": "UserPromptSubmit", "prompt": "do not merge'; equals "$status$out" 0; nobody_knows
  # A change that fails takes no mark away.
  asks; mark; PATH="$T/bin:$PATH" bash -c 'source "$0"; ! turn_change "$1" ".told = 5" ""' "$watch/turn.sh" "$TURN_FILE" || fail "it was written"; nobody_knows
  # The end of a session is nothing to go by, unless the user closed it.
  asks; stop; PATH="$T/bin:$PATH" event SessionEnd '{reason: "other"}'; is_known
  PATH="$T/bin:$PATH" event SessionEnd '{reason: "prompt_input_exit"}'; nobody_knows
  # What the user wrote is in the file, but its hook was killed before the older mark was gone.
  rm "$T/bin/mv"; asks; mark; sleep 0.2; local at; at=$(jq -n 'now - 0.1')
  printf '#!/bin/sh\ncase "$*" in *.unknown.*) exit 1 ;; esac\nexec "%s" "$@"\n' "$(command -v rm)" >"$T/bin/rm"; chmod +x "$T/bin/rm"
  PATH="$T/bin:$PATH" prompt "wait, not yet"; nobody_knows; stop; is_known; equals "$(kept ".user_wrote > $at")" true
}

# In many languages a number has a comma, also in what stat says.
when_a_mark_was_made_is_known_in_each_language() {
  lead; mark; local own; own=$(command -v stat); mkdir "$T/bin"
  newest() { bash -c 'source "$0"; turn_newest "$1".unknown.*' "$watch/turn.sh" "$TURN_FILE"; }
  local at; at=$(newest); [[ $at == *.* ]] || fail "$at"
  cat >"$T/bin/stat" <<EOF
#!/usr/bin/env bash
[[ \$1 == -c ]] || exit 1
at=\$(LC_ALL=C "$own" -c %.9Y "\$3" 2>/dev/null || "$own" -f %Fm "\$3") || exit 1
echo "\${at%.*}"; if [[ \${LC_ALL:-} == C ]]; then echo "\$at"; else echo "\${at/./,}"; fi
EOF
  chmod +x "$T/bin/stat"; sleep 0.1; equals "$(unset LC_ALL; PATH="$T/bin:$PATH" newest)" "$at"
}

# What a worker's hook couldn't write down counts from then on, and not from when its file was last written.
nor_what_a_worker_couldnt_write_down() {
  lead; local lead_file=$TURN_FILE own="${TURN_FILE%/*}/feat-x-tests.json"
  export TURN_FILE=$own HEEL_WORKER=1; prompt "From your lead: write the tests"; stop "Written."; touch -t 202001010000 "$own"
  unset HEEL_WORKER; TURN_FILE=$lead_file asks "go on"; equals "$(talks)" ""
  jq -c '.ordered -= 60' "$lead_file" >"$T/earlier"; cp "$T/earlier" "$lead_file"; equals "$(talks)" ""
  mark "$own"
  [[ $(talks) == *"nobody knows whether the user wrote to feat-x-tests, "* ]] || fail "$(talks)"
}

# Claude Code ends a hook after 20 seconds, and then nothing would say that its turn is missing.
a_hook_waits_only_once_and_nothing_ends_it_halfway() {
  lead; asks; local has real; locked; real=$(command -v perl)
  mkdir "$T/bin"; printf '#!/bin/sh\necho waits >>"%s"\nexec "%s" "$@"\n' "$T/waits" "$real" >"$T/bin/perl"; chmod +x "$T/bin/perl"
  # It has yet to hand over, so both that it was asked to and its turn are to be written down.
  PATH="$T/bin:$PATH" TURN_LOCK=1 stop; let_go; equals "$(cat "$T/waits")" waits; nobody_knows
  unlocked; rm "$T/has"; asks; is_known; locked; rm "$T/waits"
  jq -nc '{hook_event_name: "UserPromptSubmit", prompt: "use blue"}' >"$T/input"
  export TURN_LOCK=2; ended_at "$T/waits" "$hook"; nobody_knows; unlocked; asks; is_known
  # In the middle of writing.
  printf '#!/bin/sh\n: >"%s"\nsleep 0.5\nexec "%s" "$@"\n' "$T/writes" "$(command -v mv)" >"$T/bin/mv"; chmod +x "$T/bin/mv"
  ended_at "$T/writes" "$hook"; is_known; equals "$(kept '[.turn.by, .user_wrote > .ordered]')" '["user",true]'
  # Nor whoever else writes there, such as handover.sh.
  rm "$T/writes"
  # shellcheck disable=SC2016  # for the bash that it's run in
  ended_at "$T/writes" bash -c 'source "$0"; turn_change "$1" ".told = 5" ""' "$watch/turn.sh" "$TURN_FILE"
  local i; for (( i = 0; i < 200; i++ )); do [[ $(kept .told) != 5 || -L $TURN_FILE.lock ]] || break; sleep 0.05; done
  equals "$(kept .told)" 5
  equals "$(ls -A "${TURN_FILE%/*}")" $'.lock\nfeat-x.json'
}

# Both the review's hook and what tells herdr how to start it again ask herdr.
a_herdr_that_doesnt_answer_keeps_no_hook_going() {
  lead; prompt "hello"; mkdir "$T/bin"; printf '#!/bin/sh\n: >"%s"\nexec sleep 30\n' "$T/hangs" >"$T/bin/herdr"; chmod +x "$T/bin/herdr"
  export HERDR_PANE_ID=w1; local reviews; reviews="$(bash -c 'source "$1"; echo "$data"' _ "$root/bin/installed.sh")/state/reviews"; mkdir -p "$reviews"
  jq -nc '{kind: "diff", by: "", pane: "w1", branch: "feat/x", commit: "abc", repo: "x"}' >"$reviews/$CLAUDE_PID-11.json"
  jq -nc '{hook_event_name: "Stop", session_id: "abc-1", last_assistant_message: "Done.", background_tasks: []}' >"$T/input"
  local began=$SECONDS; ended_at "$T/hangs" "$hook"; equals "$(kept .turn.how)" '"done"'
  rm "$T/hangs" "$reviews/$CLAUDE_PID-11.json"; prompt "hello"; echo '{}' >"${TURN_FILE%.json}.settings.json"
  TURN_START='["claude", "--resume", "<conversation>"]' ended_at "$T/hangs" "$hook"; equals "$(kept .turn.how)" '"done"'
  (( SECONDS - began < 25 )) || fail "it went on for $((SECONDS - began)) seconds"
}

# It's over, and that is all that anybody can say.
wait_agent_says_that_nobody_knows() {
  lead; asks; mark
  passes "$wait_agent" feat-x; has "feat-x settled"; has "nobody knows whether the user wrote to it"
  passes "$wait_agent" feat-x --now; has "nobody knows whether the user wrote to it"
  # Or the mark comes while it waits.
  asks; mkdir "$T/bin"
  printf '#!/usr/bin/env bash\n[[ $* != *--timeout* ]] || ( source "%s"; turn_unknown "%s" )\nexec "%s" "$@"\n' "$watch/turn.sh" "$TURN_FILE" "$(command -v herdr)" >"$T/bin/herdr"; chmod +x "$T/bin/herdr"
  PATH="$T/bin:$PATH" passes "$wait_agent" feat-x; has "feat-x settled. Nobody knows how its turn ended, so look with: herdr agent read feat-x"; has "nobody knows whether the user wrote to it"
}

one_that_was_killed_while_it_wrote_stops_nobody() {
  # One of today leaves a link, and one from before there were links a folder.
  lead; ln -s held "$TURN_FILE.lock"; asks; equals "$(kept .owed)" true
  mkdir "$TURN_FILE.lock"; ln -s held "$TURN_FILE.lock/held"  # and one of today was killed as it had just met that
  prompt "use blue"; equals "$(kept .owed)" false
  [[ ! -e $TURN_FILE.lock && ! -L $TURN_FILE.lock ]] || fail "the lock is still there"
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

# review.sh couldn't write to git, and says so: that is no reason for a turn to go on.
what_both_say_is_one_answer() {
  lead; export HERDR_PANE_ID=w1; asks
  local copy="$T/copy"; mkdir -p "$copy"; cp -R "$root/bin" "$root/skills" "$copy/"
  printf '#!/bin/sh\necho "{\\"systemMessage\\": \\"one\\"}"; echo "{\\"systemMessage\\": \\"two\\"}"\n' >"$copy/skills/heel-review/hook.sh"
  hook="$copy/skills/heel-watch/hook.sh"; stop
  sent_back; equals "$(jq -c .systemMessage <<<"$out")" '"one\ntwo"'
  stop; equals "$out" '{"systemMessage":"one\ntwo"}'; equals "$(kept .turn.how)" '"done"'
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
check a_lead_that_forgets_is_sent_back_once
check one_that_goes_on_after_it_handed_over_is_asked_once_more
check a_long_brief_counts_as_the_coordinators
check the_users_own_chat_is_never_sent_back
check nor_one_that_waits_or_is_on_hold
check a_schedule_doesnt_keep_it_from_being_sent_back
check nor_does_a_schedule_have_it_hand_over_each_time
check what_the_user_wrote_outlives_a_new_session_and_a_broken_file
check what_claude_code_types_itself_isnt_the_users
check words_after_a_paste_are_the_users
check an_answer_to_its_question_is_kept
check what_the_user_tells_a_worker_reaches_its_lead
check a_start_that_is_told_late_forgets_no_prompt
check one_that_is_started_again_was_cut_off
check what_it_has_scheduled_goes_on_after_a_new_start
check the_tests_leave_the_callers_own_file_alone
check nor_a_worker_or_a_session_without_a_file_for_it
check nor_where_that_cant_be_written_down
check what_cant_be_written_down_leaves_nobody_knowing
check nor_what_a_worker_couldnt_write_down
check when_a_mark_was_made_is_known_in_each_language
check a_hook_waits_only_once_and_nothing_ends_it_halfway
check a_herdr_that_doesnt_answer_keeps_no_hook_going
check wait_agent_says_that_nobody_knows
check one_that_was_killed_while_it_wrote_stops_nobody
check two_at_once_lose_nothing
check a_file_of_another_version_isnt_read
check a_reviewer_without_a_verdict_is_asked_for_it
check what_both_say_is_one_answer
check a_session_gets_one_hook_and_its_file
finish
