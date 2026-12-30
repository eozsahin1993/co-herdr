#!/usr/bin/env bash
# Claude Code's hook for coordinators, and only for them: agents/claude.sh puts it in the
# settings a coordinator is started or resumed with. It refuses changes to files, commits and
# pushes, and says to start a lead instead, so that a coordinator holds to its role. Its
# subagents are held to it too.
#
# It also refuses a merge that the heel-watch skill's may-merge.sh hasn't said yes to in the last ten
# minutes: that script looks for the review, the final check, CI and what the user said.
#
#   guard.sh     Claude Code runs this, with JSON on stdin: before each tool that can change a
#                file (PreToolUse), and with each message of the user (UserPromptSubmit)
#
# The way out is the user's: after they type `/heel yourself <task>`, nothing is refused for an
# hour. It's a reminder, not a security barrier: it reads the common ways a shell command
# changes a file, and docs/how-it-works.md says what it misses. In doubt, and whenever anything
# here fails, the tool runs.
#
# The program does it: dashboard/src/guard/.
set -uo pipefail
dashboard="${BASH_SOURCE[0]%/*}/../dashboard"

# Claude waits for this before each tool. So it takes the newest program that is there: to work out which one belongs to this commit, as
# binary.sh does, takes longer than all the rest. After a `git pull` that changed the program, the one from before holds the coordinator
# to its role until the new one has come. fetch.sh removes it only then.
newest=""
for program in "$dashboard"/bin/heel-*; do
  [[ ! -f $program || ! -x $program || ( -n $newest && ! $program -nt $newest ) ]] || newest=$program
done
# ulimit: seconds of work, so that a command that sends it round in circles never holds a coordinator up.
if [[ -n $newest ]] && (ulimit -t 3; exec "$newest" guard 2>/dev/null); then exit 0; fi

# There is none, or only one from before it could do this. It's fetched for the next time.
# shellcheck source=dashboard/binary.sh
source "$dashboard/binary.sh" 2>/dev/null && fetch_later
exit 0  # never 2, which refuses the tool
