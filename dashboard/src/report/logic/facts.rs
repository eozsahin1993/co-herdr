//! What there is to show of the topics: what is so, not how it looks. Nothing in here asks anything, and it borrows from what
//! topics.rs keeps.

use crate::shared::turn::State;

/// All that the report shows.
pub struct Facts<'a> {
    pub project: &'a str,
    /// Whether there's a repository.
    pub repo: bool,
    /// Whether it has CI.
    pub ci: bool,
    /// The steps that a topic goes through: the same for all of them.
    pub steps: &'static [Step],
    /// Whether herdr answers. None until the first time.
    pub herdr: Option<bool>,
    /// Whether GitHub was ever read.
    pub github_read: bool,
    pub troubles: Vec<Trouble>,
    /// How many topics are open, without those that haven't begun.
    pub open: usize,
    /// In their order: what waits on the user is first, and what hasn't begun last.
    pub topics: Vec<Row<'a>>,
    /// The last ones.
    pub merged: Vec<Merged<'a>>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step {
    Work,
    Pull,
    Ci,
    Review,
    Merged,
}

/// What the whole report suffers from.
pub enum Trouble {
    HerdrIsSilent,
    /// The last look broke off, so what is shown can be old.
    LookBroke,
    /// herdr's sidebar gets nothing any more, and what it had runs out.
    SidebarBroke,
    NotOnGithub,
    GithubCantBeRead,
    /// Topics are the coordinator's to go on with, and none runs.
    NoCoordinator,
    /// herdr's theme of that name is newer than this program.
    NewTheme(String),
}

pub struct Merged<'a> {
    /// None without GitHub.
    pub number: Option<i64>,
    pub url: &'a str,
    pub title: &'a str,
}

/// A topic.
pub struct Row<'a> {
    pub name: &'a str,
    /// The pane of its lead.
    pub lead: Option<&'a str>,
    /// What herdr says of its lead, or that a worker of its waits for an answer.
    pub status: Option<&'a str>,
    pub at: At,
    /// Since when it's at that.
    pub since: f64,
    pub why: Why<'a>,
    pub far: Far<'a>,
    /// Whether agents are at it.
    pub busy: bool,
    /// Whether nothing goes on there without the user.
    pub on_user: bool,
    pub workers: usize,
}

impl Row<'_> {
    pub fn is_blocked(&self) -> bool {
        self.at == At::Blocked
    }
}

/// What a topic is at.
#[derive(Clone, Debug, PartialEq)]
pub enum At {
    /// It waits for an answer of the user's.
    Blocked,
    Reviewing,
    FixingCi,
    Testing,
    Working,
    /// Nobody is at it, as its lead has handed over that it can't go on by itself.
    Stuck,
    /// Nobody is at it, and CI isn't finished: it runs, has failed or never ran.
    Ci(Stage),
    /// Nobody is at it, and it's their turn.
    Turn(Turn),
    NoAgent,
    /// What herdr says of its lead.
    Other(String),
}

/// What goes with that: what its agents say of it, or why it stands still.
pub enum Why<'a> {
    Doing(&'a Doing),
    Gave(&'a Gave),
    /// It waits for that topic.
    Waits(String, Other),
    /// That one is merged, so it can go on.
    GoesOn(String),
}

/// What its lead has handed over to the coordinator.
#[derive(Clone, Debug, PartialEq)]
pub struct Gave {
    pub state: State,
    pub at: f64,
    /// What that means for the user, or what is in its way if it's stuck, in its own words. On one line, and "" if it said nothing of that.
    pub words: String,
}

/// How the topic stands that another one waits for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Other {
    Open,
    /// Closed without a merge.
    Closed,
    /// Its branch is gone.
    Gone,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Doing {
    /// The title that its lead has, or "".
    Title(String),
    Asks(Ask),
    /// This worker of its waits for an answer.
    Worker(String),
    /// It hasn't begun, as only so many may be busy at once.
    Limited(usize),
    /// It hasn't begun, and could now.
    Placed,
}

impl Default for Doing {
    fn default() -> Self {
        Doing::Title(String::new())
    }
}

/// What an agent wants from the user.
#[derive(Clone, Debug, PartialEq)]
pub enum Ask {
    Question(String),
    /// To use that tool.
    Tool(String),
    Unknown,
}

/// How far one stage of a topic is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Stage {
    Finished,
    Now,
    Later,
    Bad,
    /// Cancelled before it began: it didn't pass, and didn't fail either.
    Unrun,
    Unknown,
}

/// Whose turn it is with a topic that no agent works on.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Turn {
    /// It passed the final check, and the user merges, or says that it can be.
    You,
    /// The coordinator's: this very commit hasn't passed its final check.
    Check,
    /// The coordinator's too: it has, and nothing else waits on the user.
    Merge,
    /// The user has it on hold.
    Held,
    /// Nobody's yet: it waits until another topic is merged.
    Waits,
    /// Nobody's yet: it hasn't begun, as there's no place for it.
    Queued,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Review {
    /// None, or only one that says nothing yet.
    None,
    ChangesRequested,
    Approved,
    /// By agents.
    Reviewed,
}

/// How far a topic is.
pub struct Far<'a> {
    /// Its pull request's number, if any.
    pub pull: Option<i64>,
    /// Where that is, or "".
    pub url: &'a str,
    /// The state of each of the steps.
    pub stages: Vec<Stage>,
    pub ci: Stage,
    /// What its review came to.
    pub review: Review,
    /// Whose turn it is, if it's finished as far as its lead and CI go.
    pub turn: Option<Turn>,
    /// When it was merged, if it is. Without that time, it's later than all.
    pub merged: Option<f64>,
}

/// The list "Next up".
#[derive(Default)]
pub struct Listed {
    /// What the user has to do after a merge.
    pub after: Vec<String>,
    pub next: Vec<String>,
}

/// What herdr's own sidebar says of a topic.
pub enum Side<'a> {
    /// How far it is, with what herdr says of its lead.
    Far(Option<&'a str>, &'a Far<'a>),
    Need(Need),
    /// Its lead has handed it over as ready, with the pull request, if there is one.
    Ready(Option<i64>),
    /// It has handed over that it can't go on by itself. The same.
    Stuck(Option<i64>),
    /// For how many seconds its lead has worked.
    Working(f64),
    /// The project, behind the lead's name, in a sidebar with so many columns.
    Project {
        project: &'a str,
        name: &'a str,
        width: i64,
    },
}

/// What a lead waits on the user for.
pub enum Need {
    /// A worker of its waits for an answer.
    Worker,
    Question,
    Answer,
    /// For the review of that pull request, if it has one.
    Review(Option<i64>),
}
