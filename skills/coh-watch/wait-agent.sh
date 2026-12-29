#!/usr/bin/env bash
# Wait, with herdr's own event-based wait and no polling, until an agent has finished
# its turn: blocked on a question, or done/idle with no background job of its
# own still running. Then say what it handed over. With --commit, also say whether it has made a
# new commit and left a clean tree, for one whose job ends in a commit.
#
#   wait-agent.sh <agent> [--commit] [--next]
#   wait-agent.sh <agent> --now
#
# --next is for one that waits on an answer: it first waits, however long,
# for it to go on, whoever answers it. Without it, one still blocked
# returns "blocked" again at once.
# With the hook below, one that has gone on already, and whose end nobody was told, returns too.
# --now doesn't wait: what it handed over or said last.
#
# The first line it prints is "<agent> <word>", and what the agent said is below it. The words:
#   blocked                  it waits on an answer or an approval
#   ready, answered, stuck   a lead handed over: see handover.sh
#   settled                  its turn is over without that; with --commit it can be "done", and the new commits
#   failed, stopped          its turn ended by an error, such as a usage limit, or by Esc in its pane
#   cut off                  it was started again in the middle of its work, and waits for a prompt
#   died                     its process is gone in the middle of its work: in a turn, or as it waited for a job of
#                            its own. herdr counts that as done
#   gone                     it isn't there any more, or not by that name. What it had come to is below it
# A handover counts for the turn that it ended, and for the commit that the branch is at. After any later turn or
# commit it's one of the other words, with a line that says what it had handed over.
#
# How its turn ended comes from what hook.sh writes down (turn.sh). One that was started without that
# hook is read by its screen: then it's blocked, settled, done or gone, and nothing about what it said.
#
# With a lead whose turn is over, it also prints the settings in force, for its coordinator, who may
# have forgotten them in a long chat.
#
# Run it in the background and act when it returns. The agent is a lead or a lead's worker.
# wait-worker.sh is this script's old name, which sessions from before the change still use.
set -euo pipefail
# shellcheck source=skills/coh-watch/background-job.sh
source "$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)/background-job.sh"
# shellcheck source=skills/coh-watch/turn.sh
source "$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)/turn.sh"

usage() { echo "usage: wait-agent.sh <agent> [--commit] [--next], or wait-agent.sh <agent> --now" >&2; exit 2; }
[[ $# -ge 1 && $1 != -* ]] || usage
agent=$1; shift
commit=false next=false now=false
for flag in "$@"; do
  case $flag in
    --commit) commit=true ;;
    --next) next=true ;;
    --now) now=true ;;
    *) usage ;;
  esac
done
! $now || ! { $commit || $next; } || usage

# status: nothing if herdr doesn't have it any more, which is no reason to end here without a word.
status() { herdr agent get "$agent" 2>/dev/null | jq -r '.result.agent.agent_status // empty' 2>/dev/null || true; }
# died <its worktree> [<more>]: exits.
died() { echo "$agent died: its process ended in the middle of its work. What it did is in $1${2:-}"; turn_now "$file" wrote; exit 1; }
turn() { turn_now "$file" "$1"; }
# since: when what is written down of it is from.
since() { turn '.handover.at // .turn.ended // empty | floor | strflocaltime("%b %d, %H:%M")'; }
# gone: herdr doesn't have it by that name, or doesn't answer. Returns if that was only for a moment, to look again.
# Else it says what became of it, and exits.
gone() {
  local i=0 name
  # While its process lives, it's neither gone nor dead.
  while turn_hooks "$file"; do
    sleep "${WAIT_DEAD:-1}"
    [[ -z $(status) ]] || return 0
    i=$((i + 1)); (( i >= 10 )) || continue
    if ! name=$(herdr agent list 2>/dev/null | jq -er --arg pane "$pane" '[.result.agents[] | select(.pane_id == $pane) | .name // empty][0] // ""'); then
      echo "$agent gone: herdr doesn't answer, but its process goes on. Wait again once herdr is back"
    else echo "$agent gone: herdr has no agent of that name now, but its process goes on${name:+, as $name}. To wait for it, it needs its name back: herdr agent rename ${name:-<its pane>} $agent"; fi
    turn wrote; exit 1
  done
  if turn_unfinished "$file"; then died "$cwd"; fi
  if [[ -n $(since) ]]; then echo "$agent gone. Written down last, at $(since):"; turn_tell "$file" "$agent"; else echo "$agent gone"; turn wrote; fi
  exit 1
}
pane="" file=""
find_it() {
  found=$(herdr agent get "$agent") || found=""
  cwd=$(jq -er '.result.agent.cwd' <<<"$found" 2>/dev/null) && pane=$(jq -r '.result.agent.pane_id // empty' <<<"$found")
}
if ! find_it; then
  # What its hook wrote down is still there.
  file=$(turn_find "$agent")
  if [[ -n $file ]]; then cwd=$(turn_tree "$file") || cwd=""; gone; fi
  find_it || { echo "no live agent named $agent" >&2; exit 1; }
fi
kind=$(jq -r '.result.agent.agent // empty' <<<"$found")
start=$(git -C "$cwd" rev-parse HEAD 2>/dev/null || true)

# in_force: not for a lead that waits for a worker in its own worktree.
here=$(git rev-parse --show-toplevel 2>/dev/null || true)
in_force() {
  [[ -n $here && $(git -C "$cwd" rev-parse --show-toplevel 2>/dev/null) != "$here" ]] || return 0
  "$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)/../coh-settings/settings.sh" line 2>/dev/null || true
}
busy() { herdr agent read "$agent" --source visible 2>/dev/null | shows_background_job "$kind"; }

file=$(turn_file "$agent" "$cwd")
hooks=false; if turn_hooks "$file"; then hooks=true; fi
earlier=$(turn '.handover.at // empty')
commits=""
# tell: what it handed over or said, with the word first. $1 is for the end of that first line. That end of a turn is
# then told, for --next.
tell() {
  local text ended; ended=$(turn '.turn.ended // empty'); text=$(turn_tell "$file" "$agent")
  if $commit && [[ -n $commits && $text == "$agent settled"* ]]; then text="$agent done"$'\n'"$commits${text#"${text%%$'\n'*}"}"; fi
  printf '%s%s\n' "${text%%$'\n'*}" "${1:-}"
  [[ $text != *$'\n'* ]] || printf '%s\n' "${text#*$'\n'}"
  # shellcheck disable=SC2016  # $with is jq's
  if $hooks && [[ -n $ended ]]; then turn_change "$file" '.told = $with' "$ended" || true; fi
}
# goes_on: whether something other than the shell runs in its pane, though the process that its hook knew is gone.
goes_on() { herdr pane process-info --pane "$pane" 2>/dev/null | jq -e '.result.process_info | .foreground_process_group_id != .shell_pid' >/dev/null 2>&1; }
# dead [<state>...]: says that it died. Not if its process ended with nothing left to do, nor if it was started again without the
# hook: that was told once before, as nothing writes down what one like that does, or herdr has it in one of these states.
dead() {
  local state its
  turn_unfinished "$file" || return 0
  state=$(status)
  [[ -n $state ]] || died "$cwd"
  if [[ $(turn .turn.how) == died ]]; then ! goes_on || return 0
  else turn_change "$file" '.turn += {ended: now, how: "died"}' null || true; fi
  for its in "$@"; do [[ $state != "$its" ]] || return 0; done
  died "$cwd. herdr still has an agent in its pane: if it was started again, that was without the hook"
}
# lost_hooks: whether the process that its hook knew is gone, for good. herdr takes a moment to see that, and calls it done until
# then, and one that is started again takes a moment to say so.
lost_hooks() {
  if turn_hooks "$file"; then return 1; fi
  sleep "${WAIT_DEAD:-1}"
  if turn_hooks "$file"; then return 1; fi
}
if ! $hooks && [[ -n $(turn '.pid // empty') ]] && turn_unfinished "$file"; then
  if lost_hooks; then dead working blocked; else hooks=true; fi
fi
if $now; then
  if [[ $(status) == blocked ]]; then echo "$agent blocked"; turn wrote; exit 0; fi
  if ! $hooks; then
    echo "$agent has no hook now that keeps what it says and whether the user wrote to it. The end of its screen:"
    { herdr agent read "$agent" --source recent-unwrapped --lines 40 || herdr agent read "$agent" --source visible; } | turn_words || echo "(it can't be read)"
    # That can be long out of date.
    if [[ -n $(since) ]]; then echo; echo "This was written down at $(since), and it may have gone on since:"; tell; else turn wrote; fi
  elif turn_open "$file"; then echo "$agent is in the middle of a turn"; turn wrote
  else tell; fi
  exit 0
fi

# until_it <herdr's words for a state>...: waits until it's in one of these. With hooks also until another turn has
# begun or ended, looked at once a minute: herdr can miss a short one.
until_it() {
  local state args=() was
  for state in "$@"; do args+=(--until "$state"); done
  if ! $hooks; then herdr agent wait "$agent" "${args[@]}" >/dev/null || gone; return 0; fi
  was=$(turn '"\(.turn.n) \(.turn.ended)"')
  until herdr agent wait "$agent" "${args[@]}" --timeout "${WAIT_LOOK_MS:-60000}" >/dev/null 2>&1; do
    [[ -n $(status) ]] || { gone; continue; }
    # Its process can be gone, and something else in its pane.
    if lost_hooks; then
      dead; hooks=false
      herdr agent wait "$agent" "${args[@]}" >/dev/null || gone
      return 0
    fi
    [[ $(turn '"\(.turn.n) \(.turn.ended)"') == "$was" ]] || return 0
  done
}

# herdr's own wait blocks until the agent's state changes, so nothing polls.
if $next; then
  # One that is blocked goes on by working, or by ending its turn there.
  states=(working blocked)
  [[ $(status) == blocked ]] && states=(working idle "done")
  # Not for one that has gone on before this began: its next turn may never come.
  if ! $hooks || [[ $(status) == blocked || $(turn '.turn.ended != null and .turn.ended != .told') != true ]]; then until_it "${states[@]}"; fi
fi
# A prompt just sent may not have started a turn yet: wait for it to. The same
# goes for a question just closed, with its answer still to be sent (answer.sh).
herdr agent wait "$agent" --until working --until blocked --timeout "${WAIT_START_MS:-30000}" >/dev/null 2>&1 || true
looks=0
while :; do
  herdr agent wait "$agent" >/dev/null || { gone; continue; }   # idle, done or blocked
  s=$(status)
  [[ -n $s ]] || { gone; continue; }
  [[ $s == blocked ]] && { echo "$agent blocked"; exit 0; }
  how=settled
  if $hooks; then
    how=$(turn 'if .turn == null then "settled" elif .turn.ended == null then "runs" elif (given | not) and .turn.how == "done" and holds then "waits" else "settled" end')
    if [[ $how == runs ]]; then
      # herdr says it's over, and the hook doesn't. Either it was killed, which herdr finds out in a moment, or the hook is late.
      if lost_hooks; then dead; hooks=false; continue; fi
      looks=$((looks + 1))
      if (( looks <= ${WAIT_HOOK_LOOKS:-20} )); then sleep 0.5; continue; fi
    fi
  elif busy; then how=waits; fi
  if [[ $how == waits ]]; then
    # Idle, but a background job of its own still runs. It takes a new turn
    # when the job ends: wait for that turn to start, then for it to end.
    until_it working blocked
    looks=0
    continue
  fi
  if $commit; then
    head=$(git -C "$cwd" rev-parse HEAD) || head=$start
    if [[ $head != "$start" && -z $(git -C "$cwd" status --porcelain) ]]; then commits=$(git -C "$cwd" log --oneline "$start..$head" | turn_words); fi
  fi
  # Without a commit its turn is over all the same: it may have ended with a question, and this
  # wait is the only signal.
  without=""; if $commit && [[ -z $commits ]]; then without=", without a new commit and a clean tree"; fi
  if $hooks && [[ $how == runs ]]; then echo "$agent settled$without. Its hook didn't say how its turn ended, so look with: herdr agent read $agent"
  elif $hooks || [[ $(turn '.handover.at // empty') != "$earlier" ]]; then tell "$without"
  elif [[ -n $commits ]]; then printf '%s done\n%s\n' "$agent" "$commits"
  else echo "$agent settled$without"; fi
  in_force; exit 0
done
