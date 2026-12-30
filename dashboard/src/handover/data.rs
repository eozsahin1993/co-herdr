//! What is looked up for it: whose it is, git for its branch, GitHub for the pull request and CI, and the setting for reviews. It's
//! also what writes the handover down.

use super::logic::{Ci, Fields, No, Pull, Pushed, Reviewed, Stands, Topic};
use crate::ask::{git, github, goes_to, herdr, turns};
use crate::settings::{in_force, logic::catalog::Key};
use crate::shared::turn::{By, Handover, Role, State, Turn};
use crate::time::now;
use std::env;
use std::path::PathBuf;

pub fn is_a_worker() -> bool {
    env::var_os("HEEL_WORKER").is_some_and(|worker| !worker.is_empty())
}

pub struct Lead {
    /// Where its turns are written down.
    pub file: PathBuf,
}

impl Lead {
    /// By the file of its hook. Or else, for an agent without one, by its pane.
    pub fn who_asks() -> Result<Self, No> {
        let file = env::var_os("TURN_FILE").filter(|file| !file.is_empty());
        file.map_or_else(Lead::by_pane, |file| Ok(Lead { file: file.into() }))
    }

    pub fn by_pane() -> Result<Self, No> {
        let agents = herdr::agents().unwrap_or_default();
        let its = herdr::pane().and_then(|pane| agents.into_iter().find(|agent| agent.pane.as_ref() == Some(&pane)));
        let (name, cwd) = its.and_then(|its| Some((its.name?, its.cwd))).ok_or(No::Name)?;
        Ok(Lead { file: turns::file(&name, &cwd) })
    }

    /// How its topic stands. None without a worktree, as nothing can be looked up then. For `ready`, that is all there is to it.
    pub fn topic(&self, state: &State) -> Result<Option<Topic>, No> {
        let Some(tree) = turns::tree_of(&self.file).filter(|tree| goes_to(tree)) else { return Ok(None) };
        let (path, ready) = (tree.to_string_lossy(), *state == State::Ready);
        let git = git::At(&path);
        let no_reviews = in_force(Key::Review).as_deref() == Some("none");
        let (branch, head) = git::at(&path);
        let reviewed = if ready && !no_reviews { reviewed(&git, &branch, &head) } else { None };
        let changed = if ready { git.changed().map_err(|failed| No::Failed(failed.to_string()))? } else { 0 };
        let pull = if branch.is_empty() || !git.has_remote() { Pull::NotAsked } else { pull(&branch, &head, ready) };
        Ok(Some(Topic { branch, head, changed, no_reviews, reviewed, pull }))
    }

    pub fn hands_over(&self, state: &State, fields: Fields, topic: Option<&Topic>, facts: &[String]) -> Result<(), No> {
        let agent = self.file.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        let head = topic.map(|topic| topic.head.clone()).unwrap_or_default();
        let [user, tested, review, open] = fields.all();
        let written = turns::change(&self.file, |record| {
            // Without the hook, the last turn that is written down is from before, and says nothing about this one. With it this is a
            // turn, also if its beginning couldn't be written down: this must not look as if it came before that turn.
            if !turns::has_hooks(record) {
                record.turn = None;
            } else if record.turn.is_none() {
                record.turn = Some(Turn { n: Some(1), by: Some(By::Itself), began: Some(now()), ..Turn::default() });
            }
            record.agent = Some(agent);
            record.role = Some(Role::Lead);
            record.handover = Some(Handover {
                state: Some(state.clone()),
                at: Some(now()),
                turn: record.turn.as_ref().and_then(|turn| turn.n),
                commit: Some(head),
                user,
                tested,
                review,
                open,
                facts: facts.to_vec(),
                ..Handover::default()
            });
        });
        written.map_err(|_| No::NotWritten(self.file.clone()))
    }
}

/// What the heel-review skill's review.sh has kept with that branch, and how that commit stands to the last one.
fn reviewed(git: &git::At, branch: &str, head: &str) -> Option<Reviewed> {
    let commit = git.mark(branch, "coordReviewed")?;
    let stands = if commit != head && git.is_in(head, &commit) {
        Stands::After
    } else if git.is_in(&commit, head) {
        Stands::Before(git.count(&commit, head))
    } else {
        Stands::Gone
    };
    Some(Reviewed { commit, stands })
}

/// As may-merge.sh looks at them: a fork's branch can have the same name, and of each workflow only the last run counts.
fn pull(branch: &str, head: &str, ready: bool) -> Pull {
    let args = ["--state", "open", "--head", branch, "--json", "number,headRefOid,isDraft,isCrossRepository"];
    let Ok(pulls) = github::pulls(&args) else {
        let pushed = if !ready { Pushed::NotAsked } else { git::pushed(branch).map_or(Pushed::Unread, Pushed::At) };
        return Pull::Unread(pushed);
    };
    let Some(pull) = pulls.into_iter().find(|pull| !pull.fork) else { return Pull::None };
    let ci = ready.then(|| Ci {
        went: github::went(branch, &pull.head).ok(),
        is_new: git::made(head).is_some_and(|made| now() - made < 120.0),
    });
    Pull::Open { number: pull.number.unwrap_or_default(), head: pull.head, draft: pull.draft, ci }
}
