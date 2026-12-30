#!/usr/bin/env bash
# Prints where the made-up herdr, gh and claude of the tests are, one program for all, which tests/fakes/ calls. They are in Rust, in
# dashboard/src/tests/stand_in/, as the tests of Heel's own program use them too. After a change of them, or in a new checkout, it's built
# here first, with cargo.
set -euo pipefail
cd "$(dirname "$0")/../dashboard"
key=$(cat Cargo.lock src/tests/stand_in/*.rs | git hash-object --stdin)
program="$PWD/target/stand-in/${key:0:12}"
if [[ ! -x $program ]]; then
  command -v cargo >/dev/null || { echo "stand-in: the tests need cargo: install Rust from https://rustup.rs" >&2; exit 1; }
  CARGO_TARGET_DIR="$PWD/target" cargo build --quiet --locked --example stand-in >&2
  mkdir -p "${program%/*}"
  # Into its place at once: another test may look for it meanwhile.
  new=$(mktemp "$program.XXXXXX")
  cp target/debug/examples/stand-in "$new"
  chmod 755 "$new"
  mv -f "$new" "$program"
fi
echo "$program"
