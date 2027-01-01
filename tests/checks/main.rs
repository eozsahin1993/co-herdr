//! The checks of what is outside of Heel's program, in Rust. `tests/run.sh` runs them, and
//! `cargo test --manifest-path tools/Cargo.toml <name>` a few of them.

mod as_merged;
mod at_github;
mod before_push;
mod check;
mod get;
mod heel;
mod install;
mod made_up;
mod release;
mod run;
mod shell;
mod terminal;
mod uninstall;
mod version;
mod version_program;
mod workflows;
