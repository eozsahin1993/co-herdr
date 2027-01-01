#!/usr/bin/env bash
# Get Heel's program that belongs to this checkout, ready-made for this machine, and check its checksum. install.sh runs this,
# and so does whatever needs the program when it isn't there, as after a `git pull`: it sets HEEL_RAN to what the user ran, so
# that this can say what to run again. With the program there already, it does nothing.
#
#   fetch.sh [--dry-run | --newest]
#
# --newest: the one of main's last version that has one, beside this checkout's and under its own name. It's for `heel update`, from a
# version whose program can't be had: see bin/heel.
#
# `heel update` of every earlier version runs this one of the new version, in a folder without bin/ beside it.
# CI builds it for each change of its sources on main (.github/workflows/panes.yml), and
# publishes it as the release panes-<checksum of the sources>.
# It exits with 3 if this machine never gets a ready-made one, and with 4 if it isn't published yet.
set -euo pipefail
# shellcheck source=dashboard/binary.sh
source "$(dirname "$0")/binary.sh"
# shellcheck source=dashboard/settings-program.sh
source "$(dirname "$0")/settings-program.sh"

# Those of earlier versions go: a pane that still runs one keeps it.
clear_others() {
  local old
  for old in "$program_dir"/bin/heel-* "$program_dir"/bin/settings-*; do
    [[ $old != "$program" && $old != "$settings_program" ]] || continue
    # A link that another process is just making (link_settings).
    if [[ $old =~ /settings-[0-9a-f]+\.([0-9]+)$ ]] && kill -0 "${BASH_REMATCH[1]}" 2>/dev/null; then continue; fi
    rm -f "$old"
  done
}
releases=${HEEL_PANES_URL:-https://github.com/eozsahin1993/herdr-heel/releases/download}
if [[ ${1:-} == --newest ]]; then
  program_key=$(curl -fsSL --retry 2 --connect-timeout 10 --max-time 30 "$releases/panes-newest/key" 2>/dev/null) || program_key=""
  [[ $program_key =~ ^[0-9a-f]{12}$ ]] || { echo "missing  Heel's newest program: GitHub couldn't be asked which one that is" >&2; exit 1; }
  program="$program_dir/bin/heel-$program_key"
  # It's not this checkout's, so nothing else has to do with it.
  link_settings() { :; }
  clear_others() { :; }
fi
if [[ -x $program ]]; then
  if [[ ${1:-} != --dry-run ]]; then link_settings && clear_others || true; fi
  echo "ok       $program"; exit 0
fi
from="$releases/panes-$program_key"
if [[ ${1:-} == --dry-run ]]; then echo "would download $from for this machine, to $program"; exit 0; fi

again=${HEEL_RAN:-$program_dir/fetch.sh}
# has_place: a folder for it. Without mkdir -p: the checkout can be gone by now, and must not come back with nothing else in it.
has_place() { mkdir "$program_dir/bin" 2>/dev/null || [[ -d $program_dir/bin ]]; }
# fail <what happened> <what to do> [<exit status>]
fail() {
  { has_place && echo "$program_key" >"$program_dir/bin/failed"; } 2>/dev/null || true  # see fetch_failed: by its key
  printf "missing  Heel's program%s: %s\n         %s\n" "${HEEL_RAN:+, which $HEEL_RAN needs}" "$1" "$2" >&2
  exit "${3:-1}"
}
build="With Rust (https://rustup.rs), this builds it: $program_dir/build.sh${HEEL_RAN:+. Then run this again: $HEEL_RAN}"
[[ -n $program_key ]] || fail "can't tell which one belongs to this checkout" "Is git installed, and is $program_dir complete?"
case $(uname -s)-$(uname -m) in
  Darwin-arm64) machine=macos-arm64 ;;
  Darwin-x86_64) machine=macos-x86_64 ;;
  Linux-aarch64|Linux-arm64) machine=linux-arm64 ;;
  Linux-x86_64) machine=linux-x86_64 ;;
  *) fail "there is no ready-made one for $(uname -s) on $(uname -m)" "$build" 3 ;;
esac
command -v curl >/dev/null || fail "curl isn't installed" "Install curl, then run this again: $again"
if command -v sha256sum >/dev/null; then sum=(sha256sum); else sum=(shasum -a 256); fi

{ has_place && temp=$(mktemp -d "$program_dir/bin/new.XXXXXX"); } 2>/dev/null \
  || fail "nothing can be written to $program_dir/bin" "Is that folder yours, and is there room on the disk? Then run this again: $again"
trap 'rm -rf "$temp"' EXIT
name="heel-$machine"
echo "getting  Heel's program, for $machine" >&2
# get <file>: or it says in $why what went wrong, and in $todo what to do. 4 if it isn't there, so that no second try helps.
get() {
  local code status=0
  code=$(curl -fsSL --connect-timeout 10 --max-time 120 -w '%{http_code}' -o "$temp/$1" "$from/$1" 2>"$temp/problem") || status=$?
  [[ $status -ne 0 ]] || return 0
  # 37: the same for a folder.
  if [[ $code == 404 || $status == 37 ]]; then
    why="it isn't published yet for this version ($program_key)"
    todo="CI builds it within minutes of a change on main: then run this again: $again. For a change of your own: $build"
    return 4
  fi
  todo="Run this again: $again"
  if [[ $code == [45]* ]]; then why="the download failed, as the server answered with the error $code"; return 1; fi
  why="the download failed: $(grep '^curl: ' "$temp/problem" | tail -n 1 | grep . || echo "curl ended with $status")"
  case $status in
    5|6|7) todo="Are you online? Then run this again: $again" ;;
    23) todo="Is there room on the disk? Then run this again: $again" ;;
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
    todo="Does this network want you to log in first? Then run this again: $again"
    return 1
  fi
  get "$name" || return
  got=$("${sum[@]}" <"$temp/$name" | awk '{ print $1 }')
  [[ $got != "$want" ]] || return 0
  rm -f "$temp/$name"
  why="its checksum is wrong, so it wasn't installed"
  todo="Run this again: $again. If it stays wrong, please report it"
  return 1
}
# A connection can break for a moment. That is no reason yet to say that there is no program.
for try in 1 2 3; do
  status=0; download || status=$?
  [[ $status -eq 1 && $try -lt 3 ]] || break
  sleep $((try * ${HEEL_FETCH_PAUSE:-1}))
done
[[ $status -eq 0 ]] || fail "$why" "$todo" "$status"
chmod 755 "$temp/$name"
"$temp/$name" theme >/dev/null 2>&1 || fail "the ready-made one doesn't run on this machine" "$build" 3

mv -f "$temp/$name" "$program"  # into its place at once
link_settings
clear_others
rm -f "$program_dir/bin/failed"
echo "installed $program"
