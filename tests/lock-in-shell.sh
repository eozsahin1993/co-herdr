# How Heel's scripts took a lock until all of them were in the program, in January 2027. One from before an update can still run, so the
# program's own (dashboard/src/ask/lock.rs) has to go with it: only the tests of that source this. Needs $data and die.

# started <pid>: when that process started, as a pid alone is used again later. As in dashboard/src/ask/lock.rs.
started() {
  if [[ -r /proc/$1/stat ]]; then sed 's/.*) //' "/proc/$1/stat" 2>/dev/null | cut -d' ' -f20
  else TZ=UTC LC_ALL=C ps -o lstart= -p "$1" 2>/dev/null | sed 's/ *$//'; fi
}

# repo_number: one for this repository, for the name of a lock.
repo_number() { git rev-parse --path-format=absolute --git-common-dir | cksum | cut -d' ' -f1; }

# is_gone <pid and when it started>: whether that process is. If ps doesn't say when it started, now or then, the pid alone decides:
# what a live one has is never taken from it.
is_gone() {
  local now said began=${1#* }
  now=$(started "${1%% *}") || now=""
  if [[ -n $now ]]; then [[ -n $began && $now != "$began" ]]; return; fi
  # kill fails for a live one too, if it may not be signalled.
  ! said=$(LC_ALL=C; kill -0 "${1%% *}" 2>&1) && [[ $said != *"not permitted"* ]]
}

# clear_dead <lock>: takes it away if its process is gone. Several can see that. One of them alone does it, with a lock of its
# own for that, and only if it's still that one's: by now it can be a live one's. It can be killed right there too, so that
# second lock is cleared in the same way. For locked.
clear_dead() {
  local owner clearing
  owner=$(readlink "$1" || true)
  [[ -n $owner ]] && is_gone "$owner" || return 0
  clearing="$1.${owner%% *}"
  if ln -s "$holder" "$clearing" 2>/dev/null; then
    [[ $(readlink "$1" || true) != "$owner" ]] || rm -f "$1"
    rm -f "$clearing"
  else clear_dead "$clearing"; fi
}

# locked <name> <command>...: runs it while no other process has the lock of that name. The lock names its process, so one
# left by a process that was killed doesn't count. That is this subshell: it goes on for a moment if only its script is killed.
locked() (
  lock="$data/state/$1.lock" tries=0
  shift
  mkdir -p "$data/state" || exit 1
  holder=$(exec sh -c 'echo "$PPID"') && holder="$holder $(started "$holder" || true)"
  until ln -s "$holder" "$lock" 2>/dev/null; do
    clear_dead "$lock"
    (( ++tries < 100 )) || die "another process has been at this for 10 seconds. If none is: rm $lock"
    sleep 0.1
  done
  trap 'rm -f "$lock"' EXIT
  "$@"
  status=$?
  # Not left to that trap: in bash 3.2 it never runs if this was called from a trap. It goes first, as after the lock is gone
  # it would take away the next one's.
  trap - EXIT
  rm -f "$lock"
  exit "$status"
)
