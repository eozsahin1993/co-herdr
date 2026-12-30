#!/usr/bin/env bash
# skills/heel-watch/tell-agent.sh with the real hook, and what wait-agent.sh and answer.sh say then. The rest is tested in
# dashboard/src/tell_agent/tests/ and dashboard/src/hook/tests/orders.rs.
# shellcheck source=tests/lib.sh
source "$(dirname "$0")/lib.sh"
# shellcheck source=tests/turns.sh
source "$(dirname "$0")/turns.sh"

tell="$watch/tell-agent.sh"
# pane: what herdr types gets to the hook, as Claude Code does it with a prompt. The coordinator, which runs these, has no such file.
pane() {
  export ITS_FILE=$TURN_FILE ITS_HOOK=$hook; unset TURN_FILE; mkdir "$T/bin"
  # shellcheck disable=SC2016  # for the script that it writes
  printf '%s\n' '#!/usr/bin/env bash' 'if [[ "$1 $2" == "agent prompt" ]]; then' \
    '  [[ $4 != *slowly* ]] || { : >"$ITS_FILE.typing"; sleep 0.7; }' \
    '  jq -nc --arg text "$4" "{hook_event_name: \"UserPromptSubmit\", prompt: \$text}" | TURN_FILE=$ITS_FILE "$ITS_HOOK" >>"$ITS_FILE.given"' \
    'fi' "exec \"$root/tests/fakes/herdr\" \"\$@\"" >"$T/bin/herdr"
  chmod +x "$T/bin/herdr"; export PATH="$T/bin:$PATH"
}
its() { TURN_FILE=$ITS_FILE "$@"; }  # its hook does that
orders() { jq -c '[.orders[] | [.n, .kept // false, .read != null]]' "$ITS_FILE"; }

an_idle_lead_says_that_it_has_read_it() {
  lead; pane
  passes "$tell" feat-x "do it, please"; equals "$out" "feat-x has read it"
  called "herdr agent prompt feat-x From the coordinator: do it, please"
  equals "$(orders)" '[[1,false,true]]'; equals "$(jq -c '[.turn.by, .owed]' "$ITS_FILE")" '["coordinator",true]'
  passes "$tell" feat-x - <<<$'one\n\ntwo'; equals "$out" "feat-x has read it"
  equals "$(jq -r '.orders[-1].text' "$ITS_FILE")" $'From the coordinator: one\n\ntwo'
  TURN_FILE="$T/mine" passes "$tell" feat-x "go on"; called "herdr agent prompt feat-x From your lead: go on"
}

# Else its hook would take the first for lost, and give it that besides.
two_at_once_come_one_after_the_other() {
  lead; pane; "$tell" feat-x "slowly" >"$T/first" & local first=$!
  until [[ -e $ITS_FILE.typing ]]; do kill -0 "$first" 2>/dev/null || fail "it was never typed"; sleep 0.05; done
  equals "$(find "$T" -name "*.lock" -path "*/state/*" | sed 's|.*/||')" "tell-agent.feat-x.lock"  # another agent can be told something meanwhile
  passes "$tell" feat-x "and that"; equals "$out" "feat-x has read it"; wait "$first"; equals "$(cat "$T/first")" "feat-x has read it"
  equals "$(cat "$ITS_FILE.given")" ""; equals "$(orders)" '[[2,false,true]]'
}

one_that_doesnt_read_it_is_named() {
  lead; asks; stop; stop; unset TURN_FILE; export TELL_WAIT=0.2
  exits 1 "$tell" feat-x "do it"; has "tell-agent: it's typed into the pane of feat-x, but wasn't read so far"
  passes "$wait_agent" feat-x --now; has "it hasn't read what it was told at"; has '"From the coordinator: do it"'
}

a_blocked_one_gets_it_with_the_users_answer() {
  lead; asks; now_is blocked; pane
  passes "$tell" feat-x "use blue"; has "feat-x is blocked, so it's kept"; not_called "agent prompt"
  its event PostToolUse '{tool_name: "AskUserQuestion", tool_response: {answers: {"Which one?": "red"}}}'
  equals "$(jq -r .hookSpecificOutput.hookEventName <<<"$out")" PostToolUse
  [[ $(jq -r .hookSpecificOutput.additionalContext <<<"$out") == *$', and new to you:\nFrom the coordinator: use blue\n\n2. the user\'s answer that this comes with' ]] || fail "$out"
  equals "$(orders)" '[[1,true,true]]'
}

or_at_the_end_of_its_turn() {
  lead; asks; now_is blocked; pane; passes "$tell" feat-x "use blue"
  its stop; equals "$(jq -r .hookSpecificOutput.hookEventName <<<"$out")" Stop; has "From the coordinator: use blue"; lacks "handover.sh ready"
  its stop; sent_back; its stop; let_go
}

an_answer_goes_the_same_way() {
  lead; asks; now_is blocked; pane
  screen w1 $'Which one?\n❯ 1. Blue\n  2. Red\n\nEnter to select · ↑/↓ to navigate · Esc to\ncancel'
  passes "$watch/answer.sh" feat-x "blue"; equals "$out" "feat-x has the answer"
  equals "$(orders)" '[[1,false,true]]'; equals "$(cat "$ITS_FILE.given")" ""
  # What was kept for it is older than that.
  now_is blocked; passes "$tell" feat-x "use blue"
  screen w1 $'Which one?\n❯ 1. Blue\n  2. Red\n\nEnter to select · ↑/↓ to navigate · Esc to\ncancel'
  passes "$watch/answer.sh" feat-x "red"; equals "$out" "feat-x has the answer"
  [[ $(jq -r .hookSpecificOutput.additionalContext "$ITS_FILE.given") == *$', and new to you:\nFrom the coordinator: use blue\n\n2. told at '*', and in the prompt that this comes with. It begins with "From the coordinator: the user answered your question'* ]] || fail "$(cat "$ITS_FILE.given")"
}

wrong_calls_are_refused() {
  exits 2 "$tell"; exits 2 "$tell" feat-x; exits 2 "$tell" feat-x " "; exits 2 "$tell" feat-x a b; exits 2 "$tell" feat-x - </dev/null
  exits 1 "$tell" feat-x "do it"; has "no live agent named feat-x"
}

check an_idle_lead_says_that_it_has_read_it
check two_at_once_come_one_after_the_other
check one_that_doesnt_read_it_is_named
check a_blocked_one_gets_it_with_the_users_answer
check or_at_the_end_of_its_turn
check an_answer_goes_the_same_way
check wrong_calls_are_refused
finish
