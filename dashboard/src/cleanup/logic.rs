//! Where /heel cleanup was typed, and what that means for a topic.

use crate::shared::agent::Agent;
use crate::shared::topic::Space;
use crate::sweep::logic::turn_of;

#[derive(Debug, PartialEq)]
pub enum Call<'a> {
    /// What the user typed: a topic, if one was named, and the state of one that they have seen and want to drop.
    Typed { topic: &'a str, state: &'a str },
    /// Once the turn is over.
    Later { space: &'a str, pane: &'a str, label: &'a str, state: &'a str },
    /// Several topics.
    Several,
}

pub fn call<'a>(words: &[&'a str]) -> Option<Call<'a>> {
    Some(match *words {
        ["--later", space, pane, label] => Call::Later { space, pane, label, state: "" },
        ["--later", space, pane, label, state] => Call::Later { space, pane, label, state },
        [] | ["", ..] => Call::Typed { topic: "", state: "" },
        ["--drop", state] if !state.is_empty() => Call::Typed { topic: "", state },
        [word, ..] if word.starts_with('-') => return None,
        [topic] => Call::Typed { topic, state: "" },
        _ => Call::Several,
    })
}

/// What a workspace is, for this.
#[derive(Debug, PartialEq)]
pub enum Kind<'a> {
    /// With the folder of its worktree.
    Coordinator(&'a str),
    Topic(&'a str),
    General,
    /// A coordinator's, of a project without a repository.
    NoRepo,
    Other,
}

pub fn kind(space: &Space) -> Kind<'_> {
    let is_coordinators = space.label == "coordinator" || space.label.ends_with("-coord");
    let path = space.path.as_deref().unwrap_or_default();
    if !space.linked || path.is_empty() {
        // The main checkout of a repository can be called so, too.
        let folder = path.rsplit('/').next().unwrap_or_default();
        return if space.label.ends_with("-coord") && space.label != folder { Kind::NoRepo } else { Kind::Other };
    }
    match space.label.as_str() {
        "general" => Kind::General,
        _ if is_coordinators => Kind::Coordinator(path),
        _ => Kind::Topic(path),
    }
}

/// Whether that is a name of this topic: its workspace's label, or its branch.
pub fn is_named(topic: &str, label: &str, branch: Option<&str>) -> bool {
    let same = |other: &str| other.replace('/', "-") == topic.replace('/', "-");
    same(label) || branch.is_some_and(same)
}

/// What the looks at the lead have found so far, until its turn is over.
#[derive(Debug, Default)]
pub struct Turn {
    /// So many looks in a row found it through, and its last turn at the first of them.
    quiet: usize,
    last: String,
}

#[derive(Debug, PartialEq)]
pub enum Then {
    Again,
    /// That turn is over, in the words of turn_of.
    Over(String),
    /// The user went on with it after all.
    WentOn,
}

impl Turn {
    /// One more look, about a second after the last. None if herdr gave no answer.
    pub fn look(&mut self, agents: Option<&[Agent]>, pane: &str) -> Then {
        let its = agents.map(|agents| agents.iter().find(|agent| agent.pane.as_deref() == Some(pane)));
        let is_through = match its {
            None => false,
            // One that is gone was closed by hand: its turn is over too.
            Some(None) => true,
            Some(Some(agent)) => matches!(agent.status.as_deref(), Some("idle" | "done")),
        };
        if !is_through {
            return if self.quiet > 0 { Then::WentOn } else { Then::Again };
        }
        if self.quiet == 0 {
            self.last = turn_of(agents.unwrap_or_default(), pane);
        }
        self.quiet += 1;
        if self.quiet < 3 {
            Then::Again
        } else {
            Then::Over(self.last.clone())
        }
    }
}
