#!/usr/bin/env bash
# Pass the user's answer on to a lead that asked something, for when they ask
# you to, for example from the phone.
#
#   answer.sh <agent> '<the user's answer, in their words>'
#
# herdr refuses a prompt to a blocked agent. So this closes the question with
# Esc, which ends that turn, and sends the answer as a prompt. It won't close
# anything but a question: Esc on an approval would deny it.
set -euo pipefail

[[ $# -eq 2 && -n $1 && -n $2 ]] || { echo "usage: answer.sh <agent> '<answer>'" >&2; exit 2; }
agent=$1 answer=$2
die() { echo "answer: $*" >&2; exit 1; }

status=$(herdr agent get "$agent" | jq -er '.result.agent.agent_status') || die "no live agent named $agent"
note=""
case $status in
  blocked)
    # A question's last lines say "Enter to select · ↑/↓ to navigate · Esc to cancel".
    footer=$(herdr agent read "$agent" --source visible | grep '[^[:space:]]' | tail -n 12 | tr -s '[:space:]' ' ' || true)
    if ! grep -qi 'enter to select' <<<"$footer" || grep -qiE 'do you want to proceed|tab to amend' <<<"$footer"; then
      die "$agent waits on an approval, not a question: the user has to answer that in its pane"
    fi
    # With vim keys on, the first Esc only leaves the text field.
    closed=false
    for _ in 1 2; do
      herdr agent send-keys "$agent" esc >/dev/null
      if herdr agent wait "$agent" --until idle --until "done" --timeout "${ANSWER_WAIT_MS:-5000}" >/dev/null 2>&1; then closed=true; break; fi
    done
    $closed || die "the question of $agent didn't close: look with herdr agent read $agent"
    note=" I closed it only to get this to you; they didn't decline it." ;;
  idle|done) ;;
  *) die "$agent isn't waiting on an answer (it's $status): the user may have answered in its pane" ;;
esac
herdr agent prompt "$agent" "From the coordinator: the user answered your question through me.$note Their answer: $answer" >/dev/null
echo "$agent has the answer"
