//! The program itself, as people and scripts run it: for what a made-up world can't show, such as processes, terminals, links that
//! another program follows, and how it ends. Each test has a home folder of its own, with the real git, and the made-up herdr, GitHub
//! and Claude Code of the shell tests. All else is checked beside the code, in src/, where it takes a tenth of the time.
//!
//! With HEEL_PROGRAM it's another one than cargo's own, such as the one that is about to be published.

mod help;
mod home;
mod init;
mod key;
mod layout;
mod open;
mod queue;
#[path = "../../src/tests/real_git.rs"]
mod real_git;
mod report;
mod resume;
mod settings;
mod show;
mod sidebar;
mod status_line;
mod table;
mod terminal;
mod usage;
