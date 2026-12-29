#!/usr/bin/env bash
# Get Heel's program that belongs to this checkout, ready-made for this machine, and check its checksum: it reads the
# settings and draws the panes. install.sh runs this, and so does settings.sh, a pane or `heel report` when the program
# isn't there, as after a `git pull`. With it there already, it does nothing.
#
#   fetch.sh [--dry-run]
#
# CI builds it for each change of its sources on main (.github/workflows/panes.yml), and
# publishes it as the release panes-<checksum of the sources>.
set -euo pipefail
# shellcheck source=dashboard/binary.sh
source "$(dirname "$0")/binary.sh"
# shellcheck source=dashboard/settings-program.sh
source "$(dirname "$0")/settings-program.sh"

# In `heel update` this runs from a copy of dashboard/ alone.
old_program=""
# shellcheck source=bin/old-names.sh
[[ ! -r $program_dir/../bin/old-names.sh ]] || source "$program_dir/../bin/old-names.sh"

# Those of earlier versions go: a pane that still runs one keeps it.
clear_others() {
  local old
  for old in "$program_dir"/bin/heel-panes-* ${old_program:+"$program_dir/bin/$old_program"-*} "$program_dir"/bin/settings-*; do
    [[ $old != "$program" && $old != "$settings_program" ]] || continue
    # A link that another process is just making (link_settings).
    if [[ $old =~ /settings-[0-9a-f]+\.([0-9]+)$ ]] && kill -0 "${BASH_REMATCH[1]}" 2>/dev/null; then continue; fi
    rm -f "$old"
  done
}
if [[ -x $program ]]; then
  if [[ ${1:-} != --dry-run ]]; then link_settings && clear_others || true; fi
  echo "ok       $program"; exit 0
fi
from="${HEEL_PANES_URL:-https://github.com/eozsahin1993/herdr-heel/releases/download}/panes-$program_key"
if [[ ${1:-} == --dry-run ]]; then echo "would download $from for this machine, to $program"; exit 0; fi

# fail <what happened> <what to do> [<exit status>]: 3 if this machine never gets a ready-made one.
fail() {
  printf 'missing  the program that reads the settings and draws the panes: %s\n         %s\n' "$1" "$2" >&2
  exit "${3:-1}"
}
build="With Rust (https://rustup.rs), this builds it: $program_dir/build.sh"
[[ -n $program_key ]] || fail "can't tell which one belongs to this checkout" "Is git installed, and is $program_dir complete?"
case $(uname -s)-$(uname -m) in
  Darwin-arm64) machine=macos-arm64 ;;
  Darwin-x86_64) machine=macos-x86_64 ;;
  Linux-aarch64|Linux-arm64) machine=linux-arm64 ;;
  Linux-x86_64) machine=linux-x86_64 ;;
  *) fail "there is no ready-made one for $(uname -s) on $(uname -m)" "$build" 3 ;;
esac
command -v curl >/dev/null || fail "curl isn't installed" "Install curl, then run this again: $program_dir/fetch.sh"
if command -v sha256sum >/dev/null; then sum=(sha256sum); else sum=(shasum -a 256); fi

mkdir -p "$program_dir/bin"
temp=$(mktemp -d "$program_dir/bin/new.XXXXXX")
trap 'rm -rf "$temp"' EXIT
name="heel-panes-$machine"
echo "getting  the program that reads the settings and draws the panes, for $machine" >&2
# get <file>: or it says in $why what went wrong, and in $todo what to do. 2 if it isn't there, so that no second try helps.
get() {
  local code status=0
  code=$(curl -fsSL --connect-timeout 10 --max-time 120 -w '%{http_code}' -o "$temp/$1" "$from/$1" 2>"$temp/problem") || status=$?
  [[ $status -ne 0 ]] || return 0
  # 37: the same for a folder.
  if [[ $code == 404 || $status == 37 ]]; then
    why="it isn't published yet for this version ($program_key)"
    todo="CI builds it within minutes of a change on main: then run $program_dir/fetch.sh. For a change of your own: $build"
    return 2
  fi
  todo="Run this again: $program_dir/fetch.sh"
  if [[ $code == [45]* ]]; then why="the download failed, as the server answered with the error $code"; return 1; fi
  why="the download failed: $(grep '^curl: ' "$temp/problem" | tail -n 1 | grep . || echo "curl ended with $status")"
  case $status in
    5|6|7) todo="Are you online? Then run this again: $program_dir/fetch.sh" ;;
    23) todo="Is there room on the disk? Then run this again: $program_dir/fetch.sh" ;;
  esac
  return 1
}
# download: that and its checksum, which has to be right.
download() {
  local want got
  get SHA256SUMS || return
  want=$(awk -v name="$name" '$2 == name { print $1 }' "$temp/SHA256SUMS")
  if [[ -z $want ]]; then
    why="what came isn't the list of checksums, or has none for $machine"
    todo="Does this network want you to log in first? Then run this again: $program_dir/fetch.sh"
    return 1
  fi
  get "$name" || return
  got=$("${sum[@]}" <"$temp/$name" | awk '{ print $1 }')
  [[ $got != "$want" ]] || return 0
  rm -f "$temp/$name"
  why="its checksum is wrong, so it wasn't installed"
  todo="Try again: $program_dir/fetch.sh. If it stays wrong, please report it"
  return 1
}
# A connection can break for a moment. That is no reason yet to say that there is no program.
for try in 1 2 3; do
  status=0; download || status=$?
  [[ $status -eq 1 && $try -lt 3 ]] || break
  sleep $((try * ${HEEL_FETCH_PAUSE:-1}))
done
[[ $status -eq 0 ]] || fail "$why" "$todo"
chmod 755 "$temp/$name"
"$temp/$name" theme >/dev/null 2>&1 || fail "the ready-made one doesn't run on this machine" "$build" 3

mv -f "$temp/$name" "$program"  # into its place at once
link_settings
clear_others
echo "installed $program"
