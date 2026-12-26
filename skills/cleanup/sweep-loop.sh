#!/usr/bin/env bash
# Every hour, remove the worktrees that sweep.sh calls "done", while the Claude
# session that started it lives. It costs no tokens.
#
#   sweep-loop.sh     starts it, and returns at once
#
# Run it from inside the repo with the Bash tool, in the foreground. The loop
# detaches itself rather than being one of Claude Code's own background commands:
# on some accounts those wake the model when they stay silent. It ends by itself
# when the session does, and starting it again is harmless: one runs per session,
# and only one per repo sweeps. The others stand by, and one of them takes over
# when that session ends. What it did is in ~/.claude/co-herdr/state/<project>.sweep.log.
#
# In seconds: SWEEP_EVERY (3600) between rounds, SWEEP_TICK (15) between looks
# at whether the session still lives, SWEEP_LIMIT (900) for one round.
set -euo pipefail

every=${SWEEP_EVERY:-3600} tick=${SWEEP_TICK:-15} limit=${SWEEP_LIMIT:-900}
skill=$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)
common=$(git rev-parse --path-format=absolute --git-common-dir)
project=$(basename "$(dirname "$common")")
# shellcheck source=bin/installed.sh
source "$skill/../../bin/installed.sh"
log="$data/state/$project.sweep.log"

# The lock is a symlink, made in one step, whose target is only text: the loop
# and its session, each as pid and start time, as a pid alone can be reused.
# It keeps the project's old name: loops from before the change must see the same lock.
lock="$common/herdr-coord-sweep"
started() {
  # On Linux ps works the time out from the clock, and can be a second off.
  if [[ -r /proc/$1/stat ]]; then sed 's/.*) //' "/proc/$1/stat" 2>/dev/null | cut -d' ' -f20
  else TZ=UTC LC_ALL=C ps -o lstart= -p "$1" 2>/dev/null | sed 's/ *$//'; fi
}
alive() { [[ -n $1 && -n $2 && $(started "$1") == "$2" ]]; }
# Whether a live loop of a live session holds the lock.
held() {
  local loop loop_start owner owner_start
  IFS='|' read -r loop loop_start owner owner_start <<<"$(readlink "$lock" 2>/dev/null)"
  alive "$loop" "$loop_start" && alive "$owner" "$owner_start"
}

if [[ ${1:-} != --run ]]; then
  [[ $# -eq 0 ]] || { echo "usage: sweep-loop.sh" >&2; exit 2; }
  # Claude Code sets CLAUDE_PID, its own process id, for the commands it runs.
  owner=${CLAUDE_PID:-}
  owner_start=$(started "${owner:-0}" || true)
  [[ -n $owner_start ]] || { echo "sweep-loop: run this from a Claude Code session: CLAUDE_PID names no live process" >&2; exit 1; }
  # [.] so that the pattern matches no other pgrep looking for it.
  if pgrep -f "sweep-loop[.]sh --run $owner " >/dev/null; then echo "the hourly cleanup of $project already runs"; exit 0; fi
  mkdir -p "$(dirname "$log")"
  nohup "$skill/sweep-loop.sh" --run "$owner" "$owner_start" </dev/null >>"$log" 2>&1 &
  loop=$!
  for _ in 1 2 3 4 5 6 7 8 9 10; do
    if held && kill -0 "$loop" 2>/dev/null; then echo "the hourly cleanup of $project runs until this session ends; its log: $log"; exit 0; fi
    sleep 0.5
  done
  echo "sweep-loop: it didn't start; see $log" >&2
  exit 1
fi

owner=$2 owner_start=$3
me="$$|$(started $$)|$owner|$owner_start"
mine() { [[ $(readlink "$lock" 2>/dev/null) == "$me" ]]; }
round=""
finish() {
  [[ -z $round ]] || kill -- "-$round" 2>/dev/null || true
  if mine; then rm -f "$lock"; fi
}
trap finish EXIT
trap 'exit 0' TERM INT HUP
# Returns once this loop holds the lock, or ends it with its session. Taking the
# lock restarts the hour: two loops may both have cleared an old one, and the one
# that lost it then sees so here before it sweeps.
hold_lock() {
  alive "$owner" "$owner_start" || exit 0
  until mine; do
    begin=$SECONDS
    if held; then
      sleep "$tick"
      alive "$owner" "$owner_start" || exit 0
    else
      rm -f "$lock"  # left by a loop or a session that is gone
      ln -s "$me" "$lock" 2>/dev/null || true
    fi
  done
}

note() { echo "$(date '+%Y-%m-%d %H:%M') $*"; }
export GIT_TERMINAL_PROMPT=0
set -m  # each round in a process group of its own, so all of it can be stopped
while :; do
  begin=$SECONDS
  hold_lock
  while (( SECONDS - begin < every )); do sleep "$tick"; hold_lock; done

  "$skill/sweep.sh" --remove-done </dev/null &
  round=$! begin=$SECONDS
  while kill -0 "$round" 2>/dev/null; do
    sleep "$tick"
    alive "$owner" "$owner_start" || exit 0
    mine || exit 0
    if (( SECONDS - begin >= limit )); then note "the round took over $limit seconds, stopped"; kill -- "-$round" 2>/dev/null || true; break; fi
  done
  # No network, or gh logged out: the next round tries again.
  wait "$round" || note "that round failed; the next one tries again"
  round=""
  # Keep the log short, in place: it is this loop's own output.
  if [[ $(wc -l <"$log") -gt 500 ]]; then recent=$(tail -n 200 "$log"); printf '%s\n' "$recent" >"$log"; fi
done
