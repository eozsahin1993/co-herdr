#!/usr/bin/env bash
# Build the panes' program from this checkout, with cargo: for work on co-herdr itself. To use
# co-herdr, fetch.sh gets a ready-made one.
#
#   build.sh [<target>]   for this machine, or for that Rust target
#
# On Linux, one for the Mac needs cargo-zigbuild and Zig, with the versions of .github/workflows/panes.yml.
set -euo pipefail
# shellcheck source=dashboard/binary.sh
source "$(dirname "$0")/binary.sh"
# shellcheck source=dashboard/settings-program.sh
source "$(dirname "$0")/settings-program.sh"

command -v cargo >/dev/null || { echo "build: this needs cargo: install Rust from https://rustup.rs" >&2; exit 1; }
cd "$program_dir"
build=build
if [[ ${1:-} == *-apple-darwin && $(uname -s) != Darwin ]]; then
  build=zigbuild
  # As a Mac builds it: for the oldest macOS that Rust can, and with no library that it doesn't use.
  MACOSX_DEPLOYMENT_TARGET=$(rustc --print deployment-target --target "$1" | cut -d= -f2)
  export MACOSX_DEPLOYMENT_TARGET RUSTFLAGS="-C link-arg=-Wl,-dead_strip_dylibs"
fi
CARGO_TARGET_DIR="$program_dir/target" cargo "$build" --release --locked --quiet ${1:+--target "$1"}
mkdir -p bin
# Into its place at once: a pane may start meanwhile.
new=$(mktemp "bin/new.XXXXXX")
cp "target/${1:+$1/}release/coh-panes" "$new"
chmod 755 "$new"
mv -f "$new" "$program"
link_settings
echo "built    $program"
