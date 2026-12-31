#!/usr/bin/env bash
# Claude Code's hook for coordinators, and only for them: agents/claude-starts.rs puts it in the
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
case ${BASH_SOURCE[0]} in
  */*) dashboard="${BASH_SOURCE[0]%/*}/../dashboard" ;;
  *) dashboard="../dashboard" ;;
esac

# guards <program>: gives it the call, and Claude its answer. Fails if it can't do that, such as one from before the guard was in it.
# ulimit: seconds of work, so that a command that sends it round in circles never holds a coordinator up.
guards() { [[ -f $1 && -x $1 ]] && (ulimit -t 3; exec "$1" guard 2>/dev/null); }

# Claude waits for this before each tool. So if there is only one program, as wherever fetch.sh gets it, that one does it: to work out
# which one belongs to this commit, as binary.sh does, takes longer than all the rest. After a `git pull` that changed the program, the
# one from before holds the coordinator to its role until the new one has come. fetch.sh removes it only then.
all=("$dashboard"/bin/heel-*)
if [[ ${#all[@]} -eq 1 ]] && guards "${all[0]}"; then exit 0; fi

# There are several, as in a clone that builds its own, or none that can do it.
# shellcheck source=dashboard/binary.sh
if source "$dashboard/binary.sh" 2>/dev/null; then
  if [[ -x $program ]]; then guards "$program"; exit 0; fi  # never 2, which refuses the tool
  fetch_later
fi
# Until that has come, the newest that can do it. One that can't hasn't read anything yet.
while [[ ${#all[@]} -gt 0 ]]; do
  newest=""
  for at in "${!all[@]}"; do [[ -n $newest && ! ${all[at]} -nt ${all[newest]} ]] || newest=$at; done
  if guards "${all[newest]}"; then exit 0; fi
  unset "all[newest]"
done
exit 0
