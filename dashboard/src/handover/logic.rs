//! What the lead told, and whether its topic is as it says.

use crate::shared::ci::{Last, LastEnd, Went};
use crate::shared::turn::State;
use std::path::PathBuf;

pub const FIELDS: [&str; 4] = ["user", "tested", "review", "open"];
/// How many characters each may have.
const MOST: usize = 800;

/// The lines that it gave.
#[derive(Debug, Default, PartialEq)]
pub struct Fields {
    /// The first line that is in none.
    pub stray: Option<String>,
    /// Each with its text, in the order that they came in.
    told: Vec<(&'static str, String)>,
}

impl Fields {
    pub fn read(text: &str) -> Self {
        let (mut fields, mut at) = (Fields::default(), None);
        for line in text.split('\n') {
            if let Some((name, text)) = begins(line) {
                let told = &mut fields.told;
                let its = told.iter().position(|(its, _)| *its == name).unwrap_or_else(|| {
                    told.push((name, String::new()));
                    told.len() - 1
                });
                told[its].1.push_str(text);
                at = Some(its);
            } else if let Some(at) = at {
                let text: &mut String = &mut fields.told[at].1;
                text.push('\n');
                text.push_str(line);
            } else if fields.stray.is_none() && !line.trim().is_empty() {
                fields.stray = Some(line.to_owned());
            }
        }
        for (_, text) in &mut fields.told {
            *text = text.trim().to_owned();
        }
        fields.told.retain(|(_, text)| !text.is_empty());
        fields
    }

    fn has(&self, name: &str) -> bool {
        self.told.iter().any(|(its, _)| *its == name)
    }

    /// That is its text if it has none.
    pub fn has_at_least(&mut self, name: &'static str, text: &str) {
        if !self.has(name) {
            self.told.push((name, text.to_owned()));
        }
    }

    /// The text of each, in the order of `FIELDS`.
    pub fn all(self) -> [Option<String>; 4] {
        FIELDS.map(|name| self.told.iter().find(|(its, _)| *its == name).map(|(_, text)| text.to_owned()))
    }
}

/// The field that a line begins, and what it has of it.
fn begins(line: &str) -> Option<(&'static str, &str)> {
    let (name, text) = line.trim_start().split_once(':')?;
    Some((FIELDS.into_iter().find(|field| *field == name)?, text.trim_start()))
}

/// Why nothing can be handed over, whatever it told.
pub enum No {
    /// It's a worker.
    Worker,
    /// herdr has no name for it.
    Name,
    /// That failed.
    Failed(String),
    NotWritten(PathBuf),
}

/// How the topic stands.
pub struct Topic {
    /// The branch that is checked out, or "".
    pub branch: String,
    /// The commit that it's at, or "" without one.
    pub head: String,
    /// How many files aren't committed.
    pub changed: usize,
    /// The project has no agents review its topics.
    pub no_reviews: bool,
    pub reviewed: Option<Reviewed>,
    pub pull: Pull,
}

/// The commit that agents have reviewed.
pub struct Reviewed {
    pub commit: String,
    pub stands: Stands,
}

/// Where that is, seen from the last commit.
#[derive(PartialEq)]
pub enum Stands {
    /// It's that one, or so many before it.
    Before(usize),
    /// The branch was set back from it.
    After,
    /// The branch no longer has it.
    Gone,
}

pub enum Pull {
    /// It has no branch, or no remote.
    NotAsked,
    /// GitHub can't say.
    Unread(Pushed),
    None,
    /// With how CI went, for one that is to be ready.
    Open {
        number: i64,
        head: String,
        draft: bool,
        ci: Option<Ci>,
    },
}

/// What the remote itself says if GitHub can't.
pub enum Pushed {
    NotAsked,
    Unread,
    /// The commit that it has of the branch.
    At(Option<String>),
}

pub struct Ci {
    /// None if it can't be read.
    pub went: Option<Went>,
    /// The commit was made just now, so a run may only be about to begin.
    pub is_new: bool,
}

/// Why it isn't as it says.
#[derive(Debug, PartialEq)]
pub enum Wrong {
    Stray(String),
    Long { field: &'static str, has: usize, most: usize },
    NoBranch,
    Changed(usize),
    SetBack { reviewed: String, head: String },
    NoReview { branch: String, of: Option<String> },
    NotPushed { branch: String, head: String, there: Option<String> },
    NoPull(String),
    Behind { number: i64, there: String, head: String },
    OnlyTried { branch: String, commit: String },
    NoRunYet { branch: String, commit: String },
    StillRuns { workflow: String, branch: String },
    NotGreen { workflow: String, end: String },
    Missing(&'static str),
}

/// What goes along with it, looked up and not claimed.
#[derive(Debug, PartialEq)]
pub enum Fact {
    NoGitHub,
    NotKnownIfPushed,
    Pull { number: i64, draft: bool },
    NoCi,
    NoRun,
    Skipped(String),
    Green,
    At(String),
    Reviewed { commit: String, ago: usize },
}

/// All that is wrong with a handover, and what to say along with it.
pub fn weigh(state: &State, fields: &Fields, topic: Option<&Topic>) -> (Vec<Wrong>, Vec<Fact>) {
    let ready = *state == State::Ready;
    let mut wrong: Vec<Wrong> = fields.stray.iter().cloned().map(Wrong::Stray).collect();
    let long = |(field, text): &(&'static str, String)| {
        let has = text.chars().count();
        (has > MOST).then_some(Wrong::Long { field, has, most: MOST })
    };
    wrong.extend(fields.told.iter().filter_map(long));
    let mut facts = vec![];
    if let Some(topic) = topic {
        if ready {
            wrong.extend(topic.isnt_done());
        }
        topic.is_there(ready, &mut wrong, &mut facts);
        if !topic.head.is_empty() {
            facts.push(Fact::At(topic.head.clone()));
        }
        if let Some(Reviewed { commit, stands: Stands::Before(ago) }) = &topic.reviewed {
            facts.push(Fact::Reviewed { commit: commit.clone(), ago: *ago });
        }
    }
    let needs: &[&str] = match state {
        State::Ready if topic.is_some_and(|topic| topic.no_reviews) => &["user", "tested"],
        State::Ready => &["user", "tested", "review"],
        State::Stuck => &["user", "open"],
        _ => &[],
    };
    wrong.extend(needs.iter().filter(|field| !fields.has(field)).map(|field| Wrong::Missing(field)));
    (wrong, facts)
}

impl Topic {
    /// What is left to do here for one that is to be ready.
    fn isnt_done(&self) -> Vec<Wrong> {
        let mut wrong = vec![];
        if self.branch.is_empty() {
            wrong.push(Wrong::NoBranch);
        }
        if self.changed > 0 {
            wrong.push(Wrong::Changed(self.changed));
        }
        let of = |reviewed: &Reviewed| reviewed.commit.clone();
        match &self.reviewed {
            _ if self.no_reviews => {}
            Some(Reviewed { stands: Stands::Before(_), .. }) => {}
            Some(its @ Reviewed { stands: Stands::After, .. }) => {
                wrong.push(Wrong::SetBack { reviewed: of(its), head: self.head.clone() });
            }
            its => wrong.push(Wrong::NoReview { branch: self.branch.clone(), of: its.as_ref().map(of) }),
        }
        wrong
    }

    /// How it stands at GitHub.
    fn is_there(&self, ready: bool, wrong: &mut Vec<Wrong>, facts: &mut Vec<Fact>) {
        let (branch, head) = (self.branch.clone(), self.head.clone());
        match &self.pull {
            Pull::NotAsked => {}
            Pull::Unread(pushed) => {
                facts.push(Fact::NoGitHub);
                match pushed {
                    Pushed::NotAsked => {}
                    Pushed::Unread => facts.push(Fact::NotKnownIfPushed),
                    Pushed::At(there) if there.as_deref().unwrap_or_default() == head => {}
                    Pushed::At(there) => wrong.push(Wrong::NotPushed { branch, head, there: there.clone() }),
                }
            }
            Pull::None if ready => wrong.push(Wrong::NoPull(branch)),
            Pull::None => {}
            Pull::Open { number, head: there, draft, ci } => {
                let number = *number;
                facts.push(Fact::Pull { number, draft: *draft });
                let Some(ci) = ci else { return };
                if *there != head {
                    wrong.push(Wrong::Behind { number, there: there.clone(), head });
                }
                ci.says(&branch, there, wrong, facts);
            }
        }
    }
}

impl Ci {
    /// One of which all was skipped, and that didn't run for the push, may have checked nothing: may-merge.sh finds that out.
    fn says(&self, branch: &str, commit: &str, wrong: &mut Vec<Wrong>, facts: &mut Vec<Fact>) {
        let (branch, commit) = (branch.to_owned(), commit.to_owned());
        let runs = match &self.went {
            None => return facts.push(Fact::NoCi),
            Some(Went::OnlyTried) => return wrong.push(Wrong::OnlyTried { branch, commit }),
            Some(Went::Runs(runs)) if runs.is_empty() && self.is_new => return wrong.push(Wrong::NoRunYet { branch, commit }),
            Some(Went::Runs(runs)) if runs.is_empty() => return facts.push(Fact::NoRun),
            Some(Went::Runs(runs)) => runs,
        };
        let before = wrong.len();
        for Last { end, workflow, .. } in runs {
            let workflow = workflow.clone();
            match end {
                LastEnd::Passed | LastEnd::Nothing => {}
                LastEnd::Unchecked => facts.push(Fact::Skipped(workflow)),
                LastEnd::Runs(_) => wrong.push(Wrong::StillRuns { workflow, branch: branch.clone() }),
                LastEnd::Wrong(end) => wrong.push(Wrong::NotGreen { workflow, end: end.clone() }),
            }
        }
        let any = |end: &LastEnd| runs.iter().any(|run| run.end == *end);
        if wrong.len() == before && (any(&LastEnd::Passed) || !any(&LastEnd::Unchecked)) {
            facts.push(Fact::Green);
        }
    }
}
