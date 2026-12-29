//! What the report asks herdr, git and GitHub, and what it makes of the answers: the topics.

use super::project::{Pull, Work};
use super::testing::Shells;
use crate::claude::waits_for;
use crate::herdr;
use crate::report::logic::facts::{Doing, Listed};
use crate::report::logic::topics::{Topic, Wait};
use crate::report::Report;
use crate::settings::data::watch::Watch;
use crate::settings::logic::catalog::Key;
use crate::system::{load, run, run_json, save};
use crate::text::clean;
use crate::time::now;
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::PoisonError;

/// How an item on "Next up" starts that the user has to do after a merge.
const AFTER: &str = "After merge:";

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

/// herdr's workspaces, tabs or agents: from its socket, or else from its command.
fn listed(kind: &str) -> Option<Vec<Value>> {
    let rows = |answer: Value| match answer.pointer(&format!("/result/{kind}s")) {
        Some(Value::Array(rows)) => Some(rows.clone()),
        _ => None,
    };
    herdr::ask(&format!("{kind}.list"), json!({})).ok().and_then(rows).or_else(|| rows(run_json("herdr", &[kind, "list"])?))
}

/// The list "Next up".
pub fn listed_next(project: &str) -> Listed {
    // It's "1. item" and so on, or a line that says there is none.
    let listed = Watch::new(project).next().unwrap_or_default().join("\n");
    let items = listed.lines().filter_map(|line| line.split_once(". "));
    let items: Vec<String> =
        items.filter(|(n, _)| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())).map(|(_, item)| clean(item)).collect();
    let (after, next): (Vec<String>, Vec<String>) = items.into_iter().partition(|item| item.starts_with(AFTER));
    Listed { after: after.iter().map(|item| item[AFTER.len()..].trim().to_owned()).collect(), next }
}

/// What stays from one look at herdr to the next.
pub struct Looks {
    file: PathBuf,
    /// When each topic's status was first seen, by its key.
    seen: BTreeMap<String, f64>,
    /// Not with --once, which only looks.
    pub keep: bool,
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
    pub fn new(project: &str) -> Self {
        let file = crate::state().join(format!("{project}.report.json"));
        let seen =
            load(&file).as_object().into_iter().flatten().filter_map(|(key, at)| Some((key.clone(), at.as_f64()?))).collect();
        Looks {
            file,
            seen,
            keep: false,
            user_merges: false,
            user_reviews: false,
            settings: Watch::new(project),
            review_settings: Watch::new(project),
            limit_settings: Watch::new(project),
            limit: None,
            shells: Shells::default(),
            testing: HashSet::new(),
            alive: HashSet::new(),
            pushed: HashMap::new(),
        }
    }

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
    /// What the project is, its pull requests, and what was merged. What git knows by itself is there at
    /// once, as gh takes a second.
    pub fn ask_project(&self) {
        let mut project = self.known().project.clone();
        project.ask_git();
        self.known().project = project.clone();
        let read = project.ask_github();
        self.asked.store(true, Relaxed);
        let mut known = self.known();
        let waits = known.topics.iter().any(|topic| topic.waits.is_some());
        known.project = project;
        known.github_ok = Some(read);
        known.github_read |= read;
        drop(known);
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
        let mut known = self.known();
        // Also for one that it says nothing of, as it was asked: else each look would ask again.
        let waits = known.topics.iter().filter_map(|topic| topic.waits.clone()).map(|wait| {
            let (other, state) = told.get(wait.branch.as_str()).copied().unwrap_or((&wait.other, ""));
            let found = (other.to_owned(), state.to_owned());
            (wait, found)
        });
        let waits = waits.collect();
        known.waits = waits;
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
                Some(limit) if i >= free => Doing::Limited(limit),
                _ => Doing::Placed,
            };
            let name = clean(&branch.replace('/', "-"));
            let since = entry["at"].as_f64().unwrap_or_else(now);
            Some(Topic { queued: true, branch: branch.to_owned(), doing, since, ..card(name, None, None, &[], looks) })
        };
        list.iter().filter(waits).enumerate().filter(|(_, entry)| own(entry).is_none()).filter_map(row).collect()
    }

    pub fn ask_herdr(&self) {
        let mut looks = self.looks.lock().unwrap_or_else(PoisonError::into_inner);
        let (Some(spaces), Some(tabs), Some(agents)) = (listed("workspace"), listed("tab"), listed("agent")) else {
            self.known().herdr_ok = Some(false);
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
            let project = self.known().project.clone();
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
        let mut known = self.known();
        let ahead = looks.pushes(&topics, &known.project.pulls, self.asked.swap(false, Relaxed));
        known.led = spaces.iter().filter(|space| space["worktree"]["repo_key"].as_str() == self.common.as_deref()).any(|space| {
            let named = |agent: &Agent| agent.name.as_deref().unwrap_or_default().ends_with("-coord");
            agents.iter().any(|agent| agent.space.as_deref() == space["workspace_id"].as_str() && named(agent))
        });
        known.ahead = ahead;
        known.blocked = agents.iter().filter(|agent| agent.blocked()).filter_map(|agent| agent.pane.clone()).collect();
        known.topics = topics;
        known.queued = queued;
        known.herdr_ok = Some(true);
        // A new one is looked at right away, and all of them again whenever GitHub is.
        let new = known.topics.iter().filter_map(|topic| topic.waits.as_ref()).any(|wait| !known.waits.contains_key(wait));
        drop(known);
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
        (Some(agent), _) if agent.blocked() => Doing::Asks(waits_for(&agent.cwd, &agent.session)),
        (_, Some(stuck)) => {
            // A worker is its lead's: it shows there.
            status = Some("blocked".to_owned());
            Doing::Worker(clean(stuck.short(agent)))
        }
        (Some(agent), _)
            if agent.name.as_ref() != Some(&agent.title) && ![&name, "Claude Code"].contains(&agent.title.as_str()) =>
        {
            Doing::Title(clean(&agent.title))
        }
        _ => Doing::Title(String::new()),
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
        doing,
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
