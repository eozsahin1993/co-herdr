//! What whoever works on Heel needs, and its CI. No part of `heel`, which goes to everybody. tools/run.sh builds and calls it.
//!
//!     tools/run.sh release <word>...              release.rs: a version's tag, its notes, and the release, in CI
//!     tools/run.sh as-merged [<path>...]          as_merged.rs, for the workflows: check a branch with main merged in
//!     tools/run.sh test …                         checks.rs: every check there is. By hand it's tests/run.sh
//!     tools/run.sh touched <since> <main>         checks/touched.rs: which of them go with a change
//!     tools/run.sh before-push …                  before_push.rs: the quick checks before a push. By hand it's tests/before-push.sh
//!     tools/run.sh try [<commit> [<remote>]]      at_github.rs: all checks at GitHub before a push. By hand it's tests/try.sh
//!     tools/run.sh tried [--commit <commit>]      tried.rs, for the workflows: whether the try before a push has checked it all
//!     tools/run.sh ran-at-push                    ran_at_push.rs, for perf.yml: whether the push of a pull request was checked
//!     tools/run.sh perf [--main <path>] [<path>]  example.rs: what the report and usage panes cost, in two minutes
//!     tools/run.sh from-nothing [--no-git]        example.rs: get.sh and heel init with the real downloads, in a throwaway home
//!     tools/run.sh program publish|newest         program.rs, for panes.yml: the ready-made program, and which one is main's

mod as_merged;
mod at_github;
mod before_push;
mod checks;
mod example;
mod program;
mod ran_at_push;
mod release;
mod run;
mod tried;

use run::Stop;
use std::process::ExitCode;

fn main() -> ExitCode {
    let words: Vec<String> = std::env::args_os().skip(1).map(|word| word.to_string_lossy().into_owned()).collect();
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let done = match words[..] {
        ["release", ref words @ ..] => release::run(words),
        ["as-merged", ref paths @ ..] => as_merged::run(paths),
        ["test", ref words @ ..] => checks::run(words),
        ["touched", since, main] => checks::prints_touched(since, main),
        ["before-push", ref words @ ..] => before_push::run(words),
        ["try", ref words @ ..] if words.len() <= 2 => at_github::run(words),
        ["tried"] => tried::run(),
        ["tried", "--commit", commit] => tried::prints_commit(commit),
        ["ran-at-push"] => ran_at_push::run(),
        ["perf", ref words @ ..] => example::perf(words),
        ["from-nothing", ref words @ ..] => example::from_nothing(words),
        ["program", "publish", folder] => program::publish(folder),
        ["program", "newest"] => program::newest(),
        _ => Err(Stop::new("tools/run.sh: there is no such command. tools/src/main.rs says what there is", 2)),
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(stop) => {
            if !stop.why.is_empty() {
                eprintln!("{}", stop.why);
            }
            ExitCode::from(stop.status)
        }
    }
}
