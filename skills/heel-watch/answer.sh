#!/usr/bin/env bash
# Pass the user's answer on to a lead that asked something, for when they ask
# you to, for example from the phone.
#
#   answer.sh <agent> '<the user's answer, in their words>'
#
# herdr refuses a prompt to a blocked agent. So this closes the question (in
# Claude Code with Esc), which ends that turn, and sends the answer as a prompt. It won't close
# anything but a question: Esc on an approval would deny it.
set -euo pipefail

[[ $# -eq 2 && -n $1 && -n $2 ]] || { echo "usage: answer.sh <agent> '<answer>'" >&2; exit 2; }
agent=$1 answer=$2
# shellcheck source=agents/load.sh
source "$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)/../../agents/load.sh"
die() { echo "answer: $*" >&2; exit 1; }

status() { herdr agent get "$agent" | jq -er '.result.agent.agent_status'; }
# question: the options of the question it shows. Fails if it shows none, such as
# an approval.
question() {
  local screen
  screen=$(herdr agent read "$agent" --source visible) || return 1
  agent_question <<<"$screen"
}
# How a question looks, and which key closes it, depends on the agent.
use_agent_seen "$(herdr agent get "$agent" 2>/dev/null | jq -r '.result.agent.agent // empty')"

note=""
now=$(status) || die "no live agent named $agent"
case $now in
  blocked)
    asked=$(question) || die "$agent waits on an approval, not a question: the user has to answer that in its pane"
    # With vim keys on, the first Esc only leaves the text field. Look again
    # before each key: by then it may show something else.
    closed=false
    for _ in 1 2; do
      if [[ $(status) != blocked ]] || ! shown=$(question) || [[ $shown != "$asked" ]]; then
        die "$agent no longer shows that question, so nothing was sent: look with herdr agent read $agent"
      fi
      herdr agent send-keys "$agent" "$agent_close_question" >/dev/null
      if herdr agent wait "$agent" --until idle --until "done" --timeout "${ANSWER_WAIT_MS:-5000}" >/dev/null 2>&1; then closed=true; break; fi
    done
    $closed || die "the question of $agent didn't close: look with herdr agent read $agent"
    note=" I closed it only to get this to you; they didn't decline it." ;;
  idle|done) ;;
  *) die "$agent isn't waiting on an answer (it's $now): the user may have answered in its pane" ;;
esac
herdr agent prompt "$agent" "From the coordinator: the user answered your question through me.$note Their answer: $answer" >/dev/null
echo "$agent has the answer"
