#!/usr/bin/env bash
# What whoever works on Heel needs, and its CI. It's in Rust, in src/ here, and built as it's called: src/main.rs says what there is.
# At GitHub it's with the Rust that the machine has already, and not the one that a workflow names for Heel's program. Whatever that
# is, the tools give it on to what they call.
export HEEL_TOOLCHAIN=${RUSTUP_TOOLCHAIN:-}
if [[ ${GITHUB_ACTIONS:-} == true ]]; then export RUSTUP_TOOLCHAIN=stable; fi
exec cargo run --quiet --locked --manifest-path "$(dirname "$0")/Cargo.toml" -- "$@"
