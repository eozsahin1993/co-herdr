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
#   cut off                  it was started again in the middle of its work. The line says if it goes on by itself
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
# have forgotten them in a long chat. And below that what else can go on or start now: see waiting.sh. That also
# after gone and died, as its place is free.
#
# Run it in the background and act when it returns. The agent is a lead or a lead's worker.
set -euo pipefail
# shellcheck source=skills/heel-watch/background-job.sh
source "$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)/background-job.sh"
# shellcheck source=skills/heel-watch/turn.sh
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
here=$(git rev-parse --show-toplevel 2>/dev/null || true)
can_go_on() {
  "$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)/waiting.sh" 2>/dev/null \
    || echo "what else can go on or start now: unknown, as that can't be looked up. The heel-watch skill's waiting.sh says why"
}
# in_force: not for a lead that waits for a worker in its own worktree. That one starts no other topics, and mostly goes on itself
# now, in the place that its worker had: nobody is to be told that it's free.
in_force() {
  [[ -n $here && $(git -C "$cwd" rev-parse --show-toplevel 2>/dev/null) != "$here" ]] || return 0
  "$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)/../heel-settings/settings.sh" line 2>/dev/null \
    || echo "in force now: unknown, as the settings can't be read. The heel-settings skill's settings.sh show says why"
  can_go_on
}
# lost: ends this for one that is gone or dead, which has left a place. A lead's own workers have its worktree's name.
lost() {
  if [[ -n $cwd ]]; then in_force
  elif [[ -n $here && $agent != "${here##*/}"-* ]]; then can_go_on; fi
  exit 1
}
# died <its worktree> [<more>]: exits.
died() { echo "$agent died: its process ended in the middle of its work. What it did is in $1${2:-}"; turn_wrote "$file"; lost; }
turn() { turn_now "$file" "$1"; }
# since: when what is written down of it is from.
since() { turn '.handover.at // .turn.ended // empty | floor | strflocaltime("%b %d, %H:%M")'; }
# goes_on: whether something other than the shell runs in its pane, though the process that its hook knew is gone.
goes_on() { herdr pane process-info --pane "$pane" 2>/dev/null | jq -e '.result.process_info | .foreground_process_group_id != .shell_pid' >/dev/null 2>&1; }
# gone: to be called when herdr doesn't seem to have it. Returns if it does after all, to look again. Else it says what became
# of the agent, and exits. Only an answer of herdr counts, and nobody is gone or dead whose process lives.
back=0 pane="" file="" cwd=""
gone() {
  local i=0 all name
  while :; do
    if all=$(herdr agent list 2>/dev/null) && jq -e '.result.agents | arrays' <<<"$all" >/dev/null 2>&1; then
      if jq -e --arg name "$agent" 'any(.result.agents[]; .name == $name)' <<<"$all" >/dev/null; then
        # Not without end, if herdr has it and still can't do what it's asked.
        back=$((back + 1)); (( back <= 60 )) || { echo "$agent gone: herdr has it, but gives no answer about it"; turn_wrote "$file"; lost; }
        sleep "${WAIT_DEAD:-1}"; return 0
      fi
      # What is in its pane now, under another name, or its pane if it has none.
      name=$(jq -r --arg pane "$pane" 'first(.result.agents[] | select(.pane_id == $pane) | .name // $pane)' <<<"$all")
      turn_hooks "$file" || { [[ -n $name ]] && { [[ $name != "$pane" ]] || goes_on; }; } || break
      # Right after a start, herdr may not know it yet, or not its name.
      if [[ -n $name && $name != "$pane" ]] || (( i >= 10 )); then
        echo "$agent gone: herdr has no agent of that name now, but its process goes on${name:+, as $name}. To wait for it, it needs its name back: herdr agent rename ${name:-<its pane>} $agent"
        turn_wrote "$file"; lost
      fi
    elif (( i >= 10 )); then echo "$agent gone: herdr doesn't answer. Wait again once it's back"; turn_wrote "$file"; lost; fi
    i=$((i + 1)); sleep "${WAIT_DEAD:-1}"
  done
  if turn_unfinished "$file"; then died "$cwd"; fi
  if [[ -n $(since) ]]; then echo "$agent gone. Written down last, at $(since):"; turn_tell "$file" "$agent"
  elif [[ -n $file || -n $pane ]]; then echo "$agent gone"; turn_wrote "$file"
  else echo "no live agent named $agent" >&2; fi
  lost
}
find_it() {
  found=$(herdr agent get "$agent" 2>/dev/null) || found=""
  cwd=$(jq -er '.result.agent.cwd' <<<"$found" 2>/dev/null) && pane=$(jq -r '.result.agent.pane_id // empty' <<<"$found")
}
until find_it; do
  # What its hook wrote down is still there.
  file=$(turn_find "$agent")
  if [[ -n $file ]]; then cwd=$(turn_tree "$file") || cwd=""; fi
  gone
done
back=0
# look: puts its state in $state, once herdr has answered.
state=""
look() { while state=$(status); [[ -z $state ]]; do gone; done; }
kind=$(jq -r '.result.agent.agent // empty' <<<"$found")
start=$(git -C "$cwd" rev-parse HEAD 2>/dev/null || true)

busy() { herdr agent read "$agent" --source visible 2>/dev/null | shows_background_job "$kind"; }

file=$(turn_file "$agent" "$cwd")
hooks=false; if turn_hooks "$file"; then hooks=true; fi
# unsure: whether nobody knows what is so, as its hook couldn't write that down.
unsure() { $hooks && [[ $(turn_wrote "$file") == "nobody knows"* ]]; }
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
# dead [<state>...]: says that it died. Not if its process ended with nothing left to do, nor if it was started again without the
# hook: that was told once before, as nothing writes down what one like that does, or herdr has it in one of these states.
dead() {
  local its
  turn_unfinished "$file" || return 0
  look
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
  look
  if [[ $state == blocked ]]; then echo "$agent blocked"; turn_wrote "$file"; exit 0; fi
  if ! $hooks || unsure; then
    if $hooks; then echo "$agent has a hook, but that couldn't write down how its last turn went. The end of its screen:"
    else echo "$agent has no hook now that keeps what it says and whether the user wrote to it. The end of its screen:"; fi
    { herdr agent read "$agent" --source recent-unwrapped --lines 40 || herdr agent read "$agent" --source visible; } | turn_words || echo "(it can't be read)"
    # That can be long out of date.
    if [[ -n $(since) ]]; then echo; echo "This was written down at $(since), and it may have gone on since:"; tell; else turn_wrote "$file"; fi
  elif turn_open "$file"; then echo "$agent is in the middle of a turn"; turn_wrote "$file"
  else tell; fi
  exit 0
fi

# until_it <herdr's words for a state>...: waits until it's in one of these. With hooks also until another turn has
# begun or ended, looked at once a minute: herdr can miss a short one.
until_it() {
  local its args=() was begun
  for its in "$@"; do args+=(--until "$its"); done
  if ! $hooks; then until herdr agent wait "$agent" "${args[@]}" >/dev/null; do gone; done; return 0; fi
  was=$(turn '"\(.turn.n) \(.turn.ended)"')
  while begun=$SECONDS; ! herdr agent wait "$agent" "${args[@]}" --timeout "${WAIT_LOOK_MS:-60000}" >/dev/null 2>&1; do
    look
    for its in "$@"; do [[ $state != "$its" ]] || return 0; done
    # If it can't be waited for at all, this looks once a second.
    if (( SECONDS - begun >= 1 )); then back=0; else sleep "${WAIT_DEAD:-1}"; fi
    # Its process can be gone, and something else in its pane.
    if lost_hooks; then
      dead; hooks=false
      until herdr agent wait "$agent" "${args[@]}" >/dev/null; do gone; done
      return 0
    fi
    [[ $(turn '"\(.turn.n) \(.turn.ended)"') == "$was" ]] || return 0
  done
}

# herdr's own wait blocks until the agent's state changes, so nothing polls.
if $next; then
  # One that is blocked goes on by working, or by ending its turn there.
  states=(working blocked)
  look
  [[ $state == blocked ]] && states=(working idle "done")
  # Not for one that has gone on before this began, or may have: its next turn may never come. But for one that is blocked in any case,
  # also after its turn, by a subagent of its own: this was called because that was told.
  if [[ $state == blocked ]] || { ! unsure && { ! $hooks || [[ $(turn '.turn.ended != null and .turn.ended != .told') != true ]]; }; }; then until_it "${states[@]}"; fi
fi
# A prompt just sent may not have started a turn yet: wait for it to. The same
# goes for a question just closed, with its answer still to be sent (answer.sh).
herdr agent wait "$agent" --until working --until blocked --timeout "${WAIT_START_MS:-30000}" >/dev/null 2>&1 || true
looks=0
while :; do
  herdr agent wait "$agent" >/dev/null || { gone; continue; }   # idle, done or blocked
  look
  back=0
  [[ $state == blocked ]] && { echo "$agent blocked"; turn_wrote "$file"; exit 0; }
  how=settled
  if $hooks; then
    how=$(turn 'if .turn == null then "settled" elif .turn.ended == null then "runs" elif (given | not) and .turn.how == "done" and holds then "waits" else "settled" end')
    if [[ $how == runs ]]; then
      # herdr says it's over, and the hook doesn't. Either it was killed, which herdr finds out in a moment, or the hook is late.
      if lost_hooks; then dead; hooks=false; continue; fi
      looks=$((looks + 1))
      if (( looks <= ${WAIT_HOOK_LOOKS:-20} )); then sleep 0.5; continue; fi
    fi
  fi
  if { ! $hooks || [[ -z $how ]]; } && busy; then how=waits; fi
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
  if $hooks && [[ -z $how ]]; then echo "$agent settled$without. Nobody knows how its turn ended, so look with: herdr agent read $agent"; turn_wrote "$file"
  elif $hooks && [[ $how == runs ]]; then echo "$agent settled$without. Its hook didn't say how its turn ended, so look with: herdr agent read $agent"; turn_wrote "$file"
  elif $hooks || [[ $(turn '.handover.at // empty') != "$earlier" ]]; then tell "$without"
  elif [[ -n $commits ]]; then printf '%s done\n%s\n' "$agent" "$commits"; turn_wrote "$file"
  else echo "$agent settled$without"; turn_wrote "$file"; fi
  in_force; exit 0
done
