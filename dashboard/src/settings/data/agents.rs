//! What the settings ask a kind of agent. What is special about each is in agents/.

use crate::agents::{self, Agent, Runs};
use crate::ask::{Failed, Group};
use crate::settings::logic::catalog::DEFAULT;
use crate::settings::logic::in_force::Result;
use crate::settings::logic::rows::Offers;

#[derive(Clone, Copy)]
pub struct Agents {
    /// For the pane: what is asked goes on when Ctrl-C is pressed there, and nothing is printed into it.
    pub apart: bool,
}

impl Agents {
    /// Those that Heel works with.
    pub fn all() -> Vec<String> {
        agents::all().into_iter().map(|agent| agent.kind().to_owned()).collect()
    }

    /// The models and efforts to choose from. None for a kind that isn't known here.
    pub fn offers(kind: &str) -> Offers {
        agents::of(kind).map(|agent| Offers { models: agent.models(), efforts: agent.efforts() }).unwrap_or_default()
    }

    fn of(self, kind: &str) -> Result<&'static dyn Agent> {
        agents::of(kind).map_err(|why| {
            if !self.apart {
                eprintln!("{why}");
            }
            "nothing was set".to_owned()
        })
    }

    /// The one that the settings have, for what depends on it.
    fn set(self, kind: &str) -> Result<&'static dyn Agent> {
        self.of(kind).map_err(|no| format!("{no}. Set another Agent first, as with: settings.sh set Agent {DEFAULT}"))
    }

    /// Fails if Heel doesn't work with that kind: leads would be started on it, and nothing here could read their screens.
    pub fn works_with(self, kind: &str) -> Result<()> {
        self.of(kind).map(|_| ())
    }

    /// What it starts ends with it: an agent would go on after the time limit.
    fn group(self) -> Group {
        if self.apart {
            Group::Own
        } else {
            Group::Tied
        }
    }

    /// The least that it can compact at, in tokens.
    pub fn least_compact(self, kind: &str) -> Result<u64> {
        self.set(kind)?.least_compact().ok_or_else(|| format!("nobody knows what {kind} can compact at"))
    }

    /// Whether it can run with that model and that effort, each "" for none. What to know about them, and if it can't, why.
    pub fn check(self, kind: &str, model: &str, effort: &str) -> Result<String> {
        match self.set(kind)?.check(self.group(), model, effort).map_err(|failed| not_set(&failed))? {
            Runs::Yes(note) => Ok(note),
            Runs::No(why) => Err(why),
        }
    }

    /// What it would run as now with that model, or with "" for none: the model and the effort, with a tab between.
    pub fn runs_as(self, kind: &str, model: &str) -> Result<String> {
        let now = self.of(kind)?.runs_as(self.group(), model).map_err(|failed| not_set(&failed))?;
        Ok(now.map(|(model, effort)| format!("{model}\t{effort}")).unwrap_or_default())
    }
}

fn not_set(failed: &Failed) -> String {
    format!("{failed}, so nothing was set")
}
