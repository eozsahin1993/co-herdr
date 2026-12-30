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
without_the_program() {
  copy="$T/copy"; mkdir -p "$copy/dashboard"; cp -R "$root/agents" "$root/bin" "$root/skills" "$copy/"
  cp -R "$root"/dashboard/{*.sh,Cargo.*,src} "$copy/dashboard/"; hook="$copy/skills/heel-watch/hook.sh"
  export HEEL_FETCH_PAUSE=0 HEEL_PANES_URL="file://$T/none"
}
# again: its file is as it was kept, and nobody has asked for the program yet.
again() { rm -f "$TURN_FILE" "$TURN_FILE".unknown.* "$copy/dashboard/bin/failed"; cp "$T/kept" "$TURN_FILE"; }
without_the_program_nobody_knows_who_wrote() {
  lead; asks; cp "$TURN_FILE" "$T/kept"; local copy; without_the_program
  local one wrote='{"hook_event_name": "UserPromptSubmit", "prompt": "wait"}'
  # What it wouldn't have written down either changes nothing.
  for one in '{"hook_event_name": "SessionEnd", "reason": "other"}' '{"hook_event_name": "Stop", "agent_id": "a"}' '{"hook_event_name": "PostToolUse", "tool_name": "TaskStop"}'; do
    again; exits 1 "$hook" <<<"$one"; is_known; cmp "$T/kept" "$TURN_FILE" || fail "it changed: $one"
  done
  for one in "$wrote" '{"hook_event_name": "PostToolUse", "tool_name": "AskUserQuestion"}' '{"hook_event_name": "SessionStart", "source": "clear"}' '{"hook_event_name": "UserPromptSubmit"' "" \
    '{"hook_event_name": "UserPromptSubmit", "prompt": "From the coordinator: go on"}' '{"hook_event_name": "UserPromptSubmit", "prompt": "<task-notification>it ended"}' \
    '{"hook_event_name": "Stop", "last_assistant_message": "UserPromptSubmit"}' '{"hook_event_name": "SessionStart", "source": "resume"}' '{"hook_event_name": "SessionEnd", "reason": "prompt_input_exit"}'; do
    again; exits 1 "$hook" <<<"$one"; nobody_knows "$one"; cmp "$T/kept" "$TURN_FILE" || fail "it changed: $one"
  done
  [[ $(talks) == *"nobody knows whether the user wrote to feat-x"* ]] || fail "$(talks)"
  again; rm "$TURN_FILE"; exits 1 "$hook" <<<"$wrote"; nobody_knows "without a file"
  again; HEEL_ONLY_IN=/nowhere exits 1 "$hook" <<<"$wrote"; is_known; cmp "$T/kept" "$TURN_FILE" || fail "it changed one that isn't its own"
  # Beside a session that a restart had cut off: it isn't woken into the old work, and what the user wrote meanwhile stays.
  again; jq -c '.cut = 5' "$T/kept" >"$TURN_FILE"; cp "$TURN_FILE" "$T/cut"; TURN_BEGUN_AFTER=0 exits 1 "$hook" begun <<<'{"hook_event_name": "SessionStart", "source": "resume"}'; cmp "$T/cut" "$TURN_FILE" || fail "it changed"
  passes "$hook" <<<"$wrote"; publish "$copy"; TURN_BEGUN_AFTER=0 passes "$hook" begun <<<'{"hook_event_name": "SessionStart", "source": "resume"}'; nobody_knows begun; lacks "started again"
  passes "$hook" <<<'{"hook_event_name": "Stop"}'; [[ $(talks) == *"the user wrote to it at"* ]] || fail "$(talks)"
  # Where it comes right away, what isn't the user's word is written down as ever.
  rm "$copy"/dashboard/bin/heel-*; again; passes "$hook" <<<'{"hook_event_name": "Stop"}'; has '"hookEventName":"Stop"'
  rm "$copy"/dashboard/bin/heel-*; again; passes "$hook" <<<"$wrote"; is_known; equals "$(kept '[.turn.n, .turn.by, .user_wrote > .ordered]')" '[1,"user",true]'
  # The coordinator's next word ends that, as ever.
  asks; equals "$(talks)" ""
}

# Until CI has published it, each session would ask for it at each event, and say each time that it isn't there.
without_the_program_it_asks_only_now_and_then() {
  lead; asks; cp "$TURN_FILE" "$T/kept"; local copy one stop='{"hook_event_name": "Stop"}'; without_the_program; mkdir "$T/bin"
  # shellcheck disable=SC2016  # for the script that it writes
  printf '#!/bin/sh\necho >>"%s"\nPATH=${PATH#*:}; exec curl "$@"\n' "$T/asked" >"$T/bin/curl"; chmod +x "$T/bin/curl"; export PATH="$T/bin:$PATH"
  asked() { equals "$(wc -l <"$T/asked" | tr -d ' ')" "$1"; }
  exits 1 "$hook" <<<"$stop"; has "it isn't published yet"; asked 1
  # What it can't write down leaves its mark as ever, above all a word of the user.
  for one in "$stop" '{"hook_event_name": "UserPromptSubmit", "prompt": "wait"}' '{"hook_event_name": "PostToolUse", "tool_name": "AskUserQuestion"}' ""; do
    rm -f "$TURN_FILE".unknown.*; is_known; passes "$hook" <<<"$one"; let_go; nobody_knows "$one"
  done
  rm "$TURN_FILE".unknown.*; passes "$hook" <<<'{"hook_event_name": "Stop", "agent_id": "a"}'; let_go; is_known; asked 1
  # Two minutes later, or for another version, it asks again.
  touch -t 200001010000 "$copy/dashboard/bin/failed"; exits 1 "$hook" <<<"$stop"; asked 2; passes "$hook" <<<"$stop"; asked 2
  # Nor does it wait until a clock that was set back has caught up.
  touch -t 203501010000 "$copy/dashboard/bin/failed"; exits 1 "$hook" <<<"$stop"; asked 3; passes "$hook" <<<"$stop"; asked 3
  echo "// new" >>"$copy/dashboard/src/main.rs"; exits 1 "$hook" <<<"$stop"; asked 4
  # What fetches it in the background goes by its own tries, and says too when one failed.
  fetches() { bash -c 'source "$1"; fetch_later; wait; ! fetch_failed || echo failed' _ "$copy/dashboard/binary.sh"; }
  equals "$(fetches)" failed; asked 5; equals "$(fetches)" failed; asked 5
  touch -t 203501010000 "$copy/dashboard/bin/tried"; equals "$(fetches)" failed; asked 6
  rm "$copy/dashboard/bin/tried"; publish "$copy"; equals "$(fetches)" ""; again; passes "$hook" <<<"$stop"; has '"hookEventName":"Stop"'
}

# The session ends, or Claude Code's time for a hook is over, while the program is still on its way.
a_hook_is_ended_while_it_gets_the_program() {
  lead; asks; cp "$TURN_FILE" "$T/kept"; local copy how began=$SECONDS its i; without_the_program; mkdir "$T/bin"; echo '{"hook_event_name": "Stop"}' >"$T/input"
  printf '#!/bin/sh\necho $$ >"%s.new"; mv "%s.new" "%s"\nexec sleep 30\n' "$T/hangs" "$T/hangs" "$T/hangs" >"$T/bin/curl"; chmod +x "$T/bin/curl"
  # The second time comes while it leaves its mark.
  printf '#!/bin/sh\nsleep 0.4\nexec "%s" "$@"\n' "$(command -v mktemp)" >"$T/bin/mktemp"; chmod +x "$T/bin/mktemp"
  # By itself, with all that it has started, and twice in a row. Then the download is over too.
  for how in alone=1 alone= again=0.2; do
    again; is_known; rm -f "$T/hangs"; ( export "${how?}"; ended_at "$T/hangs" "$hook" ); nobody_knows "$how"
    its=$(cat "$T/hangs"); for (( i = 0; i < 40; i++ )); do kill -0 "$its" 2>/dev/null || break; sleep 0.05; done
    ! kill -0 "$its" 2>/dev/null || fail "the download goes on: $how"
  done
  (( SECONDS - began < 20 )) || fail "it waited for the download"
  # Once the program is there, it writes that down by itself.
  rm "$T/bin/curl" "$T/bin/mktemp"; publish "$copy"; again; local has program; locked
  program=$(bash -c 'source "$1"; echo "$program"' _ "$copy/dashboard/binary.sh"); [[ ! -e $program ]] || fail "it's there"
  "$hook" <"$T/input" >"$T/answer" 2>&1 & its=$!
  until [[ -x $program ]]; do sleep 0.05; done; sleep 0.7
  kill -TERM "$its"; sleep 0.2; unlocked; wait "$its" || fail "it failed" "$(cat "$T/answer")"
  is_known; equals "$(kept .asked)" 1; [[ $(cat "$T/answer") == *'"hookEventName":"Stop"'* ]] || fail "$(cat "$T/answer")"
}

# Then too it's ended as with the program there from the start: what it asks goes on, and what it has written down counts.
one_that_got_the_program_is_ended_as_ever() {
  lead; asks; cp "$TURN_FILE" "$T/kept"; local copy its; without_the_program; publish "$copy"; mkdir "$T/bin"
  # On hold, a lead isn't sent back. The hook alone is ended while the program asks git for that.
  git config branch.feat/x.coordHold true
  printf '#!/bin/sh\ncase "$*" in *coordHold*) : >"%s"; sleep 0.7 ;; esac\nexec "%s" "$@"\n' "$T/asks" "$(command -v git)" >"$T/bin/git"; chmod +x "$T/bin/git"
  echo '{"hook_event_name": "Stop"}' >"$T/input"; alone=1 ended_at "$T/asks" "$hook"; is_known; equals "$(kept '[.asked, .turn.how]')" '[null,"done"]'
  # And while herdr, which is told how to start it again, gives no answer.
  rm "$T/bin/git" "$copy"/dashboard/bin/heel-*; again; printf '#!/bin/sh\necho $$ >"%s"\nexec sleep 30\n' "$T/hangs" >"$T/bin/herdr"; chmod +x "$T/bin/herdr"
  echo '{"hook_event_name": "Stop", "session_id": "abc-1"}' >"$T/input"; echo '{}' >"${TURN_FILE%.json}.settings.json"
  HERDR_PANE_ID=w1 TURN_START='["claude", "--resume", "<conversation>"]' alone=1 ended_at "$T/hangs" "$hook"; is_known; equals "$(kept .turn.how)" '"done"'
  its=$(cat "$T/hangs"); sleep 0.1; ! kill -0 "$its" 2>/dev/null || fail "what it asks herdr goes on"
}

# At the very moment at which the download begins, when the hook doesn't have its number yet.
a_hook_is_ended_as_the_download_begins() {
  lead; asks; local copy; without_the_program; mkdir "$T/bin"
  printf '#!/bin/sh\necho $$ >"%s"\nexec sleep 30\n' "$T/hangs" >"$T/bin/curl"; chmod +x "$T/bin/curl"
  # shellcheck disable=SC2016  # for the hook's own bash
  echo 'trap '\''[[ $BASH_COMMAND != "pid=\$!" ]] || { : >"$ENDED"; kill -TERM $$; }'\'' DEBUG' >"$T/env"
  # Its answer goes to a file, as a download that goes on would keep a pipe open.
  ! ENDED="$T/ended" BASH_ENV="$T/env" PATH="$T/bin:$PATH" "$hook" <<<'{"hook_event_name": "Stop"}' >"$T/answer" 2>&1 || fail "it didn't fail"
  [[ -e $T/ended ]] || fail "it wasn't ended then"
  nobody_knows; sleep 1; [[ ! -e $T/hangs ]] || ! kill "$(cat "$T/hangs")" 2>/dev/null || fail "the download goes on"
}

# A review ends without the program too, as heel-review's hook.sh says it, and that comes before the download.
without_the_program_a_review_ends_first() {
  lead; export HEEL_WORKER=1 HERDR_PANE_ID=w2; asks; local copy reviews one; without_the_program
  a_review w2 w1; echo "Review $CLAUDE_PID-11:" >"$T/chat.jsonl"
  mkdir "$T/bin"; printf '#!/bin/sh\nexec sleep 30\n' >"$T/bin/curl"; chmod +x "$T/bin/curl"
  local began=$SECONDS file=$TURN_FILE
  for one in "$TURN_FILE" ""; do
    jq -c '.ended = null' "$reviews/$CLAUDE_PID-11.json" >"$T/again"; cp "$T/again" "$reviews/$CLAUDE_PID-11.json"
    PATH="$T/bin:$PATH" REVIEW_WAITS=1 TURN_FILE=$one passes "$hook" <<<"{\"hook_event_name\": \"Stop\", \"last_assistant_message\": \"verdict: ok\", \"transcript_path\": \"$T/chat.jsonl\"}"
    has "does not count"; equals "$(jq -r 'keys[]' <<<"$out")" systemMessage
  done
  (( SECONDS - began < 10 )) || fail "it waited for the download"; TURN_FILE=$file nobody_knows "a review that ended"
  # Also if it couldn't be had just now.
  couldnt_be_had
  jq -c '.ended = null' "$T/again" >"$reviews/$CLAUDE_PID-11.json"; rm "$TURN_FILE".unknown.*
  PATH="$T/bin:$PATH" REVIEW_WAITS=1 passes "$hook" <<<"{\"hook_event_name\": \"Stop\", \"last_assistant_message\": \"verdict: ok\", \"transcript_path\": \"$T/chat.jsonl\"}"
  has "does not count"; nobody_knows "a review that ended, without asking for it"
}

# couldnt_be_had: somebody has just tried in vain to get the program of $copy.
couldnt_be_had() { mkdir -p "$copy/dashboard/bin"; bash -c 'source "$1"; echo "$program_key" >"$program_dir/bin/failed"; fetch_failed' _ "$copy/dashboard/binary.sh" || fail "it can be had"; }

# Within two minutes after that it's there to be had. What comes only once doesn't wait for a next time.
what_comes_only_once_asks_for_the_program_at_once() {
  lead; asks; killed; cp "$TURN_FILE" "$T/kept"; local copy reviews its starts='{"hook_event_name": "SessionStart", "source": "resume", "session_id": "abc-1"}'
  without_the_program; publish "$copy"; couldnt_be_had
  # A lead that a restart has cut off goes on, with both hooks of its start at once.
  TURN_BEGUN_AFTER=3 "$hook" begun <<<"$starts" >"$T/answer" 2>&1 & its=$!
  passes "$hook" <<<"$starts"; is_known; status=0; wait "$its" || status=$?; equals "$status" 2; equals "$(kept '.cut != null')" true
  # So does a coordinator, which has only the second one.
  rm "$copy"/dashboard/bin/heel-*; couldnt_be_had
  reviews="$(bash -c 'source "$1"; echo "$data"' _ "$root/bin/installed.sh")/state"; mkdir -p "$reviews/back"; : >"$reviews/back/$CLAUDE_PID"
  TURN_FILE="" TURN_BEGUN_AFTER=0 TURN_START='["heel", "resume", "app-coord", "--back", "<conversation>"]' exits 2 "$hook" begun <<<"$starts"; has "restarted"
  # A reviewer has ended: its verdict counts, and so does the end of the turn.
  rm "$copy"/dashboard/bin/heel-*; again; couldnt_be_had; export HEEL_WORKER=1 HERDR_PANE_ID=w2; asks
  a_review w2 w1; echo "Review $CLAUDE_PID-11:" >"$T/chat.jsonl"
  passes "$hook" <<<"{\"hook_event_name\": \"Stop\", \"last_assistant_message\": \"verdict: ok\", \"transcript_path\": \"$T/chat.jsonl\"}"
  lacks "does not count"; is_known; equals "$(kept .turn.how)" '"done"'
}

# What the user wrote isn't lost either if the session ends while hook.sh still looks for the program.
nothing_ends_it_before_the_program_runs() {
  lead; asks; mkdir "$T/bin"; printf '#!/bin/sh\n: >"%s"\nsleep 0.5\nexec "%s" "$@"\n' "$T/looks" "$(command -v git)" >"$T/bin/git"; chmod +x "$T/bin/git"
  echo '{"hook_event_name": "UserPromptSubmit", "prompt": "use blue"}' >"$T/input"
  ended_at "$T/looks" "$hook"; is_known; equals "$(kept '[.turn.by, .user_wrote > .ordered]')" '["user",true]'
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

# Else it would be asked again and again. And it doesn't wait there for its turn to write, which never comes.
nor_where_that_cant_be_written_down() {
  lead; asks; chmod 500 "${TURN_FILE%/*}"; local began=$SECONDS
  TURN_LOCK=60 stop; chmod 700 "${TURN_FILE%/*}"; let_go
  # What is there isn't so any more, and says so.
  nobody_knows
  (( SECONDS - began < 30 )) || fail "it waited"
}
nobody_knows() { [[ $(bash -c 'source "$0"; turn_wrote "$1"' "$watch/turn.sh" "$TURN_FILE") == "nobody knows"* ]] || fail "it's known, after: ${1:-}" "$(cat "$TURN_FILE")"; }
# writes: a script that isn't in the program yet writes there, such as wait-agent.sh.
writes() { bash -c 'source "$0"; turn_change "$1" ".told = 5" ""' "$watch/turn.sh" "$TURN_FILE"; }
is_known() { ! ( nobody_knows ) >/dev/null 2>&1 || fail "nobody knows"; }
# talks: what may-merge.sh says of what the user wrote to a lead or its workers.
talks() {
  local said; said=$(cd "$repo" && "$watch/may-merge.sh" feat/x feat/x 2>&1) || true
  # Else it didn't come to that, and nothing would mean nothing.
  [[ $said == *"no open pull request from feat/x"* ]] || fail "it stopped before that" "$said"
  grep -E "the user wrote to|nobody knows whether the user wrote to" <<<"$said" || true
}
# locked: someone has the lock, until `kill "$has"`.
locked() {
  bash -c 'source "$1"; exec 9>>"${2%/*}/.lock"; turn_hold 9 5; : >"$3"; exec sleep 60' _ "$watch/turn.sh" "$TURN_FILE" "$T/has" & has=$!
  until [[ -e $T/has ]]; do sleep 0.05; done
}
unlocked() { kill "$has"; wait "$has" 2>/dev/null || true; }
# full <event> [<jq object>]: the hook gets that on a disk that has room for a new name, but for nothing in it.
full() {
  jq -nc --arg name "$1" "{hook_event_name: \$name} + ${2:-{\}}" >"$T/input"
  # shellcheck disable=SC2016  # for the bash that it's run in
  passes bash -c 'trap "" XFSZ; ulimit -f 0; exec "$0" <"$1"' "$hook" "$T/input"
}

# a_review <pane that is asked> <pane that asked>: one that this process began.
a_review() {
  reviews="$(bash -c 'source "$1"; echo "$data"' _ "$root/bin/installed.sh")/state/reviews"; mkdir -p "$reviews"
  jq -nc --arg by "$1" --arg pane "$2" '{kind: "diff", by: $by, pane: $pane, branch: "feat/x", commit: "abc", repo: "x"}' >"$reviews/$CLAUDE_PID-11.json"
}

# ended_at <file> <command>...: that gets $T/input, and TERM with all that it has started as soon as that file is there. With $again it
# gets that once more, so many seconds later. With $alone it gets it first without the rest.
ended_at() {
  local at=$1; shift
  # shellcheck disable=SC2016  # perl's
  PATH="$T/bin:$PATH" perl -e 'setpgrp(0, 0); exec @ARGV' "$@" <"$T/input" >/dev/null 2>&1 & local pid=$!
  local i; for (( i = 0; i < 1000; i++ )); do [[ ! -e $at ]] || break; sleep 0.02; done
  if (( i == 1000 )); then kill -TERM -- "-$pid" 2>/dev/null || true; fail "it never came to $at"; fi
  if [[ -n ${alone:-} ]]; then kill -TERM "$pid"; wait "$pid" 2>/dev/null || true; fi
  kill -TERM -- "-$pid" 2>/dev/null || true
  if [[ -n ${again:-} ]]; then sleep "$again"; kill -TERM -- "-$pid" 2>/dev/null || true; fi
  wait "$pid" 2>/dev/null || true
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
  full UserPromptSubmit '{prompt: "use red"}'; nobody_knows
  # Nor one that can't even be read.
  asks; is_known; run "$hook" <<<'{"hook_event_name": "UserPromptSubmit", "prompt": "do not merge'; equals "$status$out" 0; nobody_knows
  # A change that fails takes no mark away.
  mkdir "$T/bin"; printf '#!/bin/sh\nexit 1\n' >"$T/bin/mv"; chmod +x "$T/bin/mv"
  asks; mark; full UserPromptSubmit '{prompt: "From the coordinator: go on"}'; nobody_knows
  asks; mark; PATH="$T/bin:$PATH" bash -c 'source "$0"; ! turn_change "$1" ".told = 5" ""' "$watch/turn.sh" "$TURN_FILE" || fail "it was written"; nobody_knows
  # The end of a session is nothing to go by, unless the user closed it.
  asks; stop; full SessionEnd '{reason: "other"}'; is_known
  full SessionEnd '{reason: "prompt_input_exit"}'; nobody_knows
  # What the user wrote is in the file, but its hook was killed before the older mark was gone.
  asks; mark; local at old; old=$(find "${TURN_FILE%/*}" -name '*.unknown.*'); touch -r "$old" "$T/then"; sleep 0.2; at=$(jq -n 'now - 0.1')
  prompt "wait, not yet"; is_known; : >"$old"; touch -r "$T/then" "$old"; nobody_knows; stop; is_known; equals "$(kept ".user_wrote > $at")" true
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
  lead; asks; local has; locked; local began=$SECONDS
  # It has yet to hand over, so both that it was asked to and its turn are to be written down.
  TURN_LOCK=5 stop; let_go; nobody_knows; (( SECONDS - began < 10 )) || fail "it waited more than once"
  unlocked; rm "$T/has"; prompt "hello"; is_known; locked
  # The review's hook asks herdr, so it's known then that this one has begun.
  mkdir "$T/bin"; printf '#!/bin/sh\n: >"%s"\nexec sleep 30\n' "$T/hangs" >"$T/bin/herdr"; chmod +x "$T/bin/herdr"
  a_review "" w1; export HERDR_PANE_ID=w1
  jq -nc '{hook_event_name: "Stop", last_assistant_message: "Done.", background_tasks: []}' >"$T/input"
  TURN_LOCK=2 again=0.7 ended_at "$T/hangs" "$hook"; nobody_knows; unlocked; prompt "hello"; is_known; rm "$T/hangs"
  # That review is over, as it's written down before herdr is asked.
  a_review "" w1; again=0 ended_at "$T/hangs" "$hook"; is_known; equals "$(kept .turn.how)" '"done"'
  # Nor whoever else writes there, such as wait-agent.sh, in the middle of it.
  printf '#!/bin/sh\n: >"%s"\nsleep 0.5\nexec "%s" "$@"\n' "$T/writes" "$(command -v mv)" >"$T/bin/mv"; chmod +x "$T/bin/mv"
  # shellcheck disable=SC2016  # for the bash that it's run in
  ended_at "$T/writes" bash -c 'source "$0"; turn_change "$1" ".told = 5" ""' "$watch/turn.sh" "$TURN_FILE"
  local i; for (( i = 0; i < 200; i++ )); do [[ $(kept .told) != 5 || -L $TURN_FILE.lock ]] || break; sleep 0.05; done
  equals "$(kept .told)" 5
  equals "$(ls -A "${TURN_FILE%/*}")" $'.lock\nfeat-x.json'
}

# Both the review's hook and what tells herdr how to start it again ask herdr.
a_herdr_that_doesnt_answer_keeps_no_hook_going() {
  lead; prompt "hello"; mkdir "$T/bin"; printf '#!/bin/sh\n: >"%s"\nexec sleep 30\n' "$T/hangs" >"$T/bin/herdr"; chmod +x "$T/bin/herdr"
  export HERDR_PANE_ID=w1; local reviews; a_review "" w1
  jq -nc '{hook_event_name: "Stop", session_id: "abc-1", last_assistant_message: "Done.", background_tasks: []}' >"$T/input"
  local began=$SECONDS; ended_at "$T/hangs" "$hook"; equals "$(kept .turn.how)" '"done"'
  rm "$T/hangs" "$reviews/$CLAUDE_PID-11.json"; prompt "hello"; echo '{}' >"${TURN_FILE%.json}.settings.json"
  alone=1 TURN_START='["claude", "--resume", "<conversation>"]' ended_at "$T/hangs" "$hook"; equals "$(kept .turn.how)" '"done"'
  (( SECONDS - began < 25 )) || fail "it went on for $((SECONDS - began)) seconds"
}

# It's over, and that is all that anybody can say.
wait_agent_says_that_nobody_knows() {
  lead; asks; mark
  passes "$wait_agent" feat-x; has "feat-x settled"; has "nobody knows whether the user wrote to it"
  passes "$wait_agent" feat-x --now; has "nobody knows whether the user wrote to it"; has "feat-x has a hook, but that couldn't write down how its last turn went"; lacks "no hook"
  # It may have ended before this began, so nobody waits for its next turn.
  passes "$wait_agent" feat-x --next; has "feat-x settled"; has "nobody knows whether the user wrote to it"
  # Or the mark comes while it waits.
  asks; mkdir "$T/bin"
  printf '#!/usr/bin/env bash\n[[ $* != *--timeout* ]] || ( source "%s"; turn_unknown "%s" )\nexec "%s" "$@"\n' "$watch/turn.sh" "$TURN_FILE" "$(command -v herdr)" >"$T/bin/herdr"; chmod +x "$T/bin/herdr"
  PATH="$T/bin:$PATH" passes "$wait_agent" feat-x; has "feat-x settled. Nobody knows how its turn ended, so look with: herdr agent read feat-x"; has "nobody knows whether the user wrote to it"
  # A job of its own that still runs is waited for, as without a mark.
  asks; mark; claude_screen w1 "" "⏵⏵ auto mode on · 1 shell · ↓ to manage"
  WAIT_LOOK_MS=1 WAIT_DEAD=0.1 "$wait_agent" feat-x >"$T/waits" 2>&1 & local waits=$!
  sleep 2; kill -0 "$waits" 2>/dev/null || fail "it didn't wait for the job" "$(cat "$T/waits")"
  claude_screen w1 "" "⏵⏵ auto mode on"; asks; stop "The job is through."; stop "The job is through."
  wait "$waits" || fail "it failed" "$(cat "$T/waits")"; [[ $(cat "$T/waits") == "feat-x settled"* ]] || fail "$(cat "$T/waits")"
  # One that goes on without the hook has none, mark or not.
  asks; stop; stop; jq -c '.pid_began = "earlier"' "$TURN_FILE" >"$T/other"; cp "$T/other" "$TURN_FILE"; mark
  passes "$wait_agent" feat-x --now; has "feat-x has no hook now"; has "nobody knows whether the user wrote to it"
  # So its next turn is waited for, as ever: the fake says then that it's gone.
  exits 1 "$wait_agent" feat-x --next; has "feat-x gone"
}

# It handed over in the very turn whose beginning was lost.
a_handover_after_a_lost_prompt_counts() {
  lead; asks; stop; mark; passes "$handover" answered </dev/null; is_known; stop "Here is the list."
  passes "$wait_agent" feat-x; has "feat-x answered"; lacks "doesn't count"; has "the user wrote to it at"
  # Not for the next one.
  prompt "and in blue?"; stop "Blue."; passes "$wait_agent" feat-x; has "feat-x settled"; has "it had handed over at"
}

# On a computer with neither, whoever writes in shell says so at once. The hook needs none of them.
without_perl_and_flock_it_says_what_is_missing() {
  lead; asks; mkdir "$T/bin"; local name
  while IFS= read -r name; do ln -sf "$name" "$T/bin/"; done < <(for name in bash env jq git mkdir mktemp mv rm ln cat stat ps readlink dirname basename cksum cut sed tr sleep date; do command -v "$name"; done)
  local began=$SECONDS; PATH="$T/bin" exits 1 writes; has "it needs perl or flock"; (( SECONDS - began < 6 )) || fail "it waited"
  is_known; prompt "use blue"; equals "$(kept .turn.by)" '"user"'
}

# Else perl says so on each call, as bash does on Linux, whatever the script.
an_unknown_language_is_no_matter() { lead; asks; LC_ALL=xx_XX.UTF-8 LANG=xx_XX.UTF-8 passes writes; lacks "perl:"; equals "$(kept .told)" 5; }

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
  writes &
  wait
  equals "$(kept '[.version, .handover.state, .user_wrote != null, .turn.n, .told]')" '[1,"answered",true,1,5]'
}

a_file_of_another_version_isnt_read() {
  lead; asks; jq -c '.version = 2 | .turn.said = "new"' "$TURN_FILE" >"$T/new"; mv "$T/new" "$TURN_FILE"
  passes "$wait_agent" feat-x; equals "$(head -1 <<<"$out")" "feat-x settled"; lacks "new"
}

# The one hook: what the heel-review skill's says about a reviewer comes first, and that turn goes on.
a_reviewer_without_a_verdict_is_asked_for_it() {
  lead; export HEEL_WORKER=1 HERDR_PANE_ID=w2; asks
  local reviews; a_review w2 w1; echo "Review $CLAUDE_PID-11:" >"$T/chat.jsonl"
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
check nor_where_that_cant_be_written_down
check what_cant_be_written_down_leaves_nobody_knowing
check nor_what_a_worker_couldnt_write_down
check when_a_mark_was_made_is_known_in_each_language
check a_hook_waits_only_once_and_nothing_ends_it_halfway
check a_herdr_that_doesnt_answer_keeps_no_hook_going
check wait_agent_says_that_nobody_knows
check a_handover_after_a_lost_prompt_counts
check without_perl_and_flock_it_says_what_is_missing
check an_unknown_language_is_no_matter
check one_that_was_killed_while_it_wrote_stops_nobody
check two_at_once_lose_nothing
check a_file_of_another_version_isnt_read
check a_reviewer_without_a_verdict_is_asked_for_it
check without_the_program_a_review_ends_first
check without_the_program_it_asks_only_now_and_then
check what_comes_only_once_asks_for_the_program_at_once
check a_hook_is_ended_while_it_gets_the_program
check one_that_got_the_program_is_ended_as_ever
check a_hook_is_ended_as_the_download_begins
check nothing_ends_it_before_the_program_runs
check a_session_gets_one_hook_and_its_file
finish
