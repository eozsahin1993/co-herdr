# shellcheck shell=bash
# shellcheck disable=SC2016  # the $names in single quotes are jq's
# Sourced by hook.sh, handover.sh, wait-agent.sh and quiet.sh: what is written down about the turns of
# an agent, so that nobody has to read it off its screen. One small JSON file per agent, in the git
# folder of its worktree: it's never committed, and goes away with the worktree. Only this computer
# has it. Outside git it's in co-herdr's state folder.
#
#   version      1. A reader leaves a file with another one alone
#   agent, role  its name in herdr; lead or worker
#   pid          its process, if that has hooks that write here. They are gone when it is
#   turn         the last one, or null: n, by (coordinator, user, a worker's lead, or itself), began and ended
#                (null while it runs), how (done, failed, stopped, or cut by a restart), why, waits (its own jobs that still run: type,
#                what), said (its last message, whole)
#   owed         the coordinator asked for something, and the user hasn't written since. For a worker: its
#                lead did, and it isn't done
#   cut          a restart cut it off in the middle of that, and it hasn't gone on yet
#   asked        it was sent back once, as it ended its turn without handing over
#   user_wrote   when the user last wrote to it
#   handover     what handover.sh was told since the coordinator last wrote, or null: state (ready,
#                answered or stuck), at, user, tested, review, open, facts, which it looked up, and
#                said, the last message of that turn
#
# Times are seconds since 1970.

# turn_file <agent> <a folder of its worktree>
turn_file() {
  local git
  if git=$(git -C "$2" rev-parse --absolute-git-dir 2>/dev/null); then echo "$git/turns/$1.json"; return; fi
  # shellcheck source=bin/installed.sh
  [[ -n ${data:-} ]] || source "$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)/../../bin/installed.sh"
  echo "$data/state/turns/$1.json"
}

# turn_tree <file>: the worktree that it's about. Fails if that isn't in git.
turn_tree() {
  local git=${1%/turns/*} tree
  [[ $1 == */turns/* && -e $git/HEAD ]] || return 1
  # A linked worktree's git folder says where the worktree is.
  if [[ -r $git/gitdir ]]; then tree=$(cd "$git" && cd "$(dirname "$(cat gitdir)")" && pwd); else tree=$(cd "$git/.." && pwd); fi || return 1
  echo "$tree"
}

# turn_read <file> <jq filter> [<jq options>...]: nothing if there is no file, or one of another version.
turn_read() {
  local file=$1 filter=$2; shift 2
  [[ -r $file ]] || return 0
  jq -r "$@" "select(.version == 1) | $filter" "$file" 2>/dev/null || true
}

# turn_change <file> <jq filter> <JSON, or nothing> [<jq options>...]: one change at a time, and never half a
# file. The JSON is $with in the filter: it can be longer than an argument may be. A new file, or one of
# another version, starts from {"version": 1}. Fails if it couldn't be written.
turn_change() {
  local file=$1 filter=$2 with=${3:-null} lock="$1.lock" new="$1.$$" old='{}' i=0 ok=0; shift 3
  mkdir -p "${file%/*}" 2>/dev/null || return 1
  # Held for a moment only. If it's still there after two seconds, who made it was killed.
  until mkdir "$lock" 2>/dev/null; do
    i=$((i + 1))
    [[ $((i % 40)) -ne 0 ]] || rmdir "$lock" 2>/dev/null || true
    [[ $i -lt 100 ]] || return 1
    sleep 0.05
  done
  if [[ -s $file ]]; then old=$(cat "$file"); fi
  jq -e . <<<"$old" >/dev/null 2>&1 || old='{}'
  # What an agent said is nobody else's to read.
  if (umask 077; printf '%s\n' "$old" "$with" | jq -nc "$@" "input as \$old | input as \$with | \$old | (if .version == 1 then . else {version: 1} end) | $filter" >"$new") 2>/dev/null && [[ -s $new ]]; then
    mv -f "$new" "$file" || ok=1
  else ok=1; fi
  rm -f "$new"
  rmdir "$lock" 2>/dev/null || true
  return "$ok"
}

# turn_hooks <file>: whether hooks write to it, for the agent that runs now.
turn_hooks() {
  local pid; pid=$(turn_read "$1" '.pid // empty')
  [[ $pid =~ ^[1-9][0-9]*$ ]] && kill -0 "$pid" 2>/dev/null
}

# turn_tell <file> <agent>: the handover, or else how its last turn ended and what it said, in plain lines.
# With a worker, what it said is its report, so more of it.
turn_tell() {
  turn_read "$1" '
    def at: floor | strflocaltime("%H:%M");
    def line($key; $text): if ($text // "") == "" then empty else "\($key): \($text)" end;
    def upto($n): if length > $n then .[:$n] + "\n… \(length - $n) more characters, with: jq -r .turn.said \($file)" else . end;
    .handover as $h | (.turn // {}) as $t | (if .role == "worker" then 8000 else 1500 end) as $most
    | (if $h then
        "\($name) \($h.state)",
        ($h.facts // [] | if . == [] then empty else join(" · ") end),
        line("for the user"; $h.user), line("tested"; $h.tested), line("review"; $h.review), line("open"; $h.open),
        (if $h.state == "answered" then line("it said"; $h.said // "" | upto(3000)) else empty end)
      else
        "\($name) " + (if $t.how == "failed" then "failed: \($t.why // "unknown error")"
          elif $t.how == "stopped" then "stopped: someone pressed Esc in its pane"
          elif $t.how == "cut" then "cut off: it was started again in the middle of its turn" + (if .cut then ", and goes on by itself in a moment" else "" end)
          else "settled" + (if .role == "lead" and .asked then ", without a handover, though it was asked for one" else "" end) end),
        line("it said"; $t.said // "" | upto($most))
      end),
      (if .user_wrote and .user_wrote > ($h.at // $t.began // 0) then "the user wrote to it at \(.user_wrote | at)" + (if $h then ", after that" else "" end) else empty end)' --arg name "$2" --arg file "$1"
}
