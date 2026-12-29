//! The report: this repo's topics, from herdr, git and gh.

mod project;
mod sidebar;
mod testing;

use crate::claude::waits_for;
use crate::herdr::{self, Shown};
use crate::report::project::{Project, Pull, Work};
use crate::report::sidebar::Sidebar;
use crate::report::testing::Shells;
use crate::settings::catalog::Key;
use crate::settings::Watch;
use crate::system::{every, load, run, run_json, save};
use crate::text::clean;
use crate::time::now;
use crate::ui::draw::{first, fit, length, mix, pill, plain, s, span, Line, Rgb};
use crate::ui::live::Beat;
use crate::ui::mouse::Target;
use crate::ui::theme::{self, Palette, OWN};
use crate::Screen;
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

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
use Stage::{Bad, Finished, Later, Now, Unknown, Unrun};

impl Stage {
    pub fn dot(self) -> &'static str {
        match self {
            Finished => "●",
            Now => "◉",
            Later => "○",
            Bad => "✗",
            Unrun => "⊘",
            Unknown => "?",
        }
    }

    /// Whether the topic got there.
    fn reached(self) -> bool {
        matches!(self, Finished | Now | Bad | Unrun)
    }

    fn of_ci(self) -> &'static str {
        match self {
            Finished => "CI passed",
            Now => "CI running",
            Later => "no CI yet",
            Bad => "CI failed",
            Unrun => "CI not run",
            Unknown => "CI can't be read",
        }
    }
}

/// How an item on "Next up" starts that the user has to do after a merge.
const AFTER: &str = "After merge:";
const SPIN: [&str; 10] = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];

pub fn mark(status: Option<&str>) -> &'static str {
    match status {
        Some("working") => "▸",
        Some("blocked") => "!",
        Some("done") => "✓",
        _ => "·",
    }
}

/// An agent, as herdr lists it.
struct Agent {
    space: Option<String>,
    tab: Option<String>,
    pane: Option<String>,
    name: Option<String>,
    status: Option<String>,
    cwd: String,
    session: String,
    title: String,
    /// How often its status changed.
    changes: Value,
    /// The processes of the agents whose reviewers read its topic now, from the labels of the heel-review
    /// skill's review.sh. A label can stay behind, so each counts only as long as that process lives.
    reviewers: Vec<String>,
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

impl Turn {
    fn word(self) -> &'static str {
        match self {
            Turn::You => "your review",
            Turn::Check => "to check",
            Turn::Merge => "to merge",
            Turn::Held => "on hold",
            Turn::Waits => "waiting",
            Turn::Queued => "queued",
        }
    }
}

impl Agent {
    fn new(agent: &Value) -> Self {
        let text = |name: &str| agent[name].as_str().map(str::to_owned);
        Agent {
            space: text("workspace_id"),
            tab: text("tab_id"),
            pane: text("pane_id"),
            name: text("name"),
            status: text("agent_status"),
            cwd: text("cwd").unwrap_or_default(),
            session: agent["agent_session"]["value"].as_str().unwrap_or("None").to_owned(),
            title: text("terminal_title_stripped").unwrap_or_default(),
            changes: agent["state_change_seq"].clone(),
            reviewers: agent["tokens"]
                .as_object()
                .into_iter()
                .flatten()
                .filter(|(name, _)| name.starts_with("review_"))
                .filter_map(|(_, label)| Some(label.as_str()?.split_whitespace().next()?.to_owned()))
                .collect(),
        }
    }

    fn blocked(&self) -> bool {
        self.status.as_deref() == Some("blocked")
    }

    fn working(&self) -> bool {
        self.status.as_deref() == Some("working")
    }

    /// A worker's name without its lead's in front, as start-worker.sh puts it there.
    fn short(&self, lead: Option<&Agent>) -> &str {
        let name = self.name.as_deref().unwrap_or("unnamed");
        let lead = lead.and_then(|lead| lead.name.as_deref()).unwrap_or_default();
        name.strip_prefix(lead).and_then(|rest| rest.strip_prefix('-')).filter(|_| !lead.is_empty()).unwrap_or(name)
    }
}

/// What a topic waits for, as the heel-watch skill's topic.sh keeps it with its branch.
#[derive(Clone, PartialEq, Eq, Hash)]
struct Wait {
    branch: String,
    /// The branch of the other topic, by its name at that time.
    other: String,
    /// Since when, in seconds.
    at: String,
}

/// How that stands, as waiting.sh finds it: what the other branch is called now, and its state.
type Waits = HashMap<Wait, (String, String)>;

pub struct Topic {
    /// What stays the same as long as its status does, its review does, and its tests run.
    key: String,
    review_key: String,
    test_key: String,
    /// Its workspace.
    pub place: Option<String>,
    pub name: String,
    pub status: Option<String>,
    pub since: f64,
    /// Since when it's being reviewed, by its lead's reviewer or by the coordinator.
    reviewing: Option<f64>,
    /// Since when its lead or a worker of its runs tests.
    testing: Option<f64>,
    workers: usize,
    /// Whether a worker of its works.
    helped: bool,
    branch: String,
    /// Its last commit, and the last one that agents have reviewed.
    head: String,
    reviewed: String,
    /// What git says of its branch, asked only if GitHub can't: see Project::work().
    work: Work,
    /// Its branch as it was last pushed from here.
    pushed: String,
    /// The last commit that passed the coordinator's final check.
    checked: String,
    /// Whether the user merges it, or says when, and hasn't said so yet.
    yours: bool,
    held: bool,
    waits: Option<Wait>,
    /// Whether it hasn't begun: then it's only in the file of the queued ones.
    queued: bool,
    pub doing: String,
    /// Whether a worker of its waits for an answer.
    pub stuck: bool,
    /// The pane of the first one that does, if the lead itself doesn't.
    pub asker: Option<String>,
    pub pane: Option<String>,
    pub worker_panes: Vec<String>,
}

impl Topic {
    fn status(&self) -> Option<&str> {
        self.status.as_deref()
    }

    pub fn blocked(&self) -> bool {
        self.status() == Some("blocked")
    }

    /// Its pull request among these.
    fn pull<'a>(&self, pulls: &'a [Pull]) -> Option<&'a Pull> {
        pulls.iter().find(|pull| !self.branch.is_empty() && pull.branch == self.branch && !pull.fork)
    }

    /// Whether its lead works. One whose turn is over does too while the tests it started go on.
    fn works(&self) -> bool {
        !self.blocked() && (self.status() == Some("working") || self.testing.is_some())
    }

    /// Since when it's at what its row says.
    fn at(&self, far: &Far) -> f64 {
        if let (Some(Turn::Waits), Some(wait)) = (far.turn, &self.waits) {
            return self.since.max(wait.at.parse().unwrap_or_default());
        }
        let more = self.reviewing.or(self.testing.filter(|_| far.ci != Bad && far.turn.is_none()));
        more.filter(|_| !self.blocked()).unwrap_or(self.since)
    }

    /// Whether agents are at it, so that its row moves: the lead, a reviewer, or a worker. While CI runs, that is what
    /// a lead waits for whose own turn is over.
    fn busy(&self, far: &Far) -> bool {
        let helped = self.helped && far.ci != Now;
        far.turn.is_none() && (self.works() || !self.blocked() && (self.reviewing.is_some() || helped))
    }

    /// The color and the word for its status: herdr's of its lead, or what says more than that, in the color of
    /// the status it's like. Your review is finished work to look at, as done is.
    fn look(&self, far: &Far, p: &Palette) -> (Rgb, String) {
        let (like, word) = match (self.status(), far.ci) {
            (Some("blocked"), _) => ("blocked", "needs you"),
            _ if self.reviewing.is_some() => ("working", "reviewing"),
            (_, Bad) if self.busy(far) => ("working", "fixing CI"),
            _ if self.testing.is_some() && far.turn.is_none() => ("working", "running tests"),
            _ if self.busy(far) => ("working", "working"),
            (_, Now) => ("working", Now.of_ci()),
            (_, Bad) => ("blocked", Bad.of_ci()),
            (_, Unrun) => ("", Unrun.of_ci()), // not finished, and nobody is at it
            _ if far.turn == Some(Turn::You) => ("done", Turn::You.word()),
            _ if far.turn.is_some() => ("", far.turn.map_or("", Turn::word)), // nobody is at it
            (None, _) => ("", "no agent"),
            (Some(status), _) => (status, status),
        };
        (p.of_status(Some(like)), clean(word))
    }
}

/// How far a topic is, without how it looks.
pub struct Far {
    /// Its pull request's number, if any.
    pub pull: Option<i64>,
    page: Option<Target>,
    /// The state of each of Facts::steps().
    pub stages: Vec<Stage>,
    ci: Stage,
    /// What its review came to, or "".
    review: &'static str,
    /// Whose turn it is, if it's finished as far as its lead and CI go.
    pub turn: Option<Turn>,
}

/// All that is known now. The threads fill it, and the pane is drawn from it.
#[derive(Default)]
pub struct Facts {
    /// Whether there's a repository, and with it pull requests.
    repo: bool,
    pub project: Project,
    pub topics: Vec<Topic>,
    /// The panes of all agents that wait for an answer, of other projects too.
    pub blocked: Vec<String>,
    /// None until the first answer.
    pub herdr_ok: Option<bool>,
    pub github_ok: Option<bool>,
    /// Whether GitHub was ever read.
    pub github_read: bool,
    /// Whether a coordinator of this repository runs.
    led: bool,
    /// Those that can't begin yet, the first one first.
    queued: Vec<Topic>,
    waits: Waits,
    /// The branches that were pushed since GitHub was read: what it said of their CI is about an older commit.
    ahead: HashSet<String>,
}

impl Facts {
    /// The steps that a topic of this project goes through: the same for all of them.
    pub fn steps(&self) -> &'static [&'static str] {
        match (self.repo, self.project.github, self.project.ci) {
            (false, ..) => &[],
            (_, false, _) => &["work", "review", "merged"],
            (_, _, false) => &["work", "PR", "review", "merged"],
            _ => &["work", "PR", "CI", "review", "merged"],
        }
    }

    /// What it waits for as long as that isn't merged, in words: "for feat-a".
    fn waits_for(&self, topic: &Topic) -> Option<String> {
        let wait = topic.waits.as_ref()?;
        let (other, state) = self.waits.get(wait).map_or((wait.other.as_str(), ""), |(other, state)| (other, state));
        let why = match state {
            "merged" | "over" => return None,
            "closed" => ", closed without a merge",
            "gone" => ", whose branch is gone",
            _ => "",
        };
        Some(format!("for {}{why}", self.named(other)))
    }

    /// The topic on that branch, by the name in its row.
    fn named(&self, branch: &str) -> String {
        let topic = self.topics.iter().find(|topic| topic.branch == branch);
        topic.map_or_else(|| clean(&branch.replace('/', "-")), |topic| topic.name.clone())
    }

    /// What goes under a topic's row: why it stands still, or else what it's at.
    fn below(&self, topic: &Topic, far: &Far) -> String {
        if far.turn == Some(Turn::Waits) {
            return self.waits_for(topic).unwrap_or_default();
        }
        // The wait is over, and nobody has gone on yet.
        let idle = far.turn.is_none()
            && !matches!(far.ci, Now | Bad | Unrun)
            && !matches!(topic.status(), Some("working" | "blocked"))
            && !topic.busy(far);
        match topic.waits.as_ref().filter(|_| idle).and_then(|wait| self.waits.get(wait)) {
            Some((other, state)) if state == "merged" => format!("{} is merged, so it can go on", self.named(other)),
            _ => topic.doing.clone(),
        }
    }

    pub fn far(&self, topic: &Topic) -> Far {
        let steps = self.steps().len();
        let nothing = Far { pull: None, page: None, stages: vec![Later; steps], ci: Later, review: "", turn: None };
        if !self.repo {
            return nothing;
        }
        if topic.queued {
            return Far { turn: Some(Turn::Queued), ..nothing };
        }
        let waits = self.waits_for(topic).is_some();
        let at_work = topic.works() || topic.helped || topic.blocked();
        let turn = |commit: &str| {
            // What still runs in the background changes nothing about a commit that is checked.
            let checked = !commit.is_empty() && topic.checked == commit;
            match topic.status() {
                Some("working" | "blocked") => None,
                _ if topic.helped || topic.reviewing.is_some() || topic.testing.is_some() && !checked => None,
                _ if topic.held => Some(Turn::Held),
                _ if waits && !(checked && topic.yours) => Some(Turn::Waits),
                _ if !checked => Some(Turn::Check),
                _ if topic.yours => Some(Turn::You),
                _ => Some(Turn::Merge),
            }
        };
        // Without a pull request, or a commit, only that is known of whose turn it is.
        let begun = turn("").filter(|&turn| turn == Turn::Waits);
        if !self.project.github {
            let reviewed = !topic.head.is_empty() && topic.reviewed == topic.head;
            let still = !reviewed && topic.reviewing.is_none() && at_work;
            return match topic.work {
                Work::Merged => Far { stages: vec![Finished; steps], ..nothing },
                Work::Open if !still => {
                    let (review, word) = if reviewed && topic.reviewing.is_none() { (Finished, "reviewed") } else { (Now, "") };
                    Far { stages: vec![Finished, review, Later], review: word, turn: turn(&topic.head), ..nothing }
                }
                _ => Far { stages: vec![Now, Later, Later], turn: begun, ..nothing },
            };
        }
        let Some(pull) = topic.pull(&self.project.pulls) else {
            return match topic.pull(&self.project.merged) {
                Some(pull) => {
                    Far { pull: pull.number, page: pull.page.clone(), stages: vec![Finished; steps], ci: Finished, ..nothing }
                }
                None => Far { stages: filled(vec![Now; steps]), turn: begun, ..nothing },
            };
        };
        // Both are only true of that commit. The pull request may not have the last one yet, or be ahead.
        let reviewed = !topic.head.is_empty() && topic.reviewed == topic.head && pull.head == topic.head;
        let (review, word) = match pull.review.as_str() {
            "CHANGES_REQUESTED" => (Bad, "changes requested"),
            _ if topic.reviewing.is_some() => (Now, ""),
            "APPROVED" => (Finished, "approved"),
            _ if reviewed => (Finished, "reviewed"),
            _ => (Now, ""),
        };
        let checks = if self.ahead.contains(&topic.branch) { Now } else { pull.checks };
        let ci = if self.project.ci { checks } else { Later };
        let mut stages = vec![Finished, Finished, ci, review, Later];
        if !self.project.ci {
            stages.remove(2);
        }
        let stages = filled(stages);
        Far {
            pull: pull.number,
            page: pull.page.clone(),
            review: if stages[steps - 2] == review { word } else { "" },
            stages,
            ci,
            // Not before CI is right: the row says what's wrong with it then.
            turn: match turn(&pull.head).filter(|_| matches!(ci, Finished | Later | Unknown)) {
                Some(Turn::You | Turn::Merge) if pull.review == "CHANGES_REQUESTED" => Some(Turn::Check),
                turn => turn,
            },
        }
    }

    /// What waits on the user first: a blocked topic, then one for their review. Then those that go on by
    /// themselves, as agents or CI are at it.
    fn order(&self, topic: &Topic) -> u8 {
        let far = self.far(topic);
        match topic.status() {
            Some("blocked") => 0,
            _ if matches!(far.turn, Some(Turn::You | Turn::Held)) => 1,
            _ if topic.busy(&far) || far.ci == Now => 2,
            _ => 3,
        }
    }

    /// The topics in their order, with the queued ones after them, and the last merged pull requests.
    fn content(&self) -> (Vec<&Topic>, &[Pull]) {
        let mut topics: Vec<&Topic> = self.topics.iter().collect();
        topics.sort_by_cached_key(|topic| (self.order(topic), topic.name.clone()));
        topics.extend(&self.queued);
        (topics, &self.project.merged[..self.project.merged.len().min(10)])
    }

    fn problems(&self) -> String {
        let herdr = if self.herdr_ok == Some(false) { " · herdr isn't answering" } else { "" };
        let github = match self.github_ok {
            _ if self.repo && !self.project.github => " · not on GitHub",
            Some(false) => " · gh can't read GitHub",
            _ => "",
        };
        // Nobody goes on with these by themselves then.
        let its = |topic: &Topic| matches!(self.far(topic).turn, Some(Turn::Check | Turn::Merge | Turn::Waits | Turn::Queued));
        let left = !self.led && self.topics.iter().chain(&self.queued).any(its);
        let led = if left && self.herdr_ok == Some(true) { " · no coordinator is running" } else { "" };
        format!("{herdr}{github}{led}")
    }

    /// The same for the pane, which also says why its colors aren't those of herdr's theme.
    fn troubles(&self) -> String {
        let theme = theme::unknown().map(|name| format!(" · herdr's theme {} is new here: heel update", clean(&name)));
        self.problems() + &theme.unwrap_or_default()
    }
}

/// The bar fills from left to right: what comes after a step that isn't finished hasn't begun, whatever was
/// done for it already. Only what went wrong there still shows.
fn filled(mut stages: Vec<Stage>) -> Vec<Stage> {
    let end = stages.iter().position(|&stage| stage != Finished).map_or(stages.len(), |at| at + 1);
    for stage in stages[end..].iter_mut().filter(|stage| **stage != Bad) {
        *stage = Later;
    }
    stages
}

/// "2 need you", or nothing for none.
fn need_you(topics: &[&Topic]) -> Option<String> {
    match topics.iter().filter(|topic| topic.blocked()).count() {
        0 => None,
        1 => Some("1 needs you".to_owned()),
        need => Some(format!("{need} need you")),
    }
}

/// herdr's workspaces, tabs or agents: from its socket, or else from its command.
fn listed(kind: &str) -> Option<Vec<Value>> {
    let rows = |answer: Value| match answer.pointer(&format!("/result/{kind}s")) {
        Some(Value::Array(rows)) => Some(rows.clone()),
        _ => None,
    };
    herdr::ask(&format!("{kind}.list"), json!({})).ok().and_then(rows).or_else(|| rows(run_json("herdr", &[kind, "list"])?))
}

pub struct Report {
    pub project: String,
    /// The repo's git folder, if there is one.
    pub common: Option<String>,
    facts: Mutex<Facts>,
    /// Only the thread that asks herdr uses it.
    looks: Mutex<Looks>,
    /// Whether GitHub was asked since the last look at herdr.
    asked: AtomicBool,
    shown: Arc<Shown>,
}

/// What stays from one look at herdr to the next.
struct Looks {
    file: PathBuf,
    /// When each topic's status was first seen, by its key.
    seen: BTreeMap<String, f64>,
    /// Not with --once, which only looks.
    keep: bool,
    user_merges: bool,
    /// Whether the project wants no review by agents: then theirs doesn't count as one.
    user_reviews: bool,
    settings: Watch,
    review_settings: Watch,
    limit_settings: Watch,
    /// How many leads and workers may be busy at once, if there's a limit.
    limit: Option<usize>,
    shells: Shells,
    /// The panes in which tests run now.
    testing: HashSet<String>,
    /// All processes there are.
    alive: HashSet<String>,
    /// Each branch as it was last pushed from here, and how often GitHub was asked about that since.
    pushed: HashMap<String, (String, u8)>,
}

impl Looks {
    /// When that was first seen: now, if it's new.
    fn since(&self, key: &str) -> f64 {
        self.seen.get(key).copied().filter(|&since| since != 0.0).unwrap_or_else(now)
    }

    /// The branches that were pushed while this runs, until GitHub has it. It's asked six times at most, as a
    /// pull request can be ahead of what was pushed from here.
    fn pushes(&mut self, topics: &[Topic], pulls: &[Pull], asked: bool) -> HashSet<String> {
        let mut ahead = HashSet::new();
        for topic in topics.iter().filter(|topic| !topic.pushed.is_empty()) {
            let Some((commit, left)) = self.pushed.get_mut(&topic.branch) else {
                self.pushed.insert(topic.branch.clone(), (topic.pushed.clone(), 0));
                continue;
            };
            if *commit != topic.pushed {
                (*commit, *left) = (topic.pushed.clone(), 6);
            } else if asked {
                *left = left.saturating_sub(1);
            }
            if *left > 0 && topic.pull(pulls).is_some_and(|pull| pull.head != *commit) {
                ahead.insert(topic.branch.clone());
            }
        }
        ahead
    }
}

impl Report {
    pub fn new(project: &str, common: Option<String>, shown: Arc<Shown>) -> Self {
        let project = clean(project);
        let file = crate::state().join(format!("{project}.report.json"));
        let seen =
            load(&file).as_object().into_iter().flatten().filter_map(|(key, at)| Some((key.clone(), at.as_f64()?))).collect();
        Report {
            facts: Mutex::new(Facts { repo: common.is_some(), ..Facts::default() }),
            looks: Mutex::new(Looks {
                file,
                seen,
                keep: false,
                user_merges: false,
                user_reviews: false,
                settings: Watch::new(&project),
                review_settings: Watch::new(&project),
                limit_settings: Watch::new(&project),
                limit: None,
                shells: Shells::default(),
                testing: HashSet::new(),
                alive: HashSet::new(),
                pushed: HashMap::new(),
            }),
            asked: AtomicBool::new(false),
            project,
            common,
            shown,
        }
    }

    pub fn facts(&self) -> MutexGuard<'_, Facts> {
        self.facts.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// What the project is, its pull requests, and what was merged. What git knows by itself is there at
    /// once, as gh takes a second.
    fn ask_project(&self) {
        let mut project = self.facts().project.clone();
        project.ask_git();
        self.facts().project = project.clone();
        let read = project.ask_github();
        self.asked.store(true, Relaxed);
        let mut facts = self.facts();
        let waits = facts.topics.iter().any(|topic| topic.waits.is_some());
        facts.project = project;
        facts.github_ok = Some(read);
        facts.github_read |= read;
        drop(facts);
        if waits {
            self.ask_waits();
        }
    }

    /// How what the topics wait for stands. The heel-watch skill's waiting.sh knows, for the coordinator too.
    fn ask_waits(&self) {
        let script = crate::clone().join("skills/heel-watch/waiting.sh");
        let told = run(&script.to_string_lossy(), &["--facts"]).unwrap_or_default();
        let told: HashMap<&str, (&str, &str)> = told
            .lines()
            .filter_map(|line| line.split_once('\t'))
            .filter_map(|(branch, rest)| Some((branch, rest.split_once('\t')?)))
            .collect();
        let mut facts = self.facts();
        // Also for one that it says nothing of, as it was asked: else each look would ask again.
        let waits = facts.topics.iter().filter_map(|topic| topic.waits.clone()).map(|wait| {
            let (other, state) = told.get(wait.branch.as_str()).copied().unwrap_or((&wait.other, ""));
            let found = (other.to_owned(), state.to_owned());
            (wait, found)
        });
        let waits = waits.collect();
        facts.waits = waits;
    }

    /// The topics that wait for a place, from the file of the heel-kickoff skill's queue.sh, with the reason. Not one
    /// that has its worktree or its brief by now. Without any such file, nothing is asked.
    fn queued(&self, looks: &mut Looks, topics: &[Topic], agents: &[Agent]) -> Vec<Topic> {
        let state = crate::state();
        let is_queue = |name: &str| name.starts_with("queue.") && name.ends_with(".json");
        let some =
            fs::read_dir(&state).is_ok_and(|files| files.flatten().any(|file| is_queue(&file.file_name().to_string_lossy())));
        if !some {
            return vec![];
        }
        // Which one is this repository's, it says itself: another one can have a folder of the same name.
        let Some(id) = run("git", &["config", "--local", "--get", "coord.queue"]) else { return vec![] };
        let list = load(&state.join(format!("queue.{}.json", id.trim())));
        let Some(list) = list.as_array().filter(|list| !list.is_empty()) else { return vec![] };
        if let Some(limit) = looks.limit_settings.news(Key::Workers) {
            looks.limit = limit.parse().ok().filter(|&limit| limit > 0);
        }
        // As the script counts them.
        let ours = |agent: &&Agent| topics.iter().any(|topic| topic.place.is_some() && topic.place == agent.space);
        let busy = agents.iter().filter(|agent| agent.working() || agent.blocked()).filter(ours).count();
        let free = looks.limit.map_or(usize::MAX, |limit| limit.saturating_sub(busy));
        // One that was sent its brief, or whose lead is busy, has its place already. Another can have only its worktree.
        let own = |entry: &Value| topics.iter().find(|topic| Some(topic.branch.as_str()) == entry["branch"].as_str());
        let is_busy =
            |topic: &Topic| agents.iter().any(|agent| agent.space == topic.place && (agent.working() || agent.blocked()));
        let waits = |entry: &&Value| entry["sent"] != true && !own(entry).is_some_and(is_busy);
        let row = |(i, entry): (usize, &Value)| {
            let branch = entry["branch"].as_str()?;
            let doing = match looks.limit {
                Some(limit) if i >= free => format!("limited by Busy at once ({limit})"),
                _ => "there's a place for it now: the coordinator starts it".to_owned(),
            };
            let name = clean(&branch.replace('/', "-"));
            let since = entry["at"].as_f64().unwrap_or_else(now);
            Some(Topic { queued: true, branch: branch.to_owned(), doing, since, ..card(name, None, None, &[], looks) })
        };
        list.iter().filter(waits).enumerate().filter(|(_, entry)| own(entry).is_none()).filter_map(row).collect()
    }

    fn ask_herdr(&self) {
        let mut looks = self.looks.lock().unwrap_or_else(PoisonError::into_inner);
        let (Some(spaces), Some(tabs), Some(agents)) = (listed("workspace"), listed("tab"), listed("agent")) else {
            self.facts().herdr_ok = Some(false);
            return;
        };
        let agents: Vec<Agent> = agents.iter().map(Agent::new).collect();
        let panes: Vec<_> = agents.iter().filter_map(|agent| Some((agent.pane.as_deref()?, agent.cwd.as_str()))).collect();
        (looks.testing, looks.alive) = looks.shells.look(&panes);
        let topics: Vec<Topic> = if self.common.is_some() {
            // Who merges, asked again only once a settings file has changed: you is the default.
            if let Some(merge) = looks.settings.news(Key::Merge) {
                looks.user_merges = ["you", ""].contains(&merge.as_str());
            }
            if let Some(review) = looks.review_settings.news(Key::Review) {
                looks.user_reviews = review == "none";
            }
            let project = self.facts().project.clone();
            let merged = project.in_default();
            let work = |branch: &str| project.work(branch, &merged);
            // Of all branches at once. git gives a setting's name in lower case.
            let marks = run("git", &["config", "--get-regexp", r"^branch\..*\.coord[a-z]+$"]).unwrap_or_default();
            let refs = ["for-each-ref", "refs/remotes/origin", "--format=%(refname:lstrip=3) %(objectname)"];
            let pushed = run("git", &refs).unwrap_or_default();
            let marks = Marks { marks, pushed };
            let ours = spaces.iter().filter(|space| self.ours(space));
            ours.filter_map(|space| topic(space, &agents, &tabs, &looks, work, &marks)).collect()
        } else {
            // No worktrees here: another agent sits beside the coordinator, in its workspace.
            let here = herdr::space();
            let beside = |agent: &&Agent| agent.space == here && !agent.name.as_deref().unwrap_or_default().ends_with("-coord");
            let name = |agent: &Agent| clean(agent.name.as_deref().filter(|name| !name.is_empty()).unwrap_or("unnamed"));
            agents.iter().filter(beside).map(|agent| card(name(agent), Some(agent), None, &[], &looks)).collect()
        };
        let queued = if self.common.is_some() { self.queued(&mut looks, &topics, &agents) } else { vec![] };
        // herdr reports no times, so keep when each status was first seen, also over a restart.
        let mut seen: BTreeMap<String, f64> = topics.iter().map(|topic| (topic.key.clone(), topic.since)).collect();
        seen.extend(topics.iter().filter_map(|topic| Some((topic.review_key.clone(), topic.reviewing?))));
        seen.extend(topics.iter().filter_map(|topic| Some((topic.test_key.clone(), topic.testing?))));
        if seen != looks.seen {
            looks.seen = seen;
            if looks.keep {
                let _ = save(&looks.file, &json!(looks.seen));
            }
        }
        let mut facts = self.facts();
        let ahead = looks.pushes(&topics, &facts.project.pulls, self.asked.swap(false, Relaxed));
        facts.led = spaces.iter().filter(|space| space["worktree"]["repo_key"].as_str() == self.common.as_deref()).any(|space| {
            let named = |agent: &Agent| agent.name.as_deref().unwrap_or_default().ends_with("-coord");
            agents.iter().any(|agent| agent.space.as_deref() == space["workspace_id"].as_str() && named(agent))
        });
        facts.ahead = ahead;
        facts.blocked = agents.iter().filter(|agent| agent.blocked()).filter_map(|agent| agent.pane.clone()).collect();
        facts.topics = topics;
        facts.queued = queued;
        facts.herdr_ok = Some(true);
        // A new one is looked at right away, and all of them again whenever GitHub is.
        let new = facts.topics.iter().filter_map(|topic| topic.waits.as_ref()).any(|wait| !facts.waits.contains_key(wait));
        drop(facts);
        if new {
            self.ask_waits();
        }
    }

    /// The filter of the heel-watch skill's quiet.sh: this repo's worktrees, but not the coordinators' or general's.
    fn ours(&self, space: &Value) -> bool {
        let (tree, label) = (&space["worktree"], space["label"].as_str().unwrap_or_default());
        tree["is_linked_worktree"] == true
            && tree["repo_key"].as_str() == self.common.as_deref()
            && !label.ends_with("-coord")
            && !["coordinator", "general"].contains(&label)
    }

    /// A topic as one item of the list: what its row in the pane says, in words.
    fn item(&self, facts: &Facts, topic: &Topic, p: &Palette) -> String {
        let far = facts.far(topic);
        let word = topic.look(&far, p).1;
        let (age, mut parts) = (now() - topic.at(&far), vec![word.clone()]);
        if age >= 60.0 {
            parts[0] += &format!(" for {}", span(age)); // a new one has no time yet
        }
        let why = facts.below(topic, &far);
        if topic.queued || why != topic.doing {
            parts.push(why);
        }
        let merged = far.stages.last() == Some(&Finished);
        // What the status says already isn't said twice.
        let ci = if facts.project.ci && !merged { far.ci.of_ci() } else { "" };
        let states = [if merged { "merged" } else { "" }, ci, far.review];
        let state = states.into_iter().filter(|state| !state.is_empty() && *state != word).collect::<Vec<_>>().join(", ");
        if let Some(pull) = far.pull {
            parts.push(format!("#{pull} {state}").trim_end().to_owned());
        } else if topic.queued {
            // It has none, and nothing else either.
        } else if facts.repo && facts.project.github {
            parts.push(if facts.github_read { "no pull request yet" } else { "pull request unknown" }.to_owned());
        } else if !state.is_empty() {
            parts.push(state);
        }
        if topic.workers > 0 {
            parts.push(format!("+{} worker{}", topic.workers, if topic.workers == 1 { "" } else { "s" }));
        }
        format!("- **{}**: {}", topic.name, parts.join(" · "))
    }
}

/// A workspace's topic: its lead is the agent in the first tab, and any other agent is its worker.
fn topic(
    space: &Value,
    agents: &[Agent],
    tabs: &[Value],
    looks: &Looks,
    work: impl Fn(&str) -> Work,
    marks: &Marks,
) -> Option<Topic> {
    let id = space["workspace_id"].as_str()?;
    let path = space["worktree"]["checkout_path"].as_str()?;
    let first = tabs
        .iter()
        .filter(|tab| tab["tab_id"].as_str().and_then(|tab| tab.strip_prefix(id)).is_some_and(|rest| rest.starts_with(':')))
        .min_by_key(|tab| tab["number"].as_i64())
        .and_then(|tab| tab["tab_id"].as_str());
    let inside: Vec<&Agent> = agents.iter().filter(|agent| agent.space.as_deref() == Some(id)).collect();
    let lead = inside.iter().position(|agent| agent.tab.as_deref() == first);
    let workers: Vec<&Agent> = inside.iter().enumerate().filter(|&(i, _)| Some(i) != lead).map(|(_, &agent)| agent).collect();
    let git = |args: &[&str]| run("git", &[&["-C", path], args].concat()).unwrap_or_default().trim().to_owned();
    let head = git(&["rev-parse", "HEAD", "--symbolic-full-name", "HEAD"]);
    let (head, branch) = head.split_once('\n').unwrap_or_default();
    let branch = branch.strip_prefix("refs/heads/").unwrap_or_default(); // none if it's detached
    let of = |lines: &str, start: &str| {
        lines.lines().find_map(|line| line.strip_prefix(start)).filter(|_| !branch.is_empty()).unwrap_or_default().to_owned()
    };
    let mark = |name: &str| of(&marks.marks, &format!("branch.{branch}.{name} "));
    let folder = path.rsplit('/').next().unwrap_or_default();
    let name = clean(space["label"].as_str().filter(|label| !label.is_empty()).unwrap_or(folder));
    Some(Topic {
        head: head.to_owned(),
        // The final check is a look by another agent too, and often the only one at the last commit.
        reviewed: [mark("coordchecked"), mark("coordreviewed")]
            .into_iter()
            .find(|commit| commit == head && !looks.user_reviews)
            .unwrap_or_default(),
        work: work(branch),
        pushed: of(&marks.pushed, &format!("{branch} ")),
        checked: mark("coordchecked"),
        yours: looks.user_merges && mark("coordmergewords").is_empty() || mark("coordreview") == "you",
        held: mark("coordhold") == "true",
        waits: Some(Wait { branch: branch.to_owned(), other: mark("coordwaits"), at: mark("coordwaitsat") })
            .filter(|wait| !wait.other.is_empty()),
        branch: branch.to_owned(),
        ..card(name, lead.map(|at| inside[at]), Some(id.to_owned()), &workers, looks)
    })
}

/// What herdr says of a topic, without its branch.
fn card(name: String, agent: Option<&Agent>, place: Option<String>, workers: &[&Agent], looks: &Looks) -> Topic {
    let mut status = agent.and_then(|agent| agent.status.clone());
    let changes = agent.map_or(Value::Null, |agent| agent.changes.clone());
    // As the file from before this was Rust has it, so that the minutes go on.
    let or_none = |text: Option<&str>| text.unwrap_or("None").to_owned();
    let pane = agent.and_then(|agent| agent.pane.clone());
    let changes = if changes.is_null() { or_none(None) } else { changes.to_string() };
    let stuck = workers.iter().find(|worker| worker.blocked()).filter(|_| status.as_deref() != Some("blocked"));
    let doing = match (agent, stuck) {
        (Some(agent), _) if agent.blocked() => waits_for(&agent.cwd, &agent.session),
        (_, Some(stuck)) => {
            // A worker is its lead's: it shows there.
            status = Some("blocked".to_owned());
            format!("worker {} waits for an answer", stuck.short(agent))
        }
        (Some(agent), _)
            if agent.name.as_ref() != Some(&agent.title) && ![&name, "Claude Code"].contains(&agent.title.as_str()) =>
        {
            agent.title.clone()
        }
        _ => String::new(),
    };
    let at = or_none(place.as_deref().or(pane.as_deref()));
    let key = format!("{at} {name} {} {changes}", or_none(status.as_deref()));
    let (review_key, test_key) = (format!("{at} {name} reviewing"), format!("{at} {name} testing"));
    let reviewed = |agent: &Agent| agent.reviewers.iter().any(|reviewer| looks.alive.contains(reviewer));
    let tests = |agent: &Agent| agent.pane.as_ref().is_some_and(|pane| looks.testing.contains(pane));
    Topic {
        since: looks.since(&key),
        reviewing: agent.iter().chain(workers).any(|agent| reviewed(agent)).then(|| looks.since(&review_key)),
        testing: agent.iter().chain(workers).any(|agent| tests(agent)).then(|| looks.since(&test_key)),
        helped: workers.iter().any(|worker| worker.working()),
        stuck: workers.iter().any(|worker| worker.blocked()),
        asker: stuck.and_then(|worker| worker.pane.clone()),
        workers: workers.len(),
        worker_panes: workers.iter().filter_map(|worker| worker.pane.clone()).collect(),
        doing: clean(&doing),
        key,
        review_key,
        test_key,
        place,
        name,
        status,
        branch: String::new(),
        head: String::new(),
        reviewed: String::new(),
        work: Work::Fresh,
        pushed: String::new(),
        checked: String::new(),
        yours: false,
        held: false,
        waits: None,
        queued: false,
        pane,
    }
}

/// What git has of all branches, a line each: settings, as "branch.<branch>.<name> <value>", and what was pushed.
struct Marks {
    marks: String,
    pushed: String,
}

impl Screen for Report {
    const RESTS: bool = false;
    const CLICKS: bool = true;

    fn once(&self) {
        if self.common.is_some() {
            self.ask_project(); // first: what git is asked of a branch depends on it
        }
        self.ask_herdr();
    }

    fn start(self: Arc<Self>) {
        self.looks.lock().unwrap_or_else(PoisonError::into_inner).keep = true;
        let report = Arc::clone(&self);
        every(&self.shown, 5, 5, move || {
            report.ask_herdr();
            // What was pushed is new to GitHub too: not only in two minutes.
            if !report.facts().ahead.is_empty() {
                report.ask_project();
            }
        });
        if self.common.is_some() {
            let report = Arc::clone(&self);
            every(&self.shown, 120, 120, move || report.ask_project());
            Sidebar::start(self);
        }
    }

    fn chat(&self) -> Vec<String> {
        let (facts, p) = (self.facts(), OWN);
        let (topics, recent) = facts.content();
        let need = need_you(&topics).map_or(String::new(), |need| format!(" · {need}"));
        let mut out =
            vec![format!("**{}** · {} open{need}{}", self.project, facts.topics.len(), facts.problems()), String::new()];
        out.extend(topics.iter().map(|topic| self.item(&facts, topic, &p)));
        if topics.is_empty() && facts.herdr_ok == Some(true) {
            let none = if facts.repo { "Nothing open." } else { "No other agents here, and no repository to report on." };
            out.push(none.to_owned());
        }
        if !recent.is_empty() {
            out.extend([String::new(), "**Merged**".to_owned()]);
            let number = |pull: &Pull| pull.number.map_or(String::new(), |number| format!("#{number} "));
            out.extend(recent.iter().map(|pull| format!("- {}{}", number(pull), pull.title)));
        }
        // The list is "1. item" and so on, or a line that says there is none.
        let listed = Watch::new(&self.project).next().unwrap_or_default();
        let items = listed.lines().filter_map(|line| line.split_once(". "));
        let items: Vec<String> =
            items.filter(|(n, _)| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())).map(|(_, item)| clean(item)).collect();
        let (after, next): (Vec<&String>, Vec<&String>) = items.iter().partition(|item| item.starts_with(AFTER));
        let after = after.iter().map(|item| item[AFTER.len()..].trim()).collect::<Vec<_>>();
        let next = next.iter().map(|item| item.as_str()).collect::<Vec<_>>();
        for (title, some) in [("For you, after a merge", after), ("Next up", next)] {
            if !some.is_empty() {
                out.extend([String::new(), format!("**{title}**")]);
                out.extend(some.iter().map(|item| format!("- {item}")));
            }
        }
        out
    }

    fn frame(&self, cols: i64, rows: i64, p: &Palette, beat: Option<Beat>) -> Vec<Line> {
        let facts = self.facts();
        let (topics, recent) = facts.content();
        let (count, open, need) = (topics.len() as i64, facts.topics.len(), need_you(&topics));
        let recently = if recent.is_empty() { String::new() } else { format!(" · {} recently merged", recent.len()) };
        let mut note = format!(" {open} open{recently}{}", facts.troubles());
        if cols < length(&self.project) + length(&note) + if need.is_some() { 17 } else { 0 } {
            note = format!(" {open} open{}", facts.troubles()); // the merged ones give way
        }
        // What needs the user stays in sight in a narrow pane too.
        let mut head = vec![plain(&self.project).bold(), s(note, p.dim)];
        if let Some(need) = need {
            let at = if cols >= 100 { 2 } else { 1 };
            head.splice(at..at, [plain("  "), pill(p.of_status(Some("blocked")), &need, p.ink)]);
        }
        let mut out = vec![head, vec![]];
        if facts.herdr_ok.is_none() {
            out.push(vec![s("  waiting for herdr", p.dim)]);
        } else if topics.is_empty() {
            let none = if facts.repo { "  nothing open" } else { "  no other agents here, and no repository to report on" };
            out.push(vec![s(none, p.dim)]);
        }
        // One row per topic under one row of stage names, then a count of what's left out.
        let longest = topics.iter().map(|topic| length(&topic.name)).max().unwrap_or(0).max(12);
        let steps = facts.steps();
        let bar = |gap: i64| (steps.len() as i64 - 1).max(0) * gap + 1;
        let name_width = longest.min((cols - 32 - bar(2)).max(12)).min(28);
        let gap = if cols >= name_width + 39 + bar(8) { 8 } else { 2 };
        let mut names: Vec<Line> = Vec::new();
        if facts.repo && gap == 8 {
            let stages: String = steps.iter().map(|name| format!("{name:8}")).collect();
            names.push(vec![s(format!("{}{stages}", " ".repeat(name_width as usize + 19)), p.dim)]);
        }
        let lines = rows - 1; // the last row stays free
        let left = |out: &[Line], names: &[Line]| lines - out.len() as i64 - names.len() as i64;
        if count > 0 && count > left(&out, &names) {
            out.truncate(1); // no empty line under the title
            if left(&out, &names) < 2 {
                names.clear();
            }
        }
        let space = left(&out, &names);
        let shown = if count <= space { count } else { (space - 1).max(0) };
        let (show, hidden) = topics.split_at(shown as usize);
        if !show.is_empty() {
            out.append(&mut names);
        }
        // What each is doing goes under it, if there's room for all of them.
        let below: Vec<String> = topics.iter().map(|topic| facts.below(topic, &facts.far(topic))).collect();
        let tell = count + below.iter().filter(|text| !text.is_empty()).count() as i64 <= space;
        for (topic, text) in show.iter().zip(&below) {
            let far = facts.far(topic);
            let color = topic.look(&far, p).0;
            out.push(row(topic, &far, name_width, gap, p, beat));
            if tell && !text.is_empty() {
                let mut doing = fit(text, (cols - 5).max(1)).0.to_owned();
                if doing != *text {
                    doing = format!("{}…", doing.trim_end());
                }
                let waits = facts.order(topic) < 2;
                // No mark here: many terminals leave a gap between two, and one topic would look like two.
                out.push(vec![s(format!("    {doing}"), if waits { color } else { p.dim }).to(goes(topic, &far))]);
            }
        }
        if !hidden.is_empty() {
            let waiting: Vec<_> = hidden.iter().filter(|topic| facts.order(topic) < 2).collect();
            let color = match waiting.is_empty() {
                true => p.dim,
                false if waiting.iter().any(|topic| topic.blocked()) => p.of_status(Some("blocked")),
                false => p.of_status(Some("done")),
            };
            let wait = if waiting.is_empty() { String::new() } else { format!(", {} waiting on you", waiting.len()) };
            out.push(vec![s(format!("  +{} more{wait}: make this pane taller, or zoom it", hidden.len()), color)]);
        }
        if !topics.is_empty() || !recent.is_empty() {
            out.push(vec![]);
        }
        let room = rows - 2 - out.len() as i64;
        if !recent.is_empty() && room > 0 {
            out.push(vec![plain("merged").bold()]);
            for (i, pull) in recent.iter().take(room as usize).enumerate() {
                let fade = |from, to, by: f64| mix(from, to, (i as f64 / by).min(1.0));
                let mut line =
                    vec![plain("  ").to(pull.page.clone()), s("✓", fade(p.of_status(Some("done")), p.off, 6.0)), plain(" ")];
                if let Some(number) = pull.number {
                    line.push(s(format!("#{number}"), p.dim).link(pull.page.clone()));
                    line.push(s(" ".repeat(4usize.saturating_sub(number.to_string().len())), p.dim));
                }
                line.push(s(&pull.title, fade(p.text, p.dim, 5.0)));
                out.push(line);
            }
        }
        out.truncate(lines.max(1) as usize);
        out
    }
}

/// Where a click on a topic's row goes: to its lead, or without one to its pull request.
fn goes(topic: &Topic, far: &Far) -> Option<Target> {
    topic.pane.clone().map(Target::Agent).or_else(|| far.page.clone())
}

/// Mark, name, label, stages, time, pull request and workers, on one line.
fn row(topic: &Topic, far: &Far, name_width: i64, gap: usize, p: &Palette, beat: Option<Beat>) -> Line {
    let (color, word) = topic.look(far, p);
    let busy = topic.busy(far);
    // No tick beside CI that runs, failed or never ran, though its lead is done.
    let mut mark = match far.ci {
        _ if busy => mark(Some("working")),
        Now if !topic.blocked() => mark(Some("working")),
        Bad | Unrun if !topic.blocked() => far.ci.dot(),
        _ => mark(topic.status()),
    };
    // Only what works moves. What needs the user stands out by its red alone.
    if let Some(beat) = beat.filter(|_| busy) {
        mark = SPIN[(beat.step % 10) as usize];
    }
    let name = if length(&topic.name) <= name_width { topic.name.clone() } else { first(&topic.name, name_width - 1) + "…" };
    let mut row = vec![
        s("▌", color).to(goes(topic, far)),
        plain(" "),
        s(mark, color),
        plain(format!(" {name:0$} ", name_width as usize)).bold(),
        // The longest word fills it from edge to edge.
        if length(&word) > 11 { s(word, p.ink).bold().on(color) } else { pill(color, &format!("{word:11}"), p.ink) },
        plain(" "),
    ];
    row.extend(dots(&far.stages, busy, gap, p, beat));
    row.push(s(format!("  {}", span(now() - topic.at(far))), p.dim));
    if let Some(pull) = far.pull {
        row.push(s("  ", p.dim));
        let number = s(format!("#{pull}"), p.dim).link(far.page.clone());
        row.push(if busy && beat.is_some() { number.moving() } else { number });
    }
    if topic.workers > 0 {
        row.push(s(format!("  +{}", topic.workers), p.dim));
    }
    row
}

/// The stages as dots on a line. The piece a working topic is on is thick, too. Animated, light runs
/// along that piece, and the dot of the stage blinks.
fn dots(stages: &[Stage], busy: bool, gap: usize, p: &Palette, beat: Option<Beat>) -> Line {
    let mut out = Vec::new();
    let at = stages.iter().rposition(|stage| stage.reached()).unwrap_or(0);
    let last = stages.len().saturating_sub(1).max(1) as f64;
    for (i, &stage) in stages.iter().enumerate() {
        let color = match stage {
            Bad => p.red,
            _ if stage.reached() => mix(p.blue, p.pink, i as f64 / last),
            _ => p.off,
        };
        let dim = stage == Now && busy && beat.is_some_and(|beat| !beat.bright());
        out.push(match stage {
            // In the color of the line, nobody sees it, and the others are for a status.
            Unknown => s(stage.dot(), p.ink).bold().on(p.text),
            _ => s(if dim { Later } else { stage }.dot(), color),
        });
        let Some(next) = stages.get(i + 1) else { break };
        let (done, here) = (stage == Finished && next.reached(), busy && i == at);
        for j in 0..gap - 1 {
            let color = mix(p.blue, p.pink, (i as f64 + j as f64 / gap as f64) / last);
            let color = match (done, here, beat) {
                (true, false, _) | (true, _, None) => color,
                (false, true, None) => mix(p.off, color, 0.4),
                (_, true, Some(beat)) => {
                    let light = (beat.step as f64 * 0.4) % (gap as f64 + 4.0);
                    let glow = (1.0 - (j as f64 - light).abs() / 2.0).max(0.0);
                    mix(if done { color } else { p.off }, mix(p.blue, p.pink, (i as f64 + 0.5) / last), glow)
                }
                _ => p.off,
            };
            out.push(s(if done || here { "━" } else { "─" }, color));
        }
    }
    out
}

#[cfg(test)]
#[path = "tests/report.rs"]
mod in_a_world;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::draw::{changes, hit, paint, paint_plain};

    #[test]
    fn a_working_topics_stage_blinks_and_light_runs_along_it() {
        let stages = [Finished, Now, Later, Later, Later];
        let at = |step| dots(&stages, true, 8, &OWN, Some(Beat { step, runs: true }));
        assert_eq!(paint_plain(&at(0), 80), "●━━━━━━━◉━━━━━━━○───────○───────○");
        assert_eq!(paint_plain(&at(4), 80), "●━━━━━━━○━━━━━━━○───────○───────○");
        assert_ne!(paint(&at(5), 80), paint(&at(10), 80));
        // Without a beat, or with nothing at work, it always looks the same.
        let still = |beat| paint(&dots(&stages, false, 8, &OWN, beat), 80);
        assert_eq!(still(Some(Beat { step: 5, runs: true })), still(None));
    }

    #[test]
    fn a_stage_that_cannot_be_read_stands_out_and_is_no_wider() {
        let line = dots(&[Finished, Finished, Unknown, Later, Later], false, 2, &OWN, None);
        assert_eq!(paint_plain(&line, 80), "●━●─?─○─○");
        assert!(line.contains(&s("?", OWN.ink).bold().on(OWN.text)));
    }

    /// A topic with its lead's pane, or without a lead.
    fn open(name: &str, pane: Option<&str>, doing: &str) -> Topic {
        Topic {
            key: String::new(),
            review_key: String::new(),
            test_key: String::new(),
            place: None,
            name: name.to_owned(),
            status: pane.map(|_| "working".to_owned()),
            since: now(),
            reviewing: None,
            testing: None,
            workers: 1,
            helped: false,
            branch: name.to_owned(),
            head: String::new(),
            reviewed: String::new(),
            work: Work::Fresh,
            pushed: String::new(),
            checked: String::new(),
            yours: false,
            held: false,
            waits: None,
            queued: false,
            doing: doing.to_owned(),
            stuck: false,
            asker: None,
            pane: pane.map(str::to_owned),
            worker_panes: vec![],
        }
    }

    fn pull(number: i64, branch: &str) -> Value {
        json!({"number": number, "headRefName": branch, "title": "a title", "url": format!("https://github.com/x/y/pull/{number}")})
    }

    fn report(topics: Vec<Topic>) -> Report {
        let report = Report::new("app", Some(String::new()), Arc::new(Shown::new()));
        let mut project = Project::default();
        project.pulls = Pull::list(&json!([pull(7, "a")]));
        project.merged = Pull::list(&json!([pull(5, "gone"), pull(4, "z")]));
        *report.facts() = Facts { repo: true, project, topics, herdr_ok: Some(true), ..Facts::default() };
        report
    }

    /// The text of each row in a pane of that size, with where clicks go: at its start, past its end,
    /// and on each character of its number.
    fn clicks(report: &Report, cols: i64, rows: i64) -> Vec<(String, String)> {
        let name = |target: Option<&Target>| match target {
            Some(Target::Agent(pane)) => pane.clone(),
            Some(Target::Page(url)) => url.rsplit('/').next().unwrap_or_default().to_owned(),
            None => "-".to_owned(),
        };
        let one = |line: &Line| {
            let text = paint_plain(line, cols);
            let mut goes = vec![name(hit(line, 0)), name(hit(line, cols - 1))];
            if let Some(at) = text.find('#') {
                let (start, digits) = (length(&text[..at]), text[at + 1..].bytes().take_while(u8::is_ascii_digit).count());
                goes.extend((0..=digits as i64).map(|i| name(hit(line, start + i))));
                goes.push(name(hit(line, start - 1)));
            }
            (text, goes.join(" "))
        };
        report.frame(cols, rows, &OWN, None).iter().map(one).collect()
    }

    fn on(rows: &[(String, String)], text: &str) -> String {
        rows.iter().find(|(row, _)| row.contains(text)).map_or("not there", |(_, goes)| goes).to_owned()
    }

    #[test]
    fn a_click_on_a_row_goes_to_its_lead_and_on_a_number_to_its_pull_request() {
        let report = report(vec![open("a", Some("p1"), "its title"), open("b", Some("p2"), ""), open("gone", None, "")]);
        // A wide pane, one without the row of stage names, a narrow one.
        for cols in [113, 80, 57] {
            let rows = clicks(&report, cols, 30);
            assert_eq!(on(&rows, "▌ ▸ a"), "p1 p1 7 7 p1", "{cols}");
            assert_eq!(on(&rows, "its title"), "p1 p1", "{cols}");
            assert_eq!(on(&rows, "▌ ▸ b"), "p2 p2", "{cols}");
            assert_eq!(on(&rows, "▌ · gone"), "5 5 5 5 5", "merged, and its lead is gone");
            assert_eq!(on(&rows, "✓ #4"), "4 4 4 4 4", "{cols}");
            let nothing =
                |(row, _): &&(String, String)| row.is_empty() || ["app", "merged", "     "].iter().any(|t| row.starts_with(t));
            assert!(rows.iter().filter(nothing).count() >= 4);
            assert!(rows.iter().filter(nothing).all(|(_, goes)| goes == "- -"), "{rows:?}");
        }
        // The number is cut off: all that is left of the row is the lead's.
        assert_eq!(on(&clicks(&report, 30, 30), "▌ ▸ a"), "p1 p1");
    }

    #[test]
    fn a_topics_mark_is_on_its_first_line_only() {
        let mut asks = open("a", Some("p1"), "asks: Which one?");
        asks.status = Some("blocked".to_owned());
        let report = report(vec![asks, open("b", Some("p2"), "its title")]);
        // Wide and narrow, without animations, and with them, bright and not.
        for cols in [113, 80, 57, 30] {
            for beat in [None, Some(Beat { step: 0, runs: true }), Some(Beat { step: 4, runs: true })] {
                let lines = report.frame(cols, 30, &OWN, beat);
                let row = |text: &str| lines.iter().position(|line| paint_plain(line, cols).contains(text)).unwrap();
                for (name, doing, color) in [(" a ", "asks: Which one?", OWN.red), (" b ", "its title", OWN.dim)] {
                    let at = row(name);
                    assert!(paint_plain(&lines[at], cols).starts_with("▌ "), "{cols} {beat:?}");
                    assert_eq!(paint_plain(&lines[at + 1], cols), format!("    {doing}"), "{cols} {beat:?}");
                    let goes = Target::Agent(if name == " a " { "p1" } else { "p2" }.to_owned());
                    assert!(lines[at + 1] == [s(format!("    {doing}"), color).to(Some(goes))], "{cols} {beat:?}");
                }
            }
        }
    }

    #[test]
    fn only_what_works_moves_and_has_no_link_for_herdr() {
        for (status, reviewing, moves) in [
            ("working", false, true),
            ("blocked", false, false),
            ("idle", false, false),
            ("done", true, true),
            ("blocked", true, false),
        ] {
            let mut topic = open("a", Some("p1"), "its title");
            (topic.status, topic.reviewing) = (Some(status.to_owned()), reviewing.then(now));
            let report = report(vec![topic]);
            let at = |step| report.frame(113, 30, &OWN, Some(Beat { step, runs: true }));
            // The count of those that need the user, in the title, stands still too.
            assert_eq!((1..12).any(|step| at(step) != at(0)), moves, "{status}");
            let linked = |lines: &[Line], number| {
                changes(lines, None, 113, 30).contains(&format!("\x1b]8;;https://github.com/x/y/pull/{number}\x1b"))
            };
            assert_eq!(linked(&at(0), 7), !moves, "{status}");
            assert!(linked(&at(0), 4), "the merged ones stand still");
            assert!(linked(&report.frame(113, 30, &OWN, None), 7), "{status}, without animations");
        }
    }

    #[test]
    fn agents_at_it_are_yellow_and_only_a_failed_check_is_red() {
        for (status, reviewing, ci, color, says) in [
            ("done", true, "SUCCESS", OWN.yellow, "reviewing"),
            ("working", false, "FAILURE", OWN.yellow, "fixing CI"),
            ("done", false, "", OWN.yellow, "CI running"),
            ("done", false, "FAILURE", OWN.red, "CI failed"),
            ("done", false, "CANCELLED", OWN.dim, "CI not run"),
            ("idle", false, "CANCELLED", OWN.dim, "CI not run"),
            ("working", false, "CANCELLED", OWN.yellow, "working"),
            ("done", false, "SUCCESS", OWN.dim, "to check"),
            ("idle", false, "SUCCESS", OWN.dim, "to check"),
        ] {
            let mut topic = open("a", Some("p1"), "");
            (topic.status, topic.reviewing) = (Some(status.to_owned()), reviewing.then(now));
            let mut pull = pull(7, "a");
            pull["statusCheckRollup"] = json!([{"conclusion": ci}]);
            let report = report(vec![topic]);
            let mut facts = report.facts();
            facts.project.pulls = Pull::list(&json!([pull]));
            if ci == "CANCELLED" {
                facts.project.pulls[0].checks = Unrun; // as Pull::settle() finds it
            }
            let topic = &facts.topics[0];
            assert!(topic.look(&facts.far(topic), &OWN) == (color, says.to_owned()), "{says}");
            assert!(need_you(&facts.content().0).is_none());
        }
    }

    /// Its lead is done and CI is green: then the row always says who goes on.
    #[test]
    fn a_finished_topic_says_whose_turn_it_is() {
        use Turn::{Check, Held, Merge, You};
        for (checked, yours, held, review, turn) in [
            ("", true, false, "", Check),
            ("", false, false, "", Check),
            ("old", true, false, "", Check), // there's a new commit since
            ("old", false, false, "", Check),
            ("new", true, false, "", You),
            ("new", true, false, "APPROVED", You), // it's theirs to merge
            ("new", true, false, "CHANGES_REQUESTED", Check),
            ("new", false, false, "CHANGES_REQUESTED", Check),
            ("new", false, false, "", Merge),
            ("new", true, true, "", Held),
        ] {
            for status in ["done", "idle"] {
                let mut topic = open("a", Some("p1"), "");
                (topic.status, topic.head, topic.checked) = (Some(status.to_owned()), "new".to_owned(), checked.to_owned());
                (topic.yours, topic.held) = (yours, held);
                let mut pull = pull(7, "a");
                pull["statusCheckRollup"] = json!([{"conclusion": "SUCCESS"}]);
                (pull["headRefOid"], pull["reviewDecision"]) = (json!("new"), json!(review));
                let report = report(vec![topic]);
                let mut facts = report.facts();
                facts.project.pulls = Pull::list(&json!([pull]));
                let topic = &facts.topics[0];
                assert_eq!(facts.far(topic).turn, Some(turn), "{checked} {yours} {held} {review}");
                assert_eq!(topic.look(&facts.far(topic), &OWN).1, turn.word());
                // What still runs in the background hides nothing that is checked.
                facts.topics[0].testing = Some(now());
                let word = if checked == "new" { turn.word() } else { "running tests" };
                assert_eq!(facts.topics[0].look(&facts.far(&facts.topics[0]), &OWN).1, word, "{checked} {yours} {held}");
                facts.topics[0].testing = None;
                // But a worker that is at it can still change something.
                facts.topics[0].helped = true;
                assert_eq!(facts.topics[0].look(&facts.far(&facts.topics[0]), &OWN), (OWN.yellow, "working".to_owned()));
                facts.topics[0].helped = false;
                // Pushed since GitHub was read: what it said of CI is about another commit.
                facts.ahead = HashSet::from(["a".to_owned()]);
                assert_eq!(facts.topics[0].look(&facts.far(&facts.topics[0]), &OWN).1, "CI running");
            }
        }
    }

    /// It stands still for a reason: then the row gives that, instead of idle, done or a turn that isn't due yet.
    /// But what is a fact, or the user's, comes first.
    #[test]
    fn a_topic_that_waits_for_another_says_so_while_nothing_else_goes_on() {
        let wait = Wait { branch: "a".to_owned(), other: "feat/b".to_owned(), at: String::new() };
        for (status, ci, checked, yours, held, word, below) in [
            (Some("idle"), None, false, false, false, "waiting", "for feat-b"),
            (Some("done"), None, false, false, false, "waiting", "for feat-b"),
            (None, None, false, false, false, "waiting", "for feat-b"), // its lead is gone
            (Some("working"), None, false, false, false, "working", "its title"),
            (Some("blocked"), None, false, false, false, "needs you", "its title"),
            (Some("done"), Some("SUCCESS"), false, false, false, "waiting", "for feat-b"),
            (Some("done"), Some("SUCCESS"), true, false, false, "waiting", "for feat-b"),
            (Some("done"), Some("SUCCESS"), true, true, false, "your review", "its title"),
            (Some("done"), Some("SUCCESS"), true, false, true, "on hold", "its title"),
            (Some("done"), Some("FAILURE"), false, false, false, "CI failed", "its title"),
            (Some("done"), Some(""), false, false, false, "CI running", "its title"),
        ] {
            let mut topic = open("a", Some("p1"), "its title");
            (topic.status, topic.head) = (status.map(str::to_owned), "new".to_owned());
            (topic.yours, topic.held, topic.waits) = (yours, held, Some(wait.clone()));
            topic.checked = if checked { "new".to_owned() } else { String::new() };
            let report = report(vec![topic]);
            let mut facts = report.facts();
            let mut pull = pull(7, "a");
            (pull["statusCheckRollup"], pull["headRefOid"]) = (json!([{"conclusion": ci}]), json!("new"));
            facts.project.pulls = if ci.is_some() { Pull::list(&json!([pull])) } else { vec![] };
            let says = |facts: &Facts| {
                let far = facts.far(&facts.topics[0]);
                (facts.topics[0].look(&far, &OWN), facts.below(&facts.topics[0], &far))
            };
            let ((color, said), why) = says(&facts);
            assert_eq!((said.as_str(), why.as_str()), (word, below), "{status:?} {ci:?}");
            assert!(word != "waiting" || color == OWN.dim);
            // It ends with the merge, whoever knows of it.
            for state in ["merged", "over"] {
                facts.waits = HashMap::from([(wait.clone(), ("feat/b".to_owned(), state.to_owned()))]);
                let ((_, said), why) = says(&facts);
                assert_ne!(said, "waiting", "{status:?} {ci:?} {state}");
                let stands = ci.is_none() && !matches!(status, Some("working" | "blocked"));
                let goes_on = if stands && state == "merged" { "feat-b is merged, so it can go on" } else { "its title" };
                assert_eq!(why, goes_on, "{status:?} {ci:?} {state}");
            }
        }
    }

    #[test]
    fn in_a_long_list_each_row_goes_to_what_it_shows() {
        let topics = |doing| (10..50).map(|i| open(&format!("t{i}"), Some(&format!("p{i}")), doing)).collect();
        for (doing, rows) in [("", 12), ("", 60), ("doing", 12), ("doing", 100)] {
            let drawn = clicks(&report(topics(doing)), 100, rows);
            let mut leads = 0;
            for (row, goes) in &drawn {
                if let Some(name) = row.strip_prefix("▌ ▸ t") {
                    assert_eq!(goes, &format!("p{0} p{0}", &name[..2]));
                    leads += 1;
                } else if row.contains(" more:") {
                    assert_eq!(goes, "- -");
                }
            }
            assert_eq!(leads, if rows == 12 { 8 } else { 40 }, "{drawn:?}");
        }
    }

    #[test]
    fn without_a_page_a_number_is_only_part_of_its_row() {
        let report = report(vec![open("a", Some("p1"), "")]);
        report.facts().project.pulls = Pull::list(&json!([{"number": 7, "headRefName": "a", "url": "file:///x/pull/7"}]));
        assert_eq!(on(&clicks(&report, 100, 30), "▌ ▸ a"), "p1 p1 p1 p1 p1");
    }
}
