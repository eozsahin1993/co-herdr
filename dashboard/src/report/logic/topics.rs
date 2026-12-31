//! What is known of the topics, and what follows from it: what each is at, how far it is, whose turn it is, and their order.
//! The files in ../data/ find it out.

use super::facts::Stage::{self, Bad, Finished, Later, Now, Unknown, Unrun};
use super::facts::{Ask, At, Doing, Facts, Far, Gave, Merged, Need, Other, Review, Row, Side, Step, Trouble, Turn, Why};
use super::remote::{Remote, Work};
use crate::shared::pull::Pull;
use crate::shared::turn::State;
use crate::text::clean;
use crate::time::parse;
use std::collections::{HashMap, HashSet};

/// What a topic waits for, as the heel-watch skill's topic.sh keeps it with its branch.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Wait {
    pub branch: String,
    /// The branch of the other topic, by its name at that time.
    pub other: String,
    /// Since when, in seconds.
    pub at: String,
}

/// How that stands, as waiting.sh finds it: what the other branch is called now, and its state.
pub type Waits = HashMap<Wait, (String, String)>;

/// A topic as the report follows it, or an agent beside the coordinator where there are no worktrees.
#[derive(Default)]
pub struct Watched {
    /// What stays the same as long as its status does, its review does, and its tests run.
    pub key: String,
    pub review_key: String,
    pub test_key: String,
    /// Its workspace.
    pub place: Option<String>,
    pub name: String,
    pub status: Option<String>,
    pub since: f64,
    /// Since when it's being reviewed, by its lead's reviewer or by the coordinator.
    pub reviewing: Option<f64>,
    /// Since when its lead or a worker of its runs tests.
    pub testing: Option<f64>,
    pub workers: usize,
    /// Whether a worker of its works.
    pub helped: bool,
    pub branch: String,
    /// Its last commit, and the last one that agents have reviewed.
    pub head: String,
    pub reviewed: String,
    /// What git says of its branch, asked only if GitHub can't: see Remote::work().
    pub work: Work,
    /// Its branch as it was last pushed from here.
    pub pushed: String,
    /// The last commit that passed the coordinator's final check.
    pub checked: String,
    /// Whether the user merges it, or says when, and hasn't said so yet.
    pub yours: bool,
    pub held: bool,
    pub waits: Option<Wait>,
    /// Whether it hasn't begun: then it's only in the file of the queued ones.
    pub queued: bool,
    pub doing: Doing,
    /// What its lead has handed over, if that still counts.
    pub gave: Option<Gave>,
    /// Whether a worker of its waits for an answer.
    pub stuck: bool,
    /// The pane of the first one that does, if the lead itself doesn't.
    pub asker: Option<String>,
    pub pane: Option<String>,
    pub worker_panes: Vec<String>,
}

impl Watched {
    fn status(&self) -> Option<&str> {
        self.status.as_deref()
    }

    pub fn blocked(&self) -> bool {
        self.status() == Some("blocked")
    }

    /// Its pull request among these.
    pub fn pull<'a>(&self, pulls: &'a [Pull]) -> Option<&'a Pull> {
        Pull::of(&self.branch, pulls)
    }

    /// Whether its lead works. One whose turn is over does too while the tests it started go on.
    fn works(&self) -> bool {
        !self.blocked() && (self.status() == Some("working") || self.testing.is_some())
    }

    /// What its lead has handed over, unless that has gone on: herdr knows it a moment before the lead's hook has written it down. What
    /// was in its way before the topic was merged isn't any more. But it can have gone on in the same branch since then.
    fn handed_over(&self, far: &Far) -> Option<&Gave> {
        let goes_on = matches!(self.status(), Some("working" | "blocked"));
        let is_over = |gave: &Gave| gave.state == State::Stuck && far.merged.is_some_and(|merged| gave.at < merged);
        self.gave.as_ref().filter(|gave| !goes_on && !is_over(gave))
    }

    /// Whether it can't go on by itself, and that is what the topic stands still for. Also when the coordinator has answered and the lead
    /// hasn't read that yet: nobody is at it until then, and an answer can get lost.
    fn is_stuck(&self, far: &Far) -> bool {
        let is_stuck = self.handed_over(far).is_some_and(|gave| gave.state == State::Stuck);
        is_stuck && matches!(far.turn, None | Some(Turn::Check))
    }

    /// Since when it's at that.
    fn at_since(&self, far: &Far) -> f64 {
        if let (Some(Turn::Waits), Some(wait)) = (far.turn, &self.waits) {
            return self.since.max(wait.at.parse().unwrap_or_default());
        }
        let more = self.reviewing.or(self.testing.filter(|_| far.ci != Bad && far.turn.is_none()));
        more.filter(|_| !self.blocked()).unwrap_or(self.since)
    }

    /// Whether agents are at it: the lead, a reviewer, or a worker. A worker doesn't count while CI runs, as that is what
    /// a lead waits for whose own turn is over.
    fn busy(&self, far: &Far) -> bool {
        let helped = self.helped && far.ci != Now;
        far.turn.is_none() && (self.works() || !self.blocked() && (self.reviewing.is_some() || helped))
    }

    /// What it's at: herdr's status of its lead, or what says more than that.
    pub fn at(&self, far: &Far) -> At {
        match (self.status(), far.ci) {
            (Some("blocked"), _) => At::Blocked,
            _ if self.reviewing.is_some() => At::Reviewing,
            (_, Bad) if self.busy(far) => At::FixingCi,
            _ if self.testing.is_some() && far.turn.is_none() => At::Testing,
            _ if self.busy(far) => At::Working,
            _ if self.is_stuck(far) => At::Stuck,
            (_, Now | Bad | Unrun) => At::Ci(far.ci),
            _ if far.turn.is_some() => far.turn.map_or(At::NoAgent, At::Turn),
            (None, _) => At::NoAgent,
            (Some(status), _) => At::Other(clean(status)),
        }
    }
}

/// All that is known now. The threads fill it, and the pane is drawn from it.
#[derive(Default)]
pub struct Known {
    /// Whether there's a repository, and with it pull requests.
    pub repo: bool,
    pub remote: Remote,
    pub topics: Vec<Watched>,
    /// The panes of all agents that wait for an answer, of other projects too.
    pub blocked: Vec<String>,
    /// None until the first answer.
    pub herdr_ok: Option<bool>,
    pub github_ok: Option<bool>,
    /// Whether the last look at herdr, or at the project, broke off, by a mistake in here and not as nobody answered.
    pub herdr_broke: bool,
    pub remote_broke: bool,
    /// Whether what is sent to herdr's sidebar breaks off each time.
    pub sidebar_broke: bool,
    /// Whether GitHub was ever read.
    pub github_read: bool,
    /// Whether a coordinator of this repository runs.
    pub led: bool,
    /// Those that can't begin yet, the first one first.
    pub queued: Vec<Watched>,
    pub waits: Waits,
    /// The branches that were pushed since GitHub was read: what it said of their CI is about an older commit.
    pub ahead: HashSet<String>,
}

impl Known {
    fn steps(&self) -> &'static [Step] {
        match (self.repo, self.remote.github, self.remote.ci) {
            (false, ..) => &[],
            (_, false, _) => &[Step::Work, Step::Review, Step::Merged],
            (_, _, false) => &[Step::Work, Step::Pull, Step::Review, Step::Merged],
            _ => &[Step::Work, Step::Pull, Step::Ci, Step::Review, Step::Merged],
        }
    }

    /// What it waits for, as long as that isn't merged.
    fn waits_for(&self, topic: &Watched) -> Option<(String, Other)> {
        let wait = topic.waits.as_ref()?;
        let (other, state) = self.waits.get(wait).map_or((wait.other.as_str(), ""), |(other, state)| (other, state));
        let how = match state {
            "merged" | "over" => return None,
            "closed" => Other::Closed,
            "gone" => Other::Gone,
            _ => Other::Open,
        };
        Some((self.named(other), how))
    }

    /// The topic on that branch, by the name in its row.
    fn named(&self, branch: &str) -> String {
        let topic = self.topics.iter().find(|topic| topic.branch == branch);
        topic.map_or_else(|| clean(&branch.replace('/', "-")), |topic| topic.name.clone())
    }

    /// Why it stands still, or else what its agents say of it.
    pub fn why<'a>(&self, topic: &'a Watched, far: &Far) -> Why<'a> {
        if let Some((other, how)) = self.waits_for(topic).filter(|_| far.turn == Some(Turn::Waits)) {
            return Why::Waits(other, how);
        }
        // The wait is over, and nobody has gone on yet.
        let idle = far.turn.is_none()
            && !matches!(far.ci, Now | Bad | Unrun)
            && !matches!(topic.status(), Some("working" | "blocked"))
            && !topic.busy(far);
        match topic.waits.as_ref().filter(|_| idle).and_then(|wait| self.waits.get(wait)) {
            Some((other, state)) if state == "merged" => Why::GoesOn(self.named(other)),
            _ => topic.handed_over(far).filter(|gave| !gave.words.is_empty()).map_or(Why::Doing(&topic.doing), Why::Gave),
        }
    }

    pub fn far<'a>(&'a self, topic: &Watched) -> Far<'a> {
        let steps = self.steps().len();
        let nothing =
            Far { pull: None, url: "", stages: vec![Later; steps], ci: Later, review: Review::None, turn: None, merged: None };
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
        if !self.remote.github {
            let reviewed = !topic.head.is_empty() && topic.reviewed == topic.head;
            let still = !reviewed && topic.reviewing.is_none() && at_work;
            return match topic.work {
                Work::Merged => Far { stages: vec![Finished; steps], merged: Some(f64::MAX), ..nothing },
                Work::Open if !still => {
                    let done = reviewed && topic.reviewing.is_none();
                    let (review, came_to) = if done { (Finished, Review::Reviewed) } else { (Now, Review::None) };
                    Far { stages: vec![Finished, review, Later], review: came_to, turn: turn(&topic.head), ..nothing }
                }
                _ => Far { stages: vec![Now, Later, Later], turn: begun, ..nothing },
            };
        }
        let Some(pull) = topic.pull(&self.remote.pulls) else {
            return match topic.pull(&self.remote.merged) {
                Some(pull) => Far {
                    pull: pull.number,
                    url: &pull.url,
                    stages: vec![Finished; steps],
                    ci: Finished,
                    merged: Some(parse(&pull.merged_at).unwrap_or(f64::MAX)),
                    ..nothing
                },
                None => Far { stages: filled(vec![Now; steps]), turn: begun, ..nothing },
            };
        };
        // Both are only true of that commit. The pull request may not have the last one yet, or be ahead.
        let reviewed = !topic.head.is_empty() && topic.reviewed == topic.head && pull.head == topic.head;
        let (review, came_to) = match pull.review.as_str() {
            "CHANGES_REQUESTED" => (Bad, Review::ChangesRequested),
            _ if topic.reviewing.is_some() => (Now, Review::None),
            "APPROVED" => (Finished, Review::Approved),
            _ if reviewed => (Finished, Review::Reviewed),
            _ => (Now, Review::None),
        };
        let checks = if self.ahead.contains(&topic.branch) { Now } else { pull.checks.come_to().into() };
        let ci = if self.remote.ci { checks } else { Later };
        let mut stages = vec![Finished, Finished, ci, review, Later];
        if !self.remote.ci {
            stages.remove(2);
        }
        let stages = filled(stages);
        Far {
            pull: pull.number,
            url: &pull.url,
            review: if stages[steps - 2] == review { came_to } else { Review::None },
            stages,
            ci,
            // Not before CI is right: the row says what's wrong with it then.
            turn: match turn(&pull.head).filter(|_| matches!(ci, Finished | Later | Unknown)) {
                Some(Turn::You | Turn::Merge) if pull.review == "CHANGES_REQUESTED" => Some(Turn::Check),
                turn => turn,
            },
            merged: None,
        }
    }

    /// The same for herdr's sidebar, where a line can't say that there may be a pull request that isn't known yet.
    pub fn far_for_sidebar<'a>(&'a self, topic: &Watched) -> Far<'a> {
        let mut far = self.far(topic);
        if far.pull.is_none() && !self.github_read {
            far.stages = vec![Stage::Unknown; far.stages.len()];
        }
        far
    }

    /// What it needs from the user, if anything.
    pub fn need(&self, topic: &Watched) -> Option<Need> {
        if topic.blocked() {
            return Some(match topic.doing {
                _ if topic.stuck => Need::Worker,
                Doing::Asks(Ask::Question(_)) => Need::Question,
                _ => Need::Answer,
            });
        }
        let far = self.far(topic);
        (far.turn == Some(Turn::You)).then_some(Need::Review(far.pull))
    }

    /// If it's stuck, as its row says it. That is for the coordinator first too, so it never needs the user as well.
    pub fn stuck(&self, topic: &Watched) -> Option<Side<'static>> {
        let far = self.far(topic);
        // The pull request that it's stuck with, so not one from before that is merged.
        (topic.at(&far) == At::Stuck).then_some(Side::Stuck(far.pull.filter(|_| far.merged.is_none())))
    }

    /// What the coordinator has to go on with, as its lead has handed it over as ready, if its row says nothing else.
    pub fn ready(&self, topic: &Watched) -> Option<Side<'static>> {
        let far = self.far(topic);
        let goes_on = matches!(topic.at(&far), At::Turn(Turn::Check | Turn::Merge) | At::Other(_)) && far.merged.is_none();
        (goes_on && topic.handed_over(&far)?.state == State::Ready).then_some(Side::Ready(far.pull))
    }

    fn row<'a>(&'a self, topic: &'a Watched) -> Row<'a> {
        let far = self.far(topic);
        Row {
            name: &topic.name,
            lead: topic.pane.as_deref(),
            status: topic.status(),
            at: topic.at(&far),
            since: topic.at_since(&far),
            why: self.why(topic, &far),
            busy: topic.busy(&far),
            on_user: topic.blocked() || matches!(far.turn, Some(Turn::You | Turn::Held)),
            workers: topic.workers,
            far,
        }
    }

    pub fn facts<'a>(&'a self, project: &'a str) -> Facts<'a> {
        // A blocked topic first, then one for the user's review, and then those that go on by themselves, as agents or CI are at it.
        let order = |row: &Row| match row {
            _ if row.is_blocked() => 0,
            _ if row.on_user => 1,
            _ if row.busy || row.far.ci == Now => 2,
            _ => 3,
        };
        let mut topics: Vec<Row> = self.topics.iter().map(|topic| self.row(topic)).collect();
        topics.sort_by_cached_key(|row| (order(row), row.name));
        topics.extend(self.queued.iter().map(|topic| self.row(topic)));
        let last = self.remote.merged.iter().take(10);
        Facts {
            project,
            repo: self.repo,
            ci: self.repo && self.remote.ci,
            steps: self.steps(),
            herdr: self.herdr_ok,
            github_read: self.github_read,
            troubles: self.troubles(&topics),
            open: self.topics.len(),
            topics,
            merged: last.map(|pull| Merged { number: pull.number, url: &pull.url, title: &pull.title }).collect(),
        }
    }

    fn troubles(&self, topics: &[Row]) -> Vec<Trouble> {
        let github = match self.github_ok {
            _ if self.repo && !self.remote.github => Some(Trouble::NotOnGithub),
            Some(false) if !self.remote_broke => Some(Trouble::GithubCantBeRead),
            _ => None,
        };
        // Nobody goes on with these by themselves then.
        let turn = |row: &Row| matches!(row.far.turn, Some(Turn::Check | Turn::Merge | Turn::Waits | Turn::Queued));
        let its = |row: &Row| turn(row) || row.at == At::Stuck;
        let left = !self.led && self.herdr_ok == Some(true) && topics.iter().any(its);
        let herdr = (self.herdr_ok == Some(false) && !self.herdr_broke).then_some(Trouble::HerdrIsSilent);
        let broke = (self.herdr_broke || self.remote_broke).then_some(Trouble::LookBroke);
        let sidebar = self.sidebar_broke.then_some(Trouble::SidebarBroke);
        [herdr, broke, sidebar, github, left.then_some(Trouble::NoCoordinator)].into_iter().flatten().collect()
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Git knows no time of it, so all was before.
    #[test]
    fn what_is_merged_without_github_waits_for_nobody() {
        let remote = Remote { github: false, ..Remote::default() };
        let known = Known { repo: true, remote, ..Known::default() };
        let topic = |state, work| {
            let gave = Some(Gave { state, at: 5.0, words: "In the way".to_owned() });
            Watched { status: Some("idle".to_owned()), branch: "feat/a".to_owned(), work, gave, ..Watched::default() }
        };
        for (work, waits) in [(Work::Open, true), (Work::Merged, false)] {
            let stuck = topic(State::Stuck, work);
            assert_eq!(stuck.at(&known.far(&stuck)) == At::Stuck, waits);
            assert_eq!(known.ready(&topic(State::Ready, work)).is_some(), waits);
        }
    }
}
