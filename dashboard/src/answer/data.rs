//! The agent that is to get the answer, as herdr has it.

use super::logic::No;
use crate::agents::{self, Agent};
use crate::ask::{herdr, set};

pub struct Its<'a> {
    name: &'a str,
    /// How a question of its looks, and which key closes it.
    kind: &'static dyn Agent,
}

impl<'a> Its<'a> {
    /// With its state.
    pub fn find(name: &'a str) -> Result<(Self, String), No> {
        let agent = herdr::agent(name).map_err(|_| No::Gone)?;
        let state = agent.status.ok_or(No::Gone)?;
        Ok((Its { name, kind: agents::seen(agent.kind.as_deref()) }, state))
    }

    /// The question that it shows now, if it's blocked by one.
    pub fn asks(&self) -> Option<String> {
        herdr::agent(self.name).ok().filter(|agent| agent.is_blocked())?;
        self.question()
    }

    /// The question that it shows. None if it shows none, such as an approval.
    pub fn question(&self) -> Option<String> {
        self.kind.question(&herdr::read(self.name, &["--source", "visible"]).ok()?)
    }

    /// Whether its turn ended with that key.
    pub fn closes(&self) -> Result<bool, No> {
        herdr::press(self.name, self.kind.closes_question()).map_err(|failed| No::Failed(failed.to_string()))?;
        Ok(herdr::waits(self.name, &["idle", "done"], Some(&set("ANSWER_WAIT_MS").unwrap_or("5000".to_owned()))))
    }

    pub fn is_told(&self, prompt: &str) -> Result<(), No> {
        herdr::prompt(self.name, prompt).map_err(|failed| No::Failed(failed.to_string()))
    }
}
