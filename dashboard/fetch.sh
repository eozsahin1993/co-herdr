#!/usr/bin/env bash
# Get co-herdr's program that belongs to this checkout, ready-made for this machine, and check its checksum: it reads the
# settings and draws the panes. install.sh runs this, and so does settings.sh, a pane or `coh report` when the program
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

# Those of earlier versions go: a pane that still runs one keeps it.
clear_others() {
  local old
  for old in "$program_dir"/bin/coh-panes-* "$program_dir"/bin/settings-*; do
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
from="${COH_PANES_URL:-https://github.com/eozsahin1993/herdr-heel/releases/download}/panes-$program_key"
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
name="coh-panes-$machine"
echo "getting  the program that reads the settings and draws the panes, for $machine" >&2
get() { curl -fsSL --retry 2 --connect-timeout 10 --max-time 120 -o "$temp/$1" "$from/$1" 2>"$temp/problem"; }
status=0
{ get SHA256SUMS && get "$name"; } || status=$?
if [[ $status -ne 0 ]]; then
  # 22: the server answered, and hasn't got it. 37 is the same for a folder.
  if [[ $status == 22 || $status == 37 ]]; then
    fail "it isn't published yet for this version ($program_key)" \
      "CI builds it within minutes of a change on main: then run $program_dir/fetch.sh. For a change of your own: $build"
  fi
  fail "the download failed: $(tail -n 1 "$temp/problem")" "Once you're online, run this again: $program_dir/fetch.sh"
fi
want=$(awk -v name="$name" '$2 == name { print $1 }' "$temp/SHA256SUMS")
got=$("${sum[@]}" <"$temp/$name" | awk '{ print $1 }')
[[ -n $want && $got == "$want" ]] || fail "its checksum is wrong, so it wasn't installed" "Try again: $program_dir/fetch.sh. If it stays wrong, please report it"
chmod 755 "$temp/$name"
"$temp/$name" theme >/dev/null 2>&1 || fail "the ready-made one doesn't run on this machine" "$build" 3

mv -f "$temp/$name" "$program"  # into its place at once
link_settings
clear_others
echo "installed $program"
