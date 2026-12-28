//! The report: this repo's topics, from herdr, git and gh.

use crate::claude::waits_for;
use crate::draw::{clean, first, fit, length, mix, pill, plain, s, Line, Rgb};
use crate::herdr::{self, Shown};
use crate::live::Beat;
use crate::mouse::{page, Target};
use crate::settings::Settings;
use crate::sidebar::Sidebar;
use crate::system::{every, load, run, run_json, save};
use crate::theme::{self, Palette, OWN};
use crate::time::{now, parse, span};
use crate::Screen;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::{cmp::Reverse, env};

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
            Unrun => "CI didn't run",
            Unknown => "CI can't be read",
        }
    }
}

pub const STAGES: [&str; 5] = ["work", "PR", "CI", "review", "merged"];
const PASSED: [&str; 3] = ["SUCCESS", "NEUTRAL", "SKIPPED"];
const FAILED: [&str; 6] = ["FAILURE", "ERROR", "TIMED_OUT", "ACTION_REQUIRED", "STARTUP_FAILURE", "STALE"];
const CANCELLED: &str = "CANCELLED";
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
    /// Whether its pane has the label of the coh-review skill's reviewing.sh.
    reviewing: bool,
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
            reviewing: agent["tokens"]["stage"] == "reviewing",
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

pub struct Topic {
    /// What stays the same as long as its status does, and as long as its review does.
    key: String,
    review_key: String,
    /// Its workspace.
    pub place: Option<String>,
    pub name: String,
    pub status: Option<String>,
    pub since: f64,
    /// Since when it's being reviewed, by its lead's reviewer or by the coordinator.
    reviewing: Option<f64>,
    workers: usize,
    /// Whether a worker of its works.
    helped: bool,
    branch: String,
    /// Whether its review is the user's.
    yours: bool,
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

    /// Since when it's at what its row says.
    fn at(&self) -> f64 {
        self.reviewing.filter(|_| !self.blocked()).unwrap_or(self.since)
    }

    /// Whether agents are at it, so that its row moves: the lead, a reviewer, or a worker that fixes CI.
    fn busy(&self, far: &Far) -> bool {
        let fixing = self.helped && far.ci() == Bad;
        !self.blocked() && (self.status() == Some("working") || self.reviewing.is_some() || fixing)
    }

    /// The color and the word for its status: herdr's of its lead, or what says more than that, in the color of
    /// the status it's like. Your review is finished work to look at, as done is.
    fn look(&self, far: &Far, p: &Palette) -> (Rgb, String) {
        let (like, word) = match (self.status(), far.ci()) {
            (Some("blocked"), _) => ("blocked", "needs you"),
            _ if self.reviewing.is_some() => ("working", "reviewing"),
            (_, Bad) if self.busy(far) => ("working", "fixing CI"),
            (Some("working"), _) => ("working", "working"),
            (_, Now) => ("working", Now.of_ci()),
            (_, Bad) => ("blocked", Bad.of_ci()),
            _ if far.yours => ("done", "your review"),
            (None, _) => ("", "no agent"),
            (Some(status), _) => (status, status),
        };
        (p.of_status(Some(like)), clean(word))
    }
}

/// A pull request, as gh lists it.
struct Pull {
    number: i64,
    /// Its page, for a click.
    page: Option<Target>,
    title: String,
    branch: String,
    /// From a fork, whose branches can have the same names.
    fork: bool,
    review: String,
    merged_at: String,
    /// Its last commit, only asked for if its checks can't be read.
    head: String,
    checks: Stage,
    /// The workflow runs that were cancelled, if nothing else went wrong. Only their jobs tell whether
    /// they ever ran: see ask_cancelled().
    cancelled: Vec<String>,
}

impl Pull {
    fn new(pull: &Value) -> Self {
        let text = |name: &str| pull[name].as_str().unwrap_or_default().to_owned();
        let (checks, cancelled) = match pull.get("statusCheckRollup") {
            None => (Unknown, vec![]),
            Some(Value::Array(checks)) if !checks.is_empty() => {
                let end = |check: &Value| {
                    let set = |name: &str| check[name].as_str().filter(|end| !end.is_empty());
                    set("conclusion").or_else(|| set("state")).unwrap_or_default().to_uppercase()
                };
                of_ends(&checks.iter().map(|check| (end(check), run_of(check))).collect::<Vec<_>>())
            }
            Some(_) => (Later, vec![]),
        };
        let number = pull["number"].as_i64().unwrap_or_default();
        Pull {
            number,
            page: page(&text("url"), number),
            title: clean(&text("title")),
            branch: text("headRefName"),
            fork: pull["isCrossRepository"].as_bool().unwrap_or_default(),
            review: text("reviewDecision"),
            merged_at: text("mergedAt"),
            head: text("headRefOid"),
            checks,
            cancelled,
        }
    }

    /// Whether its branch has one of these worktrees.
    fn is_here(&self, trees: &str) -> bool {
        !self.fork && trees.lines().any(|line| line.strip_prefix("branch refs/heads/") == Some(&self.branch))
    }

    fn list(found: &Value) -> Vec<Pull> {
        found.as_array().into_iter().flatten().map(Pull::new).collect()
    }
}

/// How many workflow runs are asked for at once: one page of GitHub's.
const RUNS: usize = 100;

/// The CI that these ends of checks or runs make, each with its workflow run if known. And the runs that
/// were cancelled, if nothing else went wrong: that is Bad until ask_cancelled() knows better.
fn of_ends(ends: &[(String, Option<String>)]) -> (Stage, Vec<String>) {
    let within = |some: &[&str], end: &str| some.contains(&end);
    if ends.iter().any(|(end, _)| within(&FAILED, end)) {
        (Bad, vec![])
    } else if ends.iter().all(|(end, _)| within(&PASSED, end)) {
        (Finished, vec![])
    } else if ends.iter().all(|(end, _)| within(&PASSED, end) || end == CANCELLED) {
        let mut runs: Vec<String> = ends
            .iter()
            .filter(|(end, _)| end == CANCELLED)
            .map(|(_, run)| run.clone())
            .collect::<Option<_>>()
            .unwrap_or_default();
        runs.sort();
        runs.dedup(); // each job of a run is a check
        (Bad, runs)
    } else {
        (Now, vec![])
    }
}

/// The workflow run that a check is a job of, from its page: .../actions/runs/<run>/job/<job>.
fn run_of(check: &Value) -> Option<String> {
    let (_, rest) = check["detailsUrl"].as_str()?.split_once("/actions/runs/")?;
    let run = rest.split('/').next()?;
    (!run.is_empty() && run.bytes().all(|b| b.is_ascii_digit())).then(|| run.to_owned())
}

/// The CI of a commit, from all its workflow runs.
fn of_runs(runs: &[&Value]) -> (Stage, Vec<String>) {
    if runs.is_empty() {
        (Later, vec![])
    } else if runs.iter().any(|run| run["status"] != "completed") {
        (Now, vec![])
    } else {
        let end = |run: &&Value| {
            (run["conclusion"].as_str().unwrap_or_default().to_uppercase(), run["databaseId"].as_i64().map(|id| id.to_string()))
        };
        of_ends(&runs.iter().map(end).collect::<Vec<_>>())
    }
}

/// Whether a cancelled run was cancelled before a runner took it: then the jobs that didn't pass have no
/// steps. GitHub also cancels what runs too long, and that has some.
fn never_ran(run: &str) -> bool {
    let fine = |job: &Value| {
        let end = job["conclusion"].as_str().unwrap_or_default().to_uppercase();
        PASSED.contains(&end.as_str()) || end == CANCELLED && job["steps"].as_array().is_none_or(Vec::is_empty)
    };
    let jobs = run_json("gh", &["run", "view", run, "--json", "jobs"]);
    jobs.is_some_and(|jobs| jobs["jobs"].as_array().is_some_and(|jobs| jobs.iter().all(fine)))
}

/// Tell the pull requests whose runs were cancelled before they began from failed ones. It's a call for
/// each such run, so only for those with a worktree here.
fn ask_cancelled(pulls: &mut [Pull]) {
    let mut trees = None;
    for pull in pulls.iter_mut().filter(|pull| !pull.cancelled.is_empty()) {
        if pull.is_here(trees.get_or_insert_with(worktrees)) && pull.cancelled.iter().all(|run| never_ran(run)) {
            pull.checks = Unrun;
        }
    }
}

/// The repo's worktrees, as git lists them.
fn worktrees() -> String {
    run("git", &["worktree", "list", "--porcelain"]).unwrap_or_default()
}

/// CI from the workflow runs, for a token that can't read checks. It's one call for all pull requests.
/// Only if there are more runs than that gives, the topics it may lack runs of get a call each:
/// those whose commit is older than the list goes back, as no run is older than its commit.
fn read_runs(pulls: &mut [Pull]) {
    let list = |more: &[&str]| {
        let limit = RUNS.to_string();
        let args = ["run", "list", "--limit", &limit, "--json", "databaseId,headSha,status,conclusion,createdAt"];
        match run_json("gh", &[&args, more].concat())? {
            Value::Array(runs) => Some(runs),
            _ => None,
        }
    };
    if pulls.is_empty() {
        return;
    }
    let Some(runs) = list(&[]) else { return };
    let cut = runs.len() >= RUNS;
    let back_to = runs.last().and_then(|run| parse(run["createdAt"].as_str()?));
    let trees = if cut { worktrees() } else { String::new() };
    for pull in pulls {
        let its: Vec<&Value> = runs.iter().filter(|run| run["headSha"] == pull.head.as_str()).collect();
        let ci = of_runs(&its);
        if !cut || ci.0 == Now {
            (pull.checks, pull.cancelled) = ci;
        } else if pull.is_here(&trees) {
            let made = run("git", &["show", "-s", "--format=%ct", &pull.head]).and_then(|at| at.trim().parse::<f64>().ok());
            if made.zip(back_to).is_some_and(|(made, back_to)| made > back_to) {
                (pull.checks, pull.cancelled) = ci;
            } else if let Some(its) = list(&["--commit", &pull.head]) {
                (pull.checks, pull.cancelled) = of_runs(&its.iter().collect::<Vec<_>>());
            }
        }
    }
}

/// How far a topic is, without how it looks: its pull request's number, if any, the state of
/// each of STAGES, and whether it waits on the user's own review.
pub struct Far {
    pub pull: Option<i64>,
    page: Option<Target>,
    pub stages: Vec<Stage>,
    pub yours: bool,
}

impl Far {
    fn ci(&self) -> Stage {
        self.stages.get(2).copied().unwrap_or(Later)
    }
}

/// All that is known now. The threads fill it, and the pane is drawn from it.
#[derive(Default)]
pub struct Facts {
    /// Whether there's a repository, and with it pull requests.
    repo: bool,
    pub topics: Vec<Topic>,
    pulls: Vec<Pull>,
    merged: Vec<Pull>,
    /// The panes of all agents that wait for an answer, of other projects too.
    pub blocked: Vec<String>,
    /// None until the first answer.
    pub herdr_ok: Option<bool>,
    pub github_ok: Option<bool>,
    /// Whether GitHub was ever read.
    pub github_read: bool,
}

impl Facts {
    pub fn far(&self, topic: &Topic) -> Far {
        if !self.repo {
            return Far { pull: None, page: None, stages: vec![], yours: false };
        }
        let mine = |pulls: &'_ [Pull]| {
            pulls.iter().position(|pull| !topic.branch.is_empty() && pull.branch == topic.branch && !pull.fork)
        };
        let Some(pull) = mine(&self.pulls).map(|at| &self.pulls[at]) else {
            return match mine(&self.merged).map(|at| &self.merged[at]) {
                Some(pull) => Far { pull: Some(pull.number), page: pull.page.clone(), stages: vec![Finished; 5], yours: false },
                None => Far { pull: None, page: None, stages: vec![Now, Later, Later, Later, Later], yours: false },
            };
        };
        let review = match pull.review.as_str() {
            "APPROVED" => Finished,
            "CHANGES_REQUESTED" => Bad,
            _ if pull.checks == Finished => Now,
            _ => Later,
        };
        // Not while CI or a reviewer is at it, nor before CI is right: then it's not the user's turn yet.
        let yours = topic.yours
            && matches!(pull.checks, Finished | Later | Unknown)
            && topic.reviewing.is_none()
            && matches!(review, Now | Later)
            && !matches!(topic.status(), Some("working" | "blocked"));
        Far {
            pull: Some(pull.number),
            page: pull.page.clone(),
            stages: vec![Finished, Finished, pull.checks, review, Later],
            yours,
        }
    }

    /// What waits on the user first: a blocked topic, then one for their review. Then those that go on by
    /// themselves, as agents or CI are at it.
    fn order(&self, topic: &Topic) -> u8 {
        let far = self.far(topic);
        match topic.status() {
            Some("blocked") => 0,
            _ if far.yours => 1,
            _ if topic.busy(&far) || far.ci() == Now => 2,
            _ => 3,
        }
    }

    /// The topics in their order, and the last merged pull requests.
    fn content(&self) -> (Vec<&Topic>, &[Pull]) {
        let mut topics: Vec<&Topic> = self.topics.iter().collect();
        topics.sort_by_cached_key(|topic| (self.order(topic), topic.name.clone()));
        (topics, &self.merged[..self.merged.len().min(10)])
    }

    fn problems(&self) -> String {
        let herdr = if self.herdr_ok == Some(false) { " · herdr isn't answering" } else { "" };
        let github = if self.github_ok == Some(false) { " · gh can't read GitHub" } else { "" };
        format!("{herdr}{github}")
    }

    /// The same for the pane, which also says why its colors aren't those of herdr's theme.
    fn troubles(&self) -> String {
        let theme = theme::unknown().map(|name| format!(" · herdr's theme {} is new here: coh update", clean(&name)));
        self.problems() + &theme.unwrap_or_default()
    }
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
    settings: Settings,
}

impl Looks {
    /// When that was first seen: now, if it's new.
    fn since(&self, key: &str) -> f64 {
        self.seen.get(key).copied().filter(|&since| since != 0.0).unwrap_or_else(now)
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
            looks: Mutex::new(Looks { file, seen, keep: false, user_merges: false, settings: Settings::new(&project) }),
            project,
            common,
            shown,
        }
    }

    pub fn facts(&self) -> MutexGuard<'_, Facts> {
        self.facts.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn ask_github(&self) {
        let fields = "number,url,headRefName,isCrossRepository,reviewDecision";
        let open = |fields: &str| run_json("gh", &["pr", "list", "--state", "open", "--limit", "100", "--json", fields]);
        // Some tokens can't read checks: then CI is what the workflow runs say.
        let pulls = open(&format!("{fields},statusCheckRollup")).map(|pulls| Pull::list(&pulls)).or_else(|| {
            let mut pulls = Pull::list(&open(&format!("{fields},headRefOid"))?);
            read_runs(&mut pulls);
            Some(pulls)
        });
        let pulls = pulls.map(|mut pulls| {
            ask_cancelled(&mut pulls);
            pulls
        });
        // gh lists by creation. The last updated ones hold those merged last, whenever they were opened.
        let merged = run_json(
            "gh",
            &[
                "pr",
                "list",
                "--state",
                "merged",
                "--search",
                "sort:updated-desc",
                "--limit",
                "50",
                "--json",
                "number,url,title,headRefName,isCrossRepository,mergedAt",
            ],
        );
        let mut facts = self.facts();
        facts.github_ok = Some(pulls.is_some() && merged.is_some());
        facts.github_read |= facts.github_ok == Some(true);
        if let Some(pulls) = pulls {
            facts.pulls = pulls;
        }
        if let Some(merged) = merged {
            facts.merged = Pull::list(&merged);
            facts.merged.sort_by_key(|pull| Reverse(pull.merged_at.clone()));
        }
    }

    fn ask_herdr(&self) {
        let mut looks = self.looks.lock().unwrap_or_else(PoisonError::into_inner);
        let (Some(spaces), Some(tabs), Some(agents)) = (listed("workspace"), listed("tab"), listed("agent")) else {
            self.facts().herdr_ok = Some(false);
            return;
        };
        let agents: Vec<Agent> = agents.iter().map(Agent::new).collect();
        let topics: Vec<Topic> = if self.common.is_some() {
            // Who merges, asked again only once a settings file has changed: you is the default.
            if let Some(merge) = looks.settings.news("Merge") {
                looks.user_merges = ["you", ""].contains(&merge.as_str());
            }
            spaces.iter().filter(|space| self.ours(space)).filter_map(|space| topic(space, &agents, &tabs, &looks)).collect()
        } else {
            // No worktrees here: another agent sits beside the coordinator, in its workspace.
            let here = env::var("HERDR_WORKSPACE_ID").ok();
            let beside = |agent: &&Agent| agent.space == here && !agent.name.as_deref().unwrap_or_default().ends_with("-coord");
            let name = |agent: &Agent| clean(agent.name.as_deref().filter(|name| !name.is_empty()).unwrap_or("unnamed"));
            agents
                .iter()
                .filter(beside)
                .map(|agent| card(name(agent), Some(agent), None, &[], String::new(), false, &looks))
                .collect()
        };
        // herdr reports no times, so keep when each status was first seen, also over a restart.
        let mut seen: BTreeMap<String, f64> = topics.iter().map(|topic| (topic.key.clone(), topic.since)).collect();
        seen.extend(topics.iter().filter_map(|topic| Some((topic.review_key.clone(), topic.reviewing?))));
        if seen != looks.seen {
            looks.seen = seen;
            if looks.keep {
                let _ = save(&looks.file, &json!(looks.seen));
            }
        }
        let mut facts = self.facts();
        facts.blocked = agents.iter().filter(|agent| agent.blocked()).filter_map(|agent| agent.pane.clone()).collect();
        facts.topics = topics;
        facts.herdr_ok = Some(true);
    }

    /// The filter of the coh-watch skill's quiet.sh: this repo's worktrees, but not the coordinators' or general's.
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
        let (age, mut parts) = (now() - topic.at(), vec![word.clone()]);
        if age >= 60.0 {
            parts[0] += &format!(" for {}", span(age)); // a new one has no time yet
        }
        if let Some(pull) = far.pull {
            let state = match far.stages[..] {
                [.., Finished] => " merged".to_owned(),
                [_, _, checks, review, _] => {
                    // Not twice, if the status says it already.
                    let ci = Some(checks.of_ci()).filter(|ci| *ci != word).map_or(String::new(), |ci| format!(" {ci}"));
                    let review = match review {
                        Finished => ", approved",
                        Bad => ", changes requested",
                        _ => "",
                    };
                    ci + review
                }
                _ => String::new(),
            };
            parts.push(format!("#{pull}{state}"));
        } else if facts.repo {
            parts.push(if facts.github_read { "no pull request yet" } else { "pull request unknown" }.to_owned());
        }
        if topic.workers > 0 {
            parts.push(format!("+{} worker{}", topic.workers, if topic.workers == 1 { "" } else { "s" }));
        }
        format!("- **{}**: {}", topic.name, parts.join(" · "))
    }
}

/// A workspace's topic: its lead is the agent in the first tab, and any other agent is its worker.
fn topic(space: &Value, agents: &[Agent], tabs: &[Value], looks: &Looks) -> Option<Topic> {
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
    let branch = git(&["branch", "--show-current"]);
    let yours =
        looks.user_merges || !branch.is_empty() && git(&["config", "--get", &format!("branch.{branch}.coordReview")]) == "you";
    let folder = path.rsplit('/').next().unwrap_or_default();
    let name = clean(space["label"].as_str().filter(|label| !label.is_empty()).unwrap_or(folder));
    Some(card(name, lead.map(|at| inside[at]), Some(id.to_owned()), &workers, branch, yours, looks))
}

fn card(
    name: String,
    agent: Option<&Agent>,
    place: Option<String>,
    workers: &[&Agent],
    branch: String,
    yours: bool,
    looks: &Looks,
) -> Topic {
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
    let review_key = format!("{at} {name} reviewing");
    Topic {
        since: looks.since(&key),
        reviewing: agent.filter(|agent| agent.reviewing).map(|_| looks.since(&review_key)),
        helped: workers.iter().any(|worker| worker.working()),
        stuck: workers.iter().any(|worker| worker.blocked()),
        asker: stuck.and_then(|worker| worker.pane.clone()),
        workers: workers.len(),
        worker_panes: workers.iter().filter_map(|worker| worker.pane.clone()).collect(),
        doing: clean(&doing),
        key,
        review_key,
        place,
        name,
        status,
        branch,
        yours,
        pane,
    }
}

impl Screen for Report {
    const RESTS: bool = false;
    const CLICKS: bool = true;

    fn once(&self) {
        self.ask_herdr();
        if self.common.is_some() {
            self.ask_github();
        }
    }

    fn start(self: Arc<Self>) {
        self.looks.lock().unwrap_or_else(PoisonError::into_inner).keep = true;
        let report = Arc::clone(&self);
        every(&self.shown, 5, 5, move || report.ask_herdr());
        if self.common.is_some() {
            let report = Arc::clone(&self);
            every(&self.shown, 120, 120, move || report.ask_github());
            Sidebar::start(self);
        }
    }

    fn chat(&self) -> Vec<String> {
        let (facts, p) = (self.facts(), OWN);
        let (topics, recent) = facts.content();
        let need = need_you(&topics).map_or(String::new(), |need| format!(" · {need}"));
        let mut out = vec![format!("**{}** · {} open{need}{}", self.project, topics.len(), facts.problems()), String::new()];
        out.extend(topics.iter().map(|topic| self.item(&facts, topic, &p)));
        if topics.is_empty() && facts.herdr_ok == Some(true) {
            let none = if facts.repo { "Nothing open." } else { "No other agents here, and no repository to report on." };
            out.push(none.to_owned());
        }
        if !recent.is_empty() {
            out.extend([String::new(), "**Merged**".to_owned()]);
            out.extend(recent.iter().map(|pull| format!("- #{} {}", pull.number, pull.title)));
        }
        // The list is "1. item" and so on, or a line that says there is none.
        let listed = Settings::new(&self.project).run(&["next"]).unwrap_or_default();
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
        let (count, need) = (topics.len() as i64, need_you(&topics));
        let recently = if recent.is_empty() { String::new() } else { format!(" · {} recently merged", recent.len()) };
        let mut note = format!(" {count} open{recently}{}", facts.troubles());
        if cols < length(&self.project) + length(&note) + if need.is_some() { 17 } else { 0 } {
            note = format!(" {count} open{}", facts.troubles()); // the merged ones give way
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
        let name_width = longest.min((cols - 41).max(12)).min(28);
        let gap = if cols >= name_width + 72 { 8 } else { 2 };
        let mut names: Vec<Line> = Vec::new();
        if facts.repo && gap == 8 {
            let stages: String = STAGES.iter().map(|name| format!("{name:8}")).collect();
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
        let tell = count + topics.iter().filter(|topic| !topic.doing.is_empty()).count() as i64 <= space;
        for topic in show {
            let far = facts.far(topic);
            let color = topic.look(&far, p).0;
            out.push(row(topic, &far, name_width, gap, p, beat));
            if tell && !topic.doing.is_empty() {
                let mut doing = fit(&topic.doing, (cols - 5).max(1)).0.to_owned();
                if doing != topic.doing {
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
                out.push(vec![
                    plain("  ").to(pull.page.clone()),
                    s("✓", fade(p.of_status(Some("done")), p.off, 6.0)),
                    plain(" "),
                    s(format!("#{}", pull.number), p.dim).link(pull.page.clone()),
                    s(" ".repeat(4usize.saturating_sub(pull.number.to_string().len())), p.dim),
                    s(&pull.title, fade(p.text, p.dim, 5.0)),
                ]);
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
    // No tick beside CI that runs or failed, though its lead is done.
    let mut mark = match far.ci() {
        _ if busy => mark(Some("working")),
        Now if !topic.blocked() => mark(Some("working")),
        Bad if !topic.blocked() => Bad.dot(),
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
        pill(color, &format!("{word:11}"), p.ink),
        plain(" "),
    ];
    row.extend(dots(&far.stages, busy, gap, p, beat));
    row.push(s(format!("  {}", span(now() - topic.at())), p.dim));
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
    for (i, &stage) in stages.iter().enumerate() {
        let color = match stage {
            Bad => p.red,
            _ if stage.reached() => mix(p.blue, p.pink, i as f64 / 4.0),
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
            let color = mix(p.blue, p.pink, (i as f64 + j as f64 / gap as f64) / 4.0);
            let color = match (done, here, beat) {
                (true, false, _) | (true, _, None) => color,
                (false, true, None) => mix(p.off, color, 0.4),
                (_, true, Some(beat)) => {
                    let light = (beat.step as f64 * 0.4) % (gap as f64 + 4.0);
                    let glow = (1.0 - (j as f64 - light).abs() / 2.0).max(0.0);
                    mix(if done { color } else { p.off }, mix(p.blue, p.pink, (i as f64 + 0.5) / 4.0), glow)
                }
                _ => p.off,
            };
            out.push(s(if done || here { "━" } else { "─" }, color));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw::{changes, hit, paint, paint_plain};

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
            place: None,
            name: name.to_owned(),
            status: pane.map(|_| "working".to_owned()),
            since: now(),
            reviewing: None,
            workers: 1,
            helped: false,
            branch: name.to_owned(),
            yours: false,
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
        *report.facts() = Facts {
            repo: true,
            topics,
            pulls: Pull::list(&json!([pull(7, "a")])),
            merged: Pull::list(&json!([pull(5, "gone"), pull(4, "z")])),
            herdr_ok: Some(true),
            ..Facts::default()
        };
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
            ("done", false, "CANCELLED", OWN.teal, "done"),
            ("idle", false, "CANCELLED", OWN.green, "idle"),
        ] {
            let mut topic = open("a", Some("p1"), "");
            (topic.status, topic.reviewing) = (Some(status.to_owned()), reviewing.then(now));
            let mut pull = pull(7, "a");
            pull["statusCheckRollup"] = json!([{"conclusion": ci}]);
            let report = report(vec![topic]);
            let mut facts = report.facts();
            facts.pulls = Pull::list(&json!([pull]));
            if ci == "CANCELLED" {
                facts.pulls[0].checks = Unrun; // as ask_cancelled() finds it
            }
            let topic = &facts.topics[0];
            assert!(topic.look(&facts.far(topic), &OWN) == (color, says.to_owned()), "{says}");
            assert!(need_you(&facts.content().0).is_none());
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
        report.facts().pulls = Pull::list(&json!([{"number": 7, "headRefName": "a", "url": "file:///x/pull/7"}]));
        assert_eq!(on(&clicks(&report, 100, 30), "▌ ▸ a"), "p1 p1 p1 p1 p1");
    }
}
