//! Two made-up kinds of agent, for the tests: that all goes by what agents/ says of each. No real agent works this way. And what
//! agents/claude.sh says, for as long as scripts still go by it: the program has to say the same.

use crate::agents::{Agent, Runs, Start, Topic};
use crate::ask::{Group, Result};
use std::io::Write as _;
use std::process::{Command, Stdio};
use std::thread;

pub const MADE_UP: &[&dyn Agent] = &[&Other, &Bare];

/// It has all that a kind for leads and workers can have.
struct Other;

impl Agent for Other {
    fn kind(&self) -> &'static str {
        "other"
    }

    fn name(&self) -> &'static str {
        "Other"
    }

    fn starts(&self, topic: &Topic) -> std::result::Result<Start, String> {
        if topic.mode == "acceptEdits" {
            return Err("Other can't accept edits alone".to_owned());
        }
        let mut args = vec![format!("--as={}", topic.role.word()), format!("--checks={}", topic.mode)];
        let given = [("--brain", topic.model), ("--heat", topic.effort)].into_iter().filter(|(_, value)| !value.is_empty());
        args.extend(given.map(|(name, value)| format!("{name}={value}")));
        Ok(Start { args, ..Start::default() })
    }

    fn resumes(&self, talk: &str) -> Option<Vec<String>> {
        Some(vec![format!("--again={talk}")])
    }

    fn not_for_others(&self) -> &'static [&'static str] {
        &["OTHER_LEADS"]
    }

    fn models(&self) -> &'static [&'static str] {
        &["big", "small"]
    }

    fn efforts(&self) -> &'static [&'static str] {
        &["hot"]
    }

    fn check(&self, _: Group, _: &str, effort: &str) -> Result<Runs> {
        Ok(if effort == "cold" { Runs::No("Other has no effort cold".to_owned()) } else { Runs::Yes(String::new()) })
    }

    fn runs_as(&self, _: Group, model: &str) -> Result<Option<(String, String)>> {
        Ok(Some((if model.is_empty() { "small" } else { model }.to_owned(), "hot".to_owned())))
    }

    fn shows_job(&self, screen: &str) -> bool {
        screen.lines().any(|line| line.strip_prefix("jobs: ").is_some_and(|count| !count.starts_with('0')))
    }

    fn question(&self, screen: &str) -> Option<String> {
        screen.contains("PICK ONE").then(|| screen.to_owned())
    }

    fn closes_question(&self) -> &'static str {
        "ctrl+x"
    }
}

/// It has only what none can do without.
struct Bare;

impl Agent for Bare {
    fn kind(&self) -> &'static str {
        "bare"
    }

    fn name(&self) -> &'static str {
        "Bare"
    }

    fn starts(&self, _: &Topic) -> std::result::Result<Start, String> {
        Ok(Start::default())
    }

    fn check(&self, _: Group, _: &str, _: &str) -> Result<Runs> {
        Ok(Runs::Yes(String::new()))
    }

    fn shows_job(&self, _: &str) -> bool {
        true
    }

    fn question(&self, _: &str) -> Option<String> {
        None
    }

    fn closes_question(&self) -> &'static str {
        "esc"
    }
}

/// How that ends in shell, with the functions of claude.sh there, `args` from $1 on, and that to read. In a made-up world its home
/// folder is that of the world.
pub fn shell(script: &str, args: &[&str], input: &str) -> (bool, String) {
    let load = concat!(env!("CARGO_MANIFEST_DIR"), "/../agents/load.sh");
    let script = format!("set -euo pipefail; source \"$0\"; use_agent claude; {script}");
    let mut bash = Command::new("bash");
    bash.args(["-c", &script, load]).args(args).env("HOME", crate::home());
    let mut bash = bash.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    let (mut stdin, input) = (bash.stdin.take().unwrap(), input.to_owned());
    thread::spawn(move || drop(stdin.write_all(input.as_bytes()))); // it may end before it has read all
    let end = bash.wait_with_output().unwrap();
    assert_eq!(String::from_utf8_lossy(&end.stderr), "", "{script}");
    (end.status.success(), String::from_utf8(end.stdout).unwrap().trim_end().to_owned())
}
