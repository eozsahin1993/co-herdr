#!/usr/bin/env bash
# skills/heel-watch/answer.sh. The rest of it is in dashboard/src/answer/tests/.
# shellcheck source=tests/lib.sh
source "$(dirname "$0")/lib.sh"

answer="$root/skills/heel-watch/answer.sh"
# asks: a lead with a question open, as the AskUserQuestion tool shows it.
asks() { agent w1 feat-x blocked; screen w1 $'Which one?\n❯ 1. Blue\n  2. Red\n\nEnter to select · ↑/↓ to navigate · Esc to\ncancel'; }
sent() { called "herdr agent prompt feat-x From the coordinator: the user answered your question"; called "Their answer: $1"; }

closes_the_question_and_sends_the_answer() {
  asks
  passes "$answer" feat-x "blue, but darker"
  equals "$(grep -c 'send-keys feat-x esc' "$FAKE/calls")" 1
  sent "blue, but darker"
}

wrong_calls_are_refused() {
  exits 2 "$answer"; exits 2 "$answer" feat-x; exits 2 "$answer" feat-x ""
  exits 1 "$answer" feat-x blue; has "no live agent named feat-x"
}

check closes_the_question_and_sends_the_answer
check wrong_calls_are_refused
finish
