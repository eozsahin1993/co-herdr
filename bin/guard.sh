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
# hour. It's a reminder, not a security barrier: guard.awk reads the common ways a shell command
# changes a file, and docs/how-it-works.md says what it misses. In doubt, and whenever anything
# here fails, the tool runs.
set -uo pipefail
ulimit -t 3  # seconds of work: a command that sends guard.awk round in circles never holds a coordinator up
here=$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd) || exit 0
# shellcheck source=bin/installed.sh
source "$here/installed.sh"

# The event, the tool, its folder and the file it edits, a line each. Then the command or the message.
input=$(jq -rj '(.hook_event_name, .tool_name, .cwd, (.tool_input | .file_path? // .notebook_path?) | . // "" | tostring | gsub("\n"; " ") + "\n"),
  (.tool_input.command? // .prompt // "" | tostring)' 2>/dev/null) || exit 0
free="$data/state/yourself-${CLAUDE_CODE_SESSION_ID:-unknown}"

if [[ $input == UserPromptSubmit* ]]; then
  if [[ ${input#*$'\n'*$'\n'*$'\n'*$'\n'} =~ ^[[:space:]]*/(heel|${old_commands[0]})[[:space:]]+yourself([[:space:]]|$) ]]; then
    mkdir -p "$data/state" && echo $(($(date +%s) + 3600)) >"$free"
  fi
  exit 0
fi

if [[ -r $free ]]; then
  read -r until <"$free"
  if [[ $until =~ ^[0-9]+$ ]] && (( $(date +%s) < until )); then exit 0; fi
  rm -f "$free"
fi

# In bytes: faster, and no text is invalid.
found=$(LC_ALL=C awk -v old_command="${old_commands[0]}" -f "$here/guard.awk" <<<"$input" 2>/dev/null) || exit 0
if [[ $found == "merge "* ]]; then
  may=true
  for commit in ${found#merge }; do
    yes="$data/state/may-merge"
    # A stack is merged by its number: for that, any yes has to do.
    if [[ $commit =~ ^[0-9a-f]{40}$ ]]; then yes+="/$commit"; elif [[ $commit != any ]]; then yes=/nowhere; fi
    [[ -n $(find "$yes" -type f -mmin -10 2>/dev/null) ]] || may=false
  done
  ! $may || exit 0
  jq -nc '{hookSpecificOutput: {hookEventName: "PreToolUse", permissionDecision: "deny",
    permissionDecisionReason: "Merge only on a yes of the heel-watch skill'"'"'s may-merge.sh <branch> <the commit you checked>, right before, and with the option it gives: --match-head-commit <commit>. Run it in a command of its own. One from a fork is the user'"'"'s to merge, on GitHub."}}'
  exit 0
fi
[[ -n $found ]] || exit 0
jq -nc --arg found "$found" '{hookSpecificOutput: {hookEventName: "PreToolUse", permissionDecision: "deny",
  permissionDecisionReason: "A coordinator and its subagents make no changes (\($found)): give it to a lead, with the heel-kickoff skill. Scratch files go in /tmp."}}'
