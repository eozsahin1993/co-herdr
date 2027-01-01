# shellcheck shell=bash
# Shared by the test files. Each check is a function run by `check <function>`
# in its own subshell, with a fresh temp HOME, a fresh repo with a local origin,
# and the fakes first on PATH. The first failed assertion ends that check.
set -uo pipefail

root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd -P)
suite=$(basename "$0" .sh); suite=${suite#test-}
failures=0 checks_seen=0 checks_run=() check_names=() check_pids=()
# run.sh lets the checks of all files run side by side: each takes a byte from this pipe first, and puts it
# back. With --part it has only every so many-th check run: which part, of how many, and where this file starts.
if [[ -p ${HEEL_SLOTS:-} ]]; then exec 8<>"$HEEL_SLOTS"; else HEEL_SLOTS=""; fi
read -r check_part check_parts check_first <<<"${HEEL_PART:-0 1 0}"
# With HEEL_ROUND, only the checks that tests/touched.py has in that one, and none begins after HEEL_UNTIL.
check_round=${HEEL_ROUND:-} check_until=${HEEL_UNTIL:-} check_rounds=""
[[ -z $check_round ]] || check_rounds=$'\n'$(grep "^$suite:" "${HEEL_SLOTS%/*}/rounds")$'\n'
export -n HEEL_SLOTS HEEL_PART HEEL_ROUND HEEL_UNTIL HEEL_SINCE  # for this file alone, and not for what it runs

# Nothing of the caller's herdr, gh or git may reach the tests. Nor the file with its own turns, if a lead runs them.
while IFS= read -r var; do unset "$var"; done < <(compgen -e | grep -E '^(TURN_|CLAUDE_PID$|HEEL_REVIEW_HOOK$|HERDR_|GIT_|GH_|GITHUB_|XDG_(CONFIG|STATE)_HOME$|CLAUDE_CODE_(IDLE|AUTO)_COMPACT)')

# On macOS, /usr/bin/git and python3 can be Apple's stubs, which look for the real
# ones on every call: slowly, in a temp HOME. So look them up once, before HOME changes.
if [[ $(uname) == Darwin ]]; then
  for tool in git python3 jq; do
    [[ $(command -v "$tool") == "/usr/bin/$tool" ]] || continue
    real=$(xcrun -f "$tool" 2>/dev/null) || continue
    [[ ! -x $real || $real == /usr/bin/* ]] || PATH="$(dirname "$real"):$PATH"
  done
  unset tool real
fi

# The panes run the program of this checkout. After a change of its sources it's built here, with
# cargo, before HOME changes. tests/run.sh does it first, for all test files.
# shellcheck source=dashboard/binary.sh
source "$root/dashboard/binary.sh"
if [[ ! -x $program ]]; then "$root/dashboard/build.sh" >&2 || exit 1; fi
# And the made-up herdr, gh and claude, which the fakes call.
HEEL_STAND_IN=$("$root/tests/stand-in.sh") || exit 1
export HEEL_STAND_IN
# publish <clone> [<checksum>]: a program for that clone, as CI publishes it, where its fetch.sh looks for it.
publish() {
  export HEEL_PANES_URL="file://$T/panes"
  local folder machine sum
  folder="$T/panes/panes-$(key_of "$1")"
  mkdir -p "$folder"; : >"$folder/SHA256SUMS"
  sum=${2:-$( (sha256sum 2>/dev/null || shasum -a 256) <"$program" | awk '{ print $1 }')}
  for machine in macos-arm64 macos-x86_64 linux-arm64 linux-x86_64; do
    cp "$program" "$folder/heel-$machine"
    echo "$sum  heel-$machine" >>"$folder/SHA256SUMS"
  done
}
# key_of <clone>: what its program is named after.
key_of() { bash -c 'source "$1/dashboard/binary.sh"; echo "$program_key"' _ "$1"; }

# From here on the real settings are out of reach, before any path is made from these. bin/installed.sh
# refuses any folder outside HEEL_ONLY_IN. Each check sets them to its own temp folder, so what runs
# outside a check fails.
export HOME=/nowhere/home XDG_CONFIG_HOME=/nowhere/home/.config HEEL_ONLY_IN=/nowhere

# A clone called "app" in that folder, with a bare repo as its origin.
make_repos() {
  local app="$1/code/app" origin="$1/origin.git"
  git init -q --bare "$origin" && git -C "$origin" symbolic-ref HEAD refs/heads/main &&
    git init -q "$app" && git -C "$app" symbolic-ref HEAD refs/heads/main && git -C "$app" commit -q --allow-empty -m "first" &&
    git -C "$app" remote add origin "$origin" && git -C "$app" push -q -u origin main && git -C "$app" remote set-head origin main
}
git_as_test() {
  export GIT_CONFIG_NOSYSTEM=1 GIT_AUTHOR_NAME=Test GIT_AUTHOR_EMAIL=test@example.com
  export GIT_COMMITTER_NAME=Test GIT_COMMITTER_EMAIL=test@example.com
  # Its own maintenance would go on in the background, in a folder that a check clones from, compares or removes meanwhile.
  export GIT_CONFIG_COUNT=3 GIT_CONFIG_KEY_0=maintenance.auto GIT_CONFIG_VALUE_0=false GIT_CONFIG_KEY_1=gc.auto GIT_CONFIG_VALUE_1=0
  export GIT_CONFIG_KEY_2=receive.autogc GIT_CONFIG_VALUE_2=false
}
# With run.sh, they are made once for all test files, in its folder, as that takes git several times as long as unpacking them. As an
# archive: each check has files of its own, and none can change those of the next. Two files at once each make one, and any will do.
ready_made=${HEEL_SLOTS:+${HEEL_SLOTS%/*}/repos.tar}
if [[ -n $ready_made && ! -e $ready_made ]]; then
  if ! { made=$(mktemp -d "$ready_made.XXXXXX") && ( git_as_test; export GIT_CONFIG_GLOBAL=/dev/null; make_repos "$made" ) && COPYFILE_DISABLE=1 tar -cf "$made.tar" -C "$made" code origin.git &&
    chmod 444 "$made.tar" && mv -f "$made.tar" "$ready_made"; }; then echo "FAIL  $suite: couldn't make the repos for its checks"; exit 1; fi
  unset made
fi

setup() {
  # mktemp first, on its own: cd "" stays where it is, and the trap would then
  # delete the checkout.
  local tmp
  tmp=$(mktemp -d) && [[ -n $tmp && -d $tmp ]] || fail "mktemp -d gave no folder"
  T=$(cd "$tmp" && pwd -P) && [[ -n $T ]] || fail "can't enter $tmp"
  trap 'rm -rf "$T"' EXIT
  export HOME="$T/home" XDG_CONFIG_HOME="$T/home/.config" FAKE="$T/fake" HEEL_ONLY_IN="$T" HEEL_PROC="$T/proc" HERDR_ENV=1 PATH="$root/tests/fakes:$PATH"
  git_as_test
  mkdir -p "$HOME/.claude/skills" "$FAKE" "$T/code"
  : >"$FAKE/calls"
  ln -s "$root/skills/heel-settings" "$HOME/.claude/skills/heel-settings"
  repo="$T/code/app"
  if [[ -z $ready_made ]]; then make_repos "$T"
  else tar -xf "$ready_made" -C "$T" && git -C "$repo" remote set-url origin "$T/origin.git"; fi || fail "couldn't make the repos"
  cd "$repo" || exit 1
}

check() {
  local i=$checks_seen output slot begun
  checks_seen=$((checks_seen + 1)); check_names+=("$1")
  (( (i + check_first) % check_parts == check_part )) || return 0
  [[ -z $check_round || $check_rounds == *$'\n'"$suite:$1 $check_round"$'\n'* ]] || return 0
  if [[ -z $HEEL_SLOTS ]]; then one_check "$1" || failures=$((failures + 1)); return 0; fi
  until read -r -n 1 -t 5 -u 8 slot; do lost_slots; done
  if [[ -n $check_round ]] && (( $(date +%s) >= check_until )); then printf '%s' "$slot" >&8; return 0; fi
  checks_run+=("$i"); output="${HEEL_SLOTS%/*}/$suite.$i"
  echo "$i $1" >>"${HEEL_SLOTS%/*}/$suite.$check_first.begun"
  begun=$SECONDS
  { one_check "$1" >"$output" 8>&-; echo "$? $((SECONDS - begun)) $suite: ${1//_/ }" >"$output.status"; printf '%s' "$slot" >&8; } &
  check_pids[i]=$!
}
# lost_slots: a check that was killed, as when memory runs out, can't put its slot back. Then this does, once.
lost_slots() {
  local i output
  for i in ${checks_run[@]+"${checks_run[@]}"}; do
    output="${HEEL_SLOTS%/*}/$suite.$i"
    if [[ -n ${check_pids[i]:-} ]] && ! kill -0 "${check_pids[i]}" 2>/dev/null && [[ ! -e $output.status ]]; then
      echo "      it was killed" >>"$output"; echo "FAIL  $suite: ${check_names[i]//_/ }" >>"$output"
      echo "137 0 $suite: ${check_names[i]//_/ }" >"$output.status"; printf . >&8
    fi
  done
}
one_check() {
  local status
  ( setup && "$1" ) 2>&1
  status=$?
  if [[ $status -eq 0 ]]; then echo "ok    $suite: ${1//_/ }"; else echo "FAIL  $suite: ${1//_/ }"; fi
  return "$status"
}

# finish: those that ran side by side are printed here, in their order. It leaves a mark, as without this their failures
# would show nowhere: run.sh fails a file that ends without it.
finish() {
  local i output status
  wait; [[ -z $HEEL_SLOTS || ${#checks_run[@]} -eq 0 ]] || lost_slots
  for i in ${checks_run[@]+"${checks_run[@]}"}; do
    output="${HEEL_SLOTS%/*}/$suite.$i" status=""
    cat "$output"
    read -r status _ <"$output.status"
    [[ $status == 0 ]] || failures=$((failures + 1))
  done
  [[ -z $HEEL_SLOTS ]] || : >"${HEEL_SLOTS%/*}/$suite.$check_first.finished"
  [[ $failures -eq 0 ]]; exit
}

fail() { printf '      %s\n' "$@"; exit 1; }

# run <command>...: keeps its output (both streams) in $out and its exit status in $status.
run() {
  out=$("$@" 2>&1)
  status=$?
  [[ ! -s $FAKE/unknown ]] || fail "a fake got a call it doesn't know: $(cat "$FAKE/unknown")"
}

# passes <command>...: it must exit 0. A script under set -e whose last line
# returns 1 fails here, even when what it did and printed is right.
passes() { run "$@"; [[ $status -eq 0 ]] || fail "exit status $status, not 0: $*" "output: $out"; }
# exits <status> <command>...
exits() { local want=$1; shift; run "$@"; [[ $status -eq $want ]] || fail "exit status $status, not $want: $*" "output: $out"; }

equals() { [[ $1 == "$2" ]] || fail "expected: $2" "got:      $1"; }
has() { [[ $out == *"$1"* ]] || fail "output lacks: $1" "output: $out"; }
lacks() { [[ $out != *"$1"* ]] || fail "output has: $1" "output: $out"; }
called() { grep -qF -- "$1" "$FAKE/calls" || fail "never called: $1" "calls: $(cat "$FAKE/calls")"; }
not_called() { ! grep -qF -- "$1" "$FAKE/calls" || fail "called: $1"; }

# --- What the fake herdr and gh answer with: more of it is in dashboard/src/tests/stand_in/ ---

# workspace <id> <path> [<label>] [<agent status>] [<repo key>]: an open worktree workspace.
workspace() {
  jq -nc --arg id "$1" --arg path "$2" --arg label "${3:-$1}" --arg status "${4:-idle}" --arg key "${5:-$repo/.git}" \
    '{workspace_id: $id, label: $label, agent_status: $status,
      worktree: {is_linked_worktree: true, repo_key: $key, checkout_path: $path}}' >>"$FAKE/workspaces"
}

# agent <workspace> <name> <status>
agent() {
  jq -nc --arg ws "$1" --arg name "$2" --arg status "$3" --arg cwd "$PWD" \
    '{workspace_id: $ws, pane_id: $ws, name: $name, agent_status: $status, cwd: $cwd}' >>"$FAKE/agents"
}

# not_topics <agent status>: the sessions of this repo that aren't topics.
not_topics() {
  local label
  for label in coordinator general web-coord; do
    workspace "ws-$label" "$T/worktrees/$label" "$label" "$1"
    agent "ws-$label" "$label" "$1"
  done
}

# screen <workspace> <text>: what the pane of that workspace shows.
screen() { printf '%s\n' "$2" >"$FAKE/screen-$1"; }

# claude_screen <workspace> <conversation> <footer>: a Claude Code screen there.
claude_screen() {
  local rule="────────────────────────────────"
  screen "$1" "$2"$'\n\n'"$rule"$'\n❯\n'"$rule"$'\n'"  $3"
}

# pull <open|merged> <branch> <number> [<head sha>] [<base>]
pull() {
  jq -nc --arg state "$1" --arg branch "$2" --argjson number "$3" --arg head "${4:-}" --arg base "${5:-main}" \
    '{state: $state, branch: $branch, number: $number, headRefOid: $head, base: $base}' >>"$FAKE/pulls"
}

# passed <branch>...: the last commit of each passed the coordinator's final check, and its pull request has that commit.
passed() {
  local branch head
  for branch in "$@"; do
    head=$(git rev-parse "$branch"); git config "branch.$branch.coordChecked" "$head"
    [[ -e $FAKE/pulls ]] || continue
    jq -c --arg branch "$branch" --arg head "$head" 'if .branch == $branch then .headRefOid = $head else . end' "$FAKE/pulls" >"$T/pulls"
    mv "$T/pulls" "$FAKE/pulls"
  done
}

# listening: herdr's socket, at $HERDR_SOCKET_PATH until the check is over.
listening() {
  export HERDR_SOCKET_PATH="$T/s"
  "$HEEL_STAND_IN" socket "$T/s" &
  socket_pid=$!
  disown   # so bash doesn't report its end
  trap 'kill "$socket_pid"; rm -rf "$T"' EXIT
  until [[ -S $T/s ]]; do kill -0 "$socket_pid" 2>/dev/null || fail "no socket"; sleep 0.05; done
}

# session_settings <agent>: what a lead or a worker was given with --settings, which comes last: a file.
session_settings() { cat "$(sed -n "s/^herdr agent start $1 .* --settings //p" "$FAKE/calls")"; }

# worktree <branch>: a linked worktree on a new branch from main. Its path is in $path.
worktree() {
  path="$T/worktrees/${1//\//-}"
  git -C "$repo" worktree add -q -b "$1" "$path" origin/main
}

# by_hand <Key> <value>: the settings of the project app, written by hand, as settings.sh refuses a wrong value.
by_hand() {
  mkdir -p "$HOME/.config/heel/projects"
  printf -- '# app\n\n- %s: %s\n' "$1" "$2" >"$HOME/.config/heel/projects/app.md"
}

# commit <dir> [<message>]: a new commit there. Two on the same parent within a second are one without another message.
commit() { git -C "$1" commit -q --allow-empty -m "${2:-work}"; }
# without_tests <file>...: its lines without the module of its tests, if it's Rust: `#[cfg(test)]`, then `mod <name> {` to its end.
# What else is only for the tests stays, as a line of the program can come behind it. Of several files, each begins with a line
# "==> <file> <==", as head has it.
without_tests() {
  awk '
    FNR == 1 { printf "%s", held; held = ""; inside = 0; if (ARGC > 2) print "==> " FILENAME " <==" }
    inside { if ($0 == "}") inside = 0; next }
    /^#\[/ { held = held $0 "\n"; next }
    held ~ /(^|\n)#\[cfg\(test\)\]\n/ && /^mod [a-z_]+ \{$/ { held = ""; inside = 1; next }
    { printf "%s%s\n", held, $0; held = "" }
    END { printf "%s", held }' "$@"
}
