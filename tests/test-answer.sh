#!/usr/bin/env bash
# skills/heel-watch/answer.sh
# shellcheck source=tests/lib.sh
source "$(dirname "$0")/lib.sh"

answer="$root/skills/heel-watch/answer.sh"
# asks: a lead with a question open, as the AskUserQuestion tool shows it.
asks() { agent w1 feat-x blocked; screen w1 $'Which one?\n❯ 1. Blue\n  2. Red\n\nEnter to select · ↑/↓ to navigate · Esc to\ncancel'; }
sent() { called "herdr agent prompt feat-x From the coordinator: the user answered your question"; called "Their answer: $1"; }
not_sent() { not_called "agent prompt"; }

closes_the_question_and_sends_the_answer() {
  asks
  passes "$answer" feat-x "blue, but darker"
  equals "$(grep -c 'send-keys feat-x esc' "$FAKE/calls")" 1
  sent "blue, but darker"
}

presses_esc_again_if_the_first_one_did_nothing() {
  asks; echo 1 >"$FAKE/esc-fails"
  passes "$answer" feat-x blue; sent blue
}

says_so_when_the_question_stays_open() {
  asks; echo 9 >"$FAKE/esc-fails"
  exits 1 "$answer" feat-x blue; has "didn't close"; not_sent
}

stops_if_something_else_comes_up_after_the_first_esc() {
  local next
  for next in $' Do you want to proceed?\n ❯ 1. Yes\n   2. No\n\n Esc to cancel · Tab to amend' \
    $'Which size?\n❯ 1. Small\n  2. Large\n\nEnter to select · ↑/↓ to navigate · Esc to cancel'; do
    rm -f "$FAKE/agents"; : >"$FAKE/calls"
    asks; echo 1 >"$FAKE/esc-fails"; echo "$next" >"$FAKE/next-screen"
    exits 1 "$answer" feat-x blue; has "no longer shows that question"
    equals "$(grep -c 'send-keys' "$FAKE/calls")" 1
    not_sent
  done
}

never_closes_an_approval() {
  agent w1 feat-x blocked
  screen w1 $'⏺ It said Enter to select.\n Do you want to proceed?\n ❯ 1. Yes\n   2. No\n\n Esc to cancel · Tab to amend'
  exits 1 "$answer" feat-x yes; has "waits on an approval"
  not_called "send-keys"; not_sent
}

an_idle_lead_just_gets_the_answer() {
  agent w1 feat-x idle
  passes "$answer" feat-x blue; not_called "send-keys"; not_called "I closed it"; sent blue
}

one_that_went_on_is_left_alone() {
  agent w1 feat-x working
  exits 1 "$answer" feat-x blue; has "isn't waiting on an answer"; not_sent
}

wrong_calls_are_refused() {
  exits 2 "$answer"; exits 2 "$answer" feat-x; exits 2 "$answer" feat-x ""
  exits 1 "$answer" feat-x blue; has "no live agent named feat-x"
}

check closes_the_question_and_sends_the_answer
check presses_esc_again_if_the_first_one_did_nothing
check says_so_when_the_question_stays_open
check stops_if_something_else_comes_up_after_the_first_esc
check never_closes_an_approval
check an_idle_lead_just_gets_the_answer
check one_that_went_on_is_left_alone
check wrong_calls_are_refused
finish
