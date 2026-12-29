# shellcheck shell=bash
# Sourced by scripts that change something which others may be changing at that moment. Needs $data, from
# bin/installed.sh, and die.
# shellcheck disable=SC2154  # that $data

# started <pid>: when that process started, as a pid alone is used again later. As in sweep-loop.sh.
started() {
  if [[ -r /proc/$1/stat ]]; then sed 's/.*) //' "/proc/$1/stat" 2>/dev/null | cut -d' ' -f20
  else TZ=UTC LC_ALL=C ps -o lstart= -p "$1" 2>/dev/null | sed 's/ *$//'; fi
}

# repo_number: one for this repository, for the name of a lock.
repo_number() { git rev-parse --path-format=absolute --git-common-dir | cksum | cut -d' ' -f1; }

# locked <name> <command>...: runs it while no other process has the lock of that name. The lock names its process, so one
# left by a process that was killed doesn't count. That is this subshell: it goes on for a moment if only its script is killed.
locked() (
  lock="$data/state/$1.lock" tries=0
  shift
  mkdir -p "$data/state" || exit 1
  # shellcheck disable=SC2016  # the $PPID is sh's
  holder=$(exec sh -c 'echo "$PPID"') && holder="$holder $(started "$holder")"
  until ln -s "$holder" "$lock" 2>/dev/null; do
    owner=$(readlink "$lock" || true)
    # Several can see that the owner is gone. One of them alone removes the lock, and only if it's still that one's: by
    # now it can be a live one's.
    if [[ -n $owner && $(started "${owner%% *}") != "${owner#* }" ]] && ln -s "$holder" "$lock.${owner%% *}" 2>/dev/null; then
      [[ $(readlink "$lock" || true) != "$owner" ]] || rm -f "$lock"
      rm -f "$lock.${owner%% *}"
    fi
    (( ++tries < 100 )) || die "another process has been at this for 10 seconds. If none is: rm $lock"
    sleep 0.1
  done
  trap 'rm -f "$lock"' EXIT
  "$@"
)
