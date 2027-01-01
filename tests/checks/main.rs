//! The checks of what is outside of Heel's program, in Rust. Those in shell are in tests/test-*.sh, and move here. `tests/run.sh --lints`
//! runs them, and `cargo test --manifest-path tools/Cargo.toml <name>` a few of them.

mod as_merged;
mod at_github;
mod before_push;
mod check;
mod get;
mod heel;
mod install;
mod release;
mod run;
mod terminal;
mod uninstall;
mod version;
mod version_program;
mod workflows;
