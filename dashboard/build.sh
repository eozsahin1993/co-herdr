#!/usr/bin/env bash
# Build the panes' program from this checkout, with cargo: for work on co-herdr itself. To use
# co-herdr, fetch.sh gets a ready-made one.
#
#   build.sh [<target>]   for this machine, or for that Rust target
set -euo pipefail
# shellcheck source=dashboard/binary.sh
source "$(dirname "$0")/binary.sh"

command -v cargo >/dev/null || { echo "build: this needs cargo: install Rust from https://rustup.rs" >&2; exit 1; }
cd "$program_dir"
CARGO_TARGET_DIR="$program_dir/target" cargo build --release --locked --quiet ${1:+--target "$1"}
mkdir -p bin
# Into its place at once: a pane may start meanwhile.
new=$(mktemp "bin/new.XXXXXX")
cp "target/${1:+$1/}release/coh-panes" "$new"
chmod 755 "$new"
mv -f "$new" "$program"
echo "built    $program"
