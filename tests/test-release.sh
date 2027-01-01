#!/usr/bin/env bash
# What a release starts on a real Mac before it's published: Heel's own program, alone in a folder. The rest of release/release.sh is
# checked in tests/checks/release.rs.
# shellcheck source=tests/lib.sh
source "$(dirname "$0")/lib.sh"

# It's in no clone there, and the folder it's run in can have scripts of the same names.
alone_it_runs_no_script_of_the_folder_it_is_in() {
  local script="$T/else/skills/heel-kickoff/start-lead.sh"
  mkdir "$T/alone"; cp "$program" "$T/alone/heel-macos-arm64"
  mkdir -p "$T/else/bin" "${script%/*}"; printf '#!/bin/sh\ntouch "%s/ran"\n' "$T" | tee "$script" >"$T/else/bin/installed.sh"
  chmod +x "$script" "$T/else/bin/installed.sh"; git init -q "$T/else"; cd "$T/else" || exit 1
  passes "$T/alone/heel-macos-arm64" theme
  exits 127 "$T/alone/heel-macos-arm64" start-worker fix/x
  [[ ! -e $T/ran ]] || fail "it ran a script of the folder it's in"
}

check alone_it_runs_no_script_of_the_folder_it_is_in
finish
