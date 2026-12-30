//! Two made-up kinds of agent, for the tests: that all goes by what agents/ says of each. No real agent works this way.

use crate::agents::{Agent, Runs};
use crate::ask::{Group, Result};

pub const MADE_UP: &[&dyn Agent] = &[&Other, &Bare];

/// It has all that a kind for leads and workers can have.
struct Other;

impl Agent for Other {
    fn kind(&self) -> &'static str {
        "other"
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
