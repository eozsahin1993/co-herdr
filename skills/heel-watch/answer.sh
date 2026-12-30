#!/usr/bin/env bash
# Pass the user's answer on to a lead that asked something, for when they ask
# you to, for example from the phone.
#
#   answer.sh <agent> '<the user's answer, in their words>'
#
# herdr refuses a prompt to a blocked agent. So this closes the question (in
# Claude Code with Esc), which ends that turn, and sends the answer as a prompt. It won't close
# anything but a question: Esc on an approval would deny it.
#
# The program does it: dashboard/src/answer/.
set -euo pipefail
# shellcheck source=dashboard/binary.sh
source "$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)/../../dashboard/binary.sh"
run_program answer "$@"
