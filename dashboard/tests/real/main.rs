//! What needs the real thing: the scripts of Heel and its program as processes of their own, with the real git, hooks, locks and signals.
//! What a command says of what there is belongs in its own tests, in the made-up world of dashboard/src/tests/world.rs, which take no time.
//!
//! `cargo test --test real <name>` runs a few of them.

mod calls;
mod check;
mod cleanup;
mod guard;
mod handover;
mod lead;
mod listen;
mod may_merge;
mod quiet;
mod restart;
mod review;
mod start;
mod sweep_loop;
mod tell_agent;
#[path = "../throwaway/mod.rs"]
mod throwaway;
mod topic;
mod turns;
mod wait_agent;
mod waiting;
mod watch_ci;
mod without_program;
