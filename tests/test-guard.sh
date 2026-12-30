#!/usr/bin/env bash
# bin/guard.sh, the hook that holds a coordinator to its role: that Claude Code gets its answer, and who gets it. All that it refuses and
# lets through is in dashboard/src/guard/tests/.
# shellcheck disable=SC2016,SC2088  # the commands are text here, with their $ and ~

# shellcheck source=tests/lib.sh
source "$(dirname "$0")/lib.sh"
export CLAUDE_CODE_SESSION_ID=s1
unset TMPDIR CLAUDE_CODE_TMPDIR
# shellcheck source=dashboard/binary.sh
source "$root/dashboard/binary.sh"

# The temp HOME and repo are in a temporary folder, where all is allowed. So these checks name made-up places instead.
# Never one in /home: a Mac looks for each of those on the network, and that takes a while.
app=/work/app
# hook <JSON>: what Claude Code gets back. Fails the check if it takes too long: an endless loop.
hook() {
  local before=$SECONDS
  local as=${home:-$HOME}
  HOME=$as XDG_CONFIG_HOME=$as/.config HEEL_ONLY_IN=${home:-$T} "$root/bin/guard.sh" <<<"$1" >"$T/reply" 2>"$T/errors" || fail "the hook ended with $?, for: $1"
  (( SECONDS - before < 3 )) || fail "the hook takes too long, for: $1"
  [[ ! -s $T/errors ]] || fail "the hook complained: $(cat "$T/errors")"
  out=$(cat "$T/reply")
}
bash_tool() { hook "$(jq -nc --arg command "$1" --arg cwd "${2:-$app}" '{hook_event_name: "PreToolUse", tool_name: "Bash", cwd: $cwd, tool_input: {command: $command}}')"; }
edit_tool() { hook "$(jq -nc --arg tool "$1" --arg file "$2" '{hook_event_name: "PreToolUse", tool_name: $tool, cwd: "/work/app", tool_input: (if $tool == "NotebookEdit" then {notebook_path: $file} else {file_path: $file} end)}')"; }
says() { hook "$(jq -nc --arg prompt "$1" '{hook_event_name: "UserPromptSubmit", cwd: "/work/app", prompt: $prompt}')"; }
is_refused() {
  [[ $(jq -r .hookSpecificOutput.permissionDecision <<<"$out" 2>/dev/null) == deny ]] || fail "went through: $1"
  has "heel-kickoff"
  [[ $(jq -r .hookSpecificOutput.permissionDecisionReason <<<"$out") != *$'\n'* ]] || fail "more than one line"
}
refused() { local c; for c in "$@"; do bash_tool "$c"; is_refused "$c"; done; }
allowed() { local c; for c in "$@"; do bash_tool "$c"; [[ -z $out ]] || fail "refused: $c" "$out"; done; }

it_refuses_changes() {
  edit_tool Edit /work/app/a.md; is_refused Edit; has "Edit /work/app/a.md"
  refused 'rm a' 'git commit -m x' $'cat > "src/a b.ts" <<EOF\nhi\nEOF'
  edit_tool Write /tmp/x/brief.md; equals "$out" ""
  allowed 'ls 2>&1 >/dev/null' 'echo x > /tmp/a'
  # The folder is known from where Claude is, and a temporary one from the session's own variables.
  bash_tool 'echo x > a' /tmp/w; equals "$out" ""
  export TMPDIR=/scratch/me/
  allowed 'echo x > $TMPDIR/a'
}

a_merge_needs_a_yes_from_may_merge() {
  local commit=1111111111222222222233333333334444444444 marks="$HOME/.config/heel/state/may-merge"
  local merge="gh pr merge 42 --squash --match-head-commit $commit"
  bash_tool "$merge"; equals "$(jq -r .hookSpecificOutput.permissionDecision <<<"$out")" deny; has "may-merge.sh"
  mkdir -p "$marks"; : >"$marks/$commit"
  allowed "$merge"
  touch -t 202601010000 "$marks/$commit"
  bash_tool "$merge"; equals "$(jq -r .hookSpecificOutput.permissionDecision <<<"$out")" deny; has "may-merge.sh"
}

only_the_user_lifts_it() {
  says 'Do it yourself'; refused 'rm a'
  says '/heel yourself fix the typo'; equals "$out" ""
  allowed 'rm a' 'git push'
  # Only in that session, and for an hour.
  CLAUDE_CODE_SESSION_ID=s2 refused 'rm a'
  local file="$HOME/.config/heel/state/yourself-s1"
  (( $(cat "$file") <= $(/bin/date +%s) + 3600 )) || fail "longer than an hour"
  echo 1000 >"$file"
  refused 'rm a'
  [[ ! -e $file ]] || fail "the old file stays"
}

when_it_fails_the_tool_runs() {
  hook 'not json'; equals "$out" ""
  hook '{}'; equals "$out" ""
  # Never exit status 2, which refuses.
  mkdir "$T/copy"; cp "$root/bin/guard.sh" "$T/copy/"
  out=$("$T/copy/guard.sh" <<<'{}' 2>&1) || fail "exit status $? without its other files"
  equals "$out" ""
}

# As after a `git pull` that changed the program, or one that isn't built for this machine. It's asked for, and nobody waits for it.
without_the_program_the_one_from_before_does_it() {
  local clone="$T/clone" change='{"hook_event_name": "PreToolUse", "tool_name": "Bash", "cwd": "/work", "tool_input": {"command": "rm a"}}'
  mkdir -p "$clone/bin" "$clone/dashboard" "$clone/agents"
  cp "$root/bin/guard.sh" "$clone/bin/"
  cp -R "$root/dashboard/src" "$root/dashboard"/{binary,sources}.sh "$root/dashboard"/Cargo.* "$clone/dashboard/"; cp "$root/agents"/*.rs "$clone/agents/"
  printf '#!/usr/bin/env bash\necho x >>"%s/fetched"\n' "$T" >"$clone/dashboard/fetch.sh"; chmod +x "$clone/dashboard/fetch.sh"
  out=$("$clone/bin/guard.sh" <<<"$change" 2>&1) || fail "it ended with $?"
  equals "$out" ""
  local _
  for _ in {1..50}; do [[ ! -s $T/fetched ]] || break; sleep 0.1; done
  [[ -s $T/fetched ]] || fail "nobody asked for the program"
  cp "$program" "$clone/dashboard/bin/heel-000000000000"
  out=$("$clone/bin/guard.sh" <<<"$change" 2>&1) || fail "it ended with $?"
  is_refused "rm a"
  # Of several, that of this commit, whatever is newer, such as one from before that was built just now and doesn't know it.
  local own="$clone/dashboard/bin/${program##*/}" old="$clone/dashboard/bin/heel-222222222222"
  printf '#!/usr/bin/env bash\necho "usage: heel report" >&2; exit 1\n' >"$old"; chmod +x "$old"
  cp "$program" "$own"; touch -t 203001010000 "$old"
  printf '#!/usr/bin/env bash\necho another\n' >"$clone/dashboard/bin/heel-000000000000"
  out=$("$clone/bin/guard.sh" <<<"$change" 2>&1) || fail "it ended with $?"
  is_refused "rm a"
  # Without that, the newest that can do it, and the right one is asked for.
  local works="$clone/dashboard/bin/heel-111111111111" oldest="$clone/dashboard/bin/heel-000000000000"
  mv "$own" "$works"
  mkdir "$clone/dashboard/bin/heel-333333333333"; touch -t 203101010000 "$clone/dashboard/bin/heel-333333333333"
  printf '#!/usr/bin/env bash\necho older\n' >"$oldest"; chmod +x "$oldest"; touch -t 202601010000 "$oldest"
  rm -f "$clone/dashboard/bin/tried" "$T/fetched"
  out=$("$clone/bin/guard.sh" <<<"$change" 2>&1) || fail "it ended with $?"
  is_refused "rm a"
  for _ in {1..50}; do [[ ! -s $T/fetched ]] || break; sleep 0.1; done
  [[ -s $T/fetched ]] || fail "nobody asked for the right program"
  # Also when nobody can tell which one that is.
  mv "$clone/dashboard/binary.sh" "$T/binary.sh"
  out=$("$clone/bin/guard.sh" <<<"$change" 2>&1) || fail "it ended with $?"
  is_refused "rm a"
  mv "$T/binary.sh" "$clone/dashboard/binary.sh"
  rm -r "$old" "$works" "$clone/dashboard/bin/heel-333333333333"
  # One from before that doesn't know it lets it through, and says nothing.
  printf '#!/usr/bin/env bash\necho "usage: heel report" >&2; exit 2\n' >"$clone/dashboard/bin/heel-000000000000"; chmod +x "$clone/dashboard/bin/heel-000000000000"
  out=$("$clone/bin/guard.sh" <<<"$change" 2>&1) || fail "it ended with $?"
  equals "$out" ""
  # None may take longer than a few seconds.
  printf '#!/usr/bin/env bash\nulimit -t\n' >"$clone/dashboard/bin/heel-000000000000"
  equals "$("$clone/bin/guard.sh" <<<"$change" 2>&1)" 3
  # However it's called.
  cp "$program" "$own"
  out=$(cd "$clone/bin" && bash guard.sh <<<"$change" 2>&1) || fail "it ended with $?"
  is_refused "rm a"
}

# guard_of <agent>: the hooks that Claude got in its --settings.
guard_of() {
  local given; given=$(sed -n "s/^herdr agent start $1 .* --settings //p" "$FAKE/calls")
  if [[ $given == /* ]]; then given=$(cat "$given"); fi  # a lead's and a worker's are in a file
  jq -c '.hooks // empty' <<<"$given"
}

# ends_reviews <hooks>: the heel-review skill's hook is there, for all that can end a review, and runs as Claude Code runs it.
ends_reviews() {
  equals "$(jq -c '[to_entries[] | select(any(.value[].hooks[]; .command | contains("/heel-watch/hook.sh"))) | .key] - ["SessionStart", "UserPromptSubmit"] | sort' <<<"$1")" \
    '["Interrupt","PostToolUse","SessionEnd","Stop","StopFailure","SubagentStop"]'
  [[ $(jq -r '.PostToolUse[0].matcher' <<<"$1") == TaskStop* ]] || fail "it isn't told of a reviewer that was stopped"
  sh -c "$(jq -r '.Stop[0].hooks[0].command' <<<"$1")" <<<'{"hook_event_name": "Stop"}' || fail "the hook fails"
}

a_coordinator_gets_it_and_the_general_session_does_not() {
  mkdir -p "$HOME/.config/heel"; echo role >"$HOME/.config/heel/coordinator.md"
  passes "$root/bin/heel" init "$repo"
  local hooks; hooks=$(guard_of app-coord)
  ends_reviews "$hooks"
  equals "$(jq -r '.PreToolUse[0].matcher' <<<"$hooks")" "Bash|Monitor|Edit|Write|NotebookEdit"
  equals "$(jq -r '.PreToolUse[0].hooks[0].command, .UserPromptSubmit[0].hooks[0].command' <<<"$hooks")" "'$root/bin/guard.sh'"$'\n'"'$root/bin/guard.sh'"
  # It runs as Claude Code runs it.
  out=$(sh -c "$(jq -r '.PreToolUse[0].hooks[0].command' <<<"$hooks")" <<<'{"hook_event_name": "PreToolUse", "tool_name": "Bash", "cwd": "/work", "tool_input": {"command": "rm a"}}')
  is_refused "rm a"
  called "agent start app-general"
  equals "$(guard_of app-general | jq -c 'keys')" '["SessionStart","Stop"]'  # only what has herdr start it again
}

leads_and_workers_do_not() {
  mkdir -p "$HOME/.config/heel"; ln -s "$root/dashboard" "$HOME/.config/heel/dashboard"
  passes "$root/skills/heel-kickoff/start-lead.sh" fix/x
  called "agent start fix-x "
  worktree feat/x; workspace w1 "$path" feat-x working; agent w1 feat-x working
  cd "$path" || exit 1
  HERDR_WORKSPACE_ID=w1 passes "$root/skills/heel-kickoff/start-worker.sh" tests
  called "agent start feat-x-tests "
  ends_reviews "$(guard_of fix-x)"; ends_reviews "$(guard_of feat-x-tests)"
  not_called guard.sh
}

for name in it_refuses_changes a_merge_needs_a_yes_from_may_merge only_the_user_lifts_it when_it_fails_the_tool_runs \
  without_the_program_the_one_from_before_does_it a_coordinator_gets_it_and_the_general_session_does_not leads_and_workers_do_not; do check "$name"; done
finish
