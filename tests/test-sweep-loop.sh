#!/usr/bin/env bash
# skills/heel-cleanup/sweep-loop.sh, with rounds a second apart
# shellcheck source=tests/lib.sh
source "$(dirname "$0")/lib.sh"

loop="$root/skills/heel-cleanup/sweep-loop.sh"
log() { cat "$HOME/.config/heel/state/app.sweep.log"; }
lock() { readlink "$repo/.git/heel-sweep"; }
# session: a stand-in for the Claude session that starts the loop. It ends with the check.
session() {
  sleep 60 >/dev/null 2>&1 & CLAUDE_PID=$!
  disown  # or bash reports its end
  export CLAUDE_PID SWEEP_EVERY=1 SWEEP_TICK=0.2
  trap 'kill "$CLAUDE_PID" 2>/dev/null; soon gone; rm -rf "$T"' EXIT
}
gone() { [[ -z $(pgrep -f "sweep-loop[.]sh --run $CLAUDE_PID ") ]]; }
# loops_are <session> <count>: use it with soon. A loop's own subshells look like
# more loops for a moment, but never like fewer.
loops_are() { [[ $(pgrep -f "sweep-loop[.]sh --run $1 " | wc -l) -eq $2 ]]; }
# soon <command>...: it must come true within ten seconds.
soon() {
  local _
  for _ in {1..100}; do "$@" >/dev/null 2>&1 && return; sleep 0.1; done
  fail "never came true: $*" "log: $(log)"
}
logged() { grep -qF -- "$1" "$HOME/.config/heel/state/app.sweep.log"; }
rounds() { [[ $(grep -c "^herdr workspace list" "$FAKE/calls") -ge $1 ]]; }
# topic <branch> <workspace> <status>: merged, so sweep.sh calls it done.
topic() {
  worktree "$1"; workspace "$2" "$path" "${1//\//-}" "$3"; agent "$2" "${1//\//-}" "$3"
  commit "$path"; git merge -q -m merge "$1"; git push -q origin main
}

it_removes_what_is_done_and_says_so_only_in_its_log() {
  session; topic feat/x w1 idle; topic feat/y w2 blocked; topic feat/z w3 working
  passes "$loop"; has "the hourly cleanup of app runs"
  soon logged "w1 feat-x: removed"
  soon rounds 3
  [[ -e $T/worktrees/feat-y && -e $T/worktrees/feat-z ]] || fail "it removed one that isn't idle" "$(log)"
}

it_goes_on_after_a_failed_round() {
  session; touch "$FAKE/gh-down"; topic feat/x w1 idle
  passes "$loop"
  soon logged "that round failed"
  [[ -e $T/worktrees/feat-x ]] || fail "removed with GitHub unreachable"
  rm "$FAKE/gh-down"
  soon logged "w1 feat-x: removed"
}

it_stops_a_round_that_hangs() {
  session; export SWEEP_LIMIT=3
  mkdir "$T/bin"; printf '#!/bin/sh\necho $$ >>"%s/hung"\nexec sleep 60\n' "$T" >"$T/bin/gh"; chmod +x "$T/bin/gh"
  PATH="$T/bin:$PATH" passes "$loop"
  soon test -s "$T/hung"
  soon logged "the round took over 3 seconds, stopped"
  soon logged "that round failed"
  soon ended "$(head -n 1 "$T/hung")"
}
ended() { ! kill -0 "$1" 2>/dev/null; }

only_one_runs_per_repo() {
  session; passes "$loop"
  local first; first=$(lock)
  passes "$loop"; has "already runs"
  worktree other/tree; cd "$path" || exit 1
  passes "$loop"; has "already runs"
  equals "$(lock)" "$first"; soon loops_are "$CLAUDE_PID" 1
}

# Two coordinators in one repo: the second one's loop waits for the first to end.
a_second_session_stands_by_and_takes_over() {
  session; passes "$loop"
  local first=$CLAUDE_PID; local held_by_first; held_by_first=$(lock)
  session; passes "$loop"; has "the hourly cleanup of app runs"
  passes "$loop"; has "already runs"
  sleep 1.5
  equals "$(lock)" "$held_by_first"
  kill "$first"
  soon owned_by "$CLAUDE_PID"
  topic feat/x w1 idle
  soon logged "w1 feat-x: removed"
}
owned_by() { [[ $(lock) == *"|$1|"* ]]; }

two_started_at_once_leave_one_sweeping() {
  session
  ln -s "1|long ago|1|long ago" "$repo/.git/heel-sweep"
  local a b
  "$loop" >/dev/null & a=$!
  "$loop" >/dev/null & b=$!
  wait "$a" "$b"
  # Same session, same moment: both may run, but only one holds the lock and sweeps.
  # The second may still take the lock from the first, once: then it stays.
  soon owned_by "$CLAUDE_PID"
  soon steady
}
steady() { local first; first=$(lock) && sleep 0.8 && [[ $(lock) == "$first" ]]; }

it_ends_with_its_session() {
  session; export SWEEP_EVERY=60; passes "$loop"
  kill "$CLAUDE_PID"
  soon gone
  [[ ! -L $repo/.git/heel-sweep ]] || fail "the lock is still there"
}

# A restart: the old loop hasn't noticed yet that its session is gone.
a_new_session_takes_over_from_a_dead_one() {
  session; passes "$loop"
  local old=$CLAUDE_PID
  kill "$old"
  session; passes "$loop"; has "the hourly cleanup of app runs"
  soon owned_by "$CLAUDE_PID"
  soon loops_are "$old" 0
  soon loops_are "$CLAUDE_PID" 1
}

# With all that the round has started, and the lock is free for the next one.
it_ends_when_it_is_told_to() {
  session
  mkdir "$T/bin"; printf '#!/bin/sh\necho $$ >>"%s/hung"\nexec sleep 60\n' "$T" >"$T/bin/gh"; chmod +x "$T/bin/gh"
  PATH="$T/bin:$PATH" passes "$loop"; soon test -s "$T/hung"
  kill -HUP "$(pgrep -f "sweep-loop[.]sh --run $CLAUDE_PID ")"; sleep 0.3; ! gone || fail "it ended with its terminal"
  kill "$(pgrep -f "sweep-loop[.]sh --run $CLAUDE_PID ")"
  soon gone; soon ended "$(head -n 1 "$T/hung")"
  [[ ! -L $repo/.git/heel-sweep ]] || fail "the lock is still there"
}

it_needs_a_claude_session() {
  unset CLAUDE_PID
  exits 1 "$loop"; has "CLAUDE_PID names no live process"
  exits 2 "$loop" --nonsense; has "usage: sweep-loop.sh"
  exits 2 "$root/skills/heel-cleanup/sweep.sh" --nonsense; has "usage: sweep.sh"
  exits 1 "$root/skills/heel-cleanup/sweep.sh" --check nobody; has "nobody"
}

check it_removes_what_is_done_and_says_so_only_in_its_log
check it_goes_on_after_a_failed_round
check it_stops_a_round_that_hangs
check only_one_runs_per_repo
check a_second_session_stands_by_and_takes_over
check two_started_at_once_leave_one_sweeping
check it_ends_with_its_session
check a_new_session_takes_over_from_a_dead_one
check it_ends_when_it_is_told_to
check it_needs_a_claude_session
finish
