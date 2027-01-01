//! What is found of a topic: herdr is asked for its agents, git for its commits and files, GitHub for its pull requests, and its
//! agents' notes for what is open beside them. Where one of them gives no answer, it fails: that must never look like nothing.

mod only;
mod temp;

use super::logic::{status_without, How, Judged, Lost, More, Only, Reason, There, Tree, Unknown, Use};
use crate::agents;
use crate::ask::git::At;
use crate::ask::{git, github, herdr, turns, Failed, Result, Why};
use crate::repo::Repo;
use crate::shared::agent::Agent;
use crate::shared::pane::Pane;
use crate::shared::pull::Pull;
use crate::shared::turn::{since, talks, Its, Notes, Talk};
use crate::text::clean;
use crate::time::now;
use sha2::{Digest, Sha256};
use std::collections::{BTreeSet, HashSet};
use std::fs::{self, File};
use std::io::{self, Read};
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

/// Where it's run, as it is at the start.
pub struct Place {
    repo: Repo,
    /// The worktree that it's run in, which is never one of those that it looks at.
    folder: String,
    /// What the repository is called on GitHub.
    name: String,
    /// The default branch.
    pub into: String,
    /// The pane of a topic's lead, if that asks about its own topic, as the user has just told it to.
    pub but: Option<String>,
}

impl Place {
    /// Also gets what the remote has by now.
    pub fn here(but: Option<&str>) -> Result<Self> {
        let repo = Repo::here()?;
        let folder = git::run(&["rev-parse", "--show-toplevel"])?.trim_end_matches('\n').to_owned();
        let name = github::repo()?;
        let into = git::known_default().map_or_else(github::default_branch, Ok)?;
        git::fetch_all()?;
        Ok(Place { repo, folder, name, into, but: but.map(str::to_owned) })
    }

    /// Not in its git folder: the address of the remote can begin at the worktree, as in "../app.git".
    fn git(&self) -> At<'_> {
        At(&self.folder)
    }

    /// The default branch as the remote has it.
    fn into(&self) -> String {
        there(&self.into)
    }

    /// The worktrees of its topics.
    pub fn trees(&self) -> Result<Vec<Tree>> {
        let its = herdr::spaces()?.into_iter().filter(|space| space.is_topic(Some(&self.repo.common)));
        let tree = its.filter_map(|space| {
            let (space_id, path) = (space.id?, space.path?);
            let status = space.status.unwrap_or("none".to_owned());
            Some(Tree { space: space_id, label: clean(&space.label), path, status })
        });
        Ok(tree.filter(|tree| tree.path != self.folder).collect())
    }

    /// Whether its branch can go with it, or why not. It asks for one thing after the other, and stops at the first that is open.
    pub fn judge(&self, tree: &Tree) -> Result<Judged> {
        let at = At(&tree.path);
        let (branch, head) = (at.branch()?, at.head()?);
        let reason = self.reason(tree, branch.as_deref(), &head)?;
        Ok(Judged { branch, reason })
    }

    fn reason(&self, tree: &Tree, branch: Option<&str>, head: &str) -> Result<Reason> {
        if let Some(why) = self.in_use(tree, branch)? {
            return Ok(Reason::InUse(why));
        }
        if !At(&tree.path).uncommitted(false)?.is_empty() {
            return Ok(Reason::Uncommitted);
        }
        let Some(branch) = branch else { return Ok(Reason::Detached) };
        if self.is_on_hold(branch)? {
            return Ok(Reason::Hold);
        }
        if let Some(number) = self.open(branch)? {
            return Ok(Reason::Open(number));
        }
        let (into, pushed) = (self.into(), there(branch));
        if self.git().surely_commit(&pushed)?.is_some() && !self.git().commits_beyond(&[head, &into], &[&pushed])?.is_empty() {
            return Ok(Reason::MoreOnGitHub);
        }
        if self.git().is_surely_in(head, &into)? {
            // All that its log has then is where it began: it's in the default branch only as nothing was committed.
            if self.git().was_at(branch)?.len() <= 1 {
                return Ok(Reason::NothingYet);
            }
            return Ok(Reason::Merged(How::AllIn, self.more(tree, branch, None)?));
        }
        let merged = self.merged(branch)?.into_iter().find(|pull| pull.head == head);
        let Some(number) = merged.and_then(|pull| pull.number) else { return Ok(Reason::NotMerged) };
        Ok(Reason::Merged(How::Pull(number), self.more(tree, branch, Some(number))?))
    }

    /// Why nobody may remove it now, not even the user who drops its work.
    pub fn in_use(&self, tree: &Tree, branch: Option<&str>) -> Result<Option<Use>> {
        let (space, others) = (&tree.space, self.but.is_some());
        let status = match &self.but {
            Some(but) => status_without(&herdr::agents()?, space, but),
            None => &tree.status,
        };
        let why = match status {
            "working" => Some(Use::Working { others }),
            "blocked" => Some(Use::Blocked { others }),
            "unknown" if others => Some(Use::Unknown),
            _ => job(space)?,
        };
        if why.is_some() {
            return Ok(why);
        }
        let Some(branch) = branch else { return Ok(None) };
        Ok(self.first(&["--state", "open", "--base", branch])?.map(Use::Base))
    }

    fn is_on_hold(&self, branch: &str) -> Result<bool> {
        Ok(self.git().surely_mark(branch, "coordHold")?.as_deref() == Some("true"))
    }

    // --- Pull requests ---

    /// The number of its open one.
    fn open(&self, branch: &str) -> Result<Option<i64>> {
        self.first(&["--state", "open", "--head", branch])
    }

    fn first(&self, which: &[&str]) -> Result<Option<i64>> {
        let pulls = github::pulls(&[&["-R", &self.name], which, &["--json", "number"]].concat())?;
        let number = |pull: &Pull| pull.number.ok_or_else(|| Failed::new("gh pr list", Why::Odd));
        pulls.first().map(number).transpose()
    }

    fn merged(&self, branch: &str) -> Result<Vec<Pull>> {
        github::pulls(&["-R", &self.name, "--state", "merged", "--head", branch, "--json", "number,headRefOid"])
    }

    /// Whether one of its merged ones had that commit, or more, as after GitHub's "Update branch".
    fn is_merged(&self, branch: &str, commit: &str) -> Result<bool> {
        let pulls = self.merged(branch)?;
        if pulls.iter().any(|pull| pull.head == commit) {
            return Ok(true);
        }
        for head in pulls.iter().map(|pull| pull.head.as_str()).filter(|head| !head.is_empty()) {
            if !self.git().has_commit(head)? {
                self.git().fetch_commit(head);
            }
            if self.git().has_commit(head)? && self.git().is_surely_in(commit, head)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    // --- What else its lead has open ---

    /// What it has beside its branch, which is all merged, by that pull request if there was one. The first thing that surely keeps the
    /// worktree, or else all that there is: none of it may stand in front of another, as somebody goes by what they read here.
    fn more(&self, tree: &Tree, branch: &str, merged: Option<i64>) -> Result<Vec<More>> {
        let (path, lead) = (&tree.path, tree.lead());
        let here = git::branches()?;
        let (mut had, agents) = turns::in_tree(path, lead, &here.lines().collect())?;
        let known = known(&agents);
        if let Some(file) = unread(&known) {
            return Ok(vec![More::Unread(file)]);
        }
        // Those that it worked on elsewhere, as in a clone, and had reviewed from here.
        had.extend(git::reviewed_for(lead)?);
        had.sort();
        let mut done: HashSet<&str> = HashSet::from([branch, &self.into]);
        // What another topic has checked out in its workspace is that one's.
        let others = self.others(path)?;
        done.extend(others.iter().map(String::as_str));
        let mut unmerged = None;
        for name in &had {
            if !done.insert(name) {
                continue;
            }
            let tips = self.tips(name)?;
            if tips.is_empty() {
                continue;
            }
            if let Some(number) = self.open(name)? {
                return Ok(vec![More::Pull(number, name.clone())]);
            }
            for tip in tips {
                if unmerged.is_none() && !self.is_through(name, &tip)? {
                    unmerged = Some(More::Branch(name.clone()));
                }
            }
        }
        let mut more = self.linked(&known, merged, &done)?;
        more.extend(unmerged);
        more.extend(Some(self.only_there(tree)?).filter(|only| !only.is_empty()).map(More::Only));
        more.extend(self.left(branch, &agents)?);
        Ok(more)
    }

    /// The branches that the other topics are on.
    fn others(&self, path: &str) -> Result<Vec<String>> {
        let mut all = vec![];
        for tree in self.trees()?.iter().filter(|tree| tree.path != path && Path::new(&tree.path).is_dir()) {
            all.extend(At(&tree.path).branch()?);
        }
        Ok(all)
    }

    /// Where a branch is, here and at the remote.
    fn tips(&self, branch: &str) -> Result<BTreeSet<String>> {
        let both = [format!("refs/heads/{branch}"), there(branch)];
        both.iter().filter_map(|name| self.git().surely_commit(name).transpose()).collect()
    }

    /// Whether all of it is in the default branch or in a merged pull request. One that has nothing in common with the default branch,
    /// as for screenshots, is never merged.
    fn is_through(&self, branch: &str, tip: &str) -> Result<bool> {
        let into = self.into();
        Ok(self.git().is_surely_in(tip, &into)? || !self.git().are_related(tip, &into)? || self.is_merged(branch, tip)?)
    }

    /// The open pull requests from other branches than those, which the conversations of these agents are about: Claude Code notes each
    /// that it has worked with, or that was only named. First why that can't be told, or not of all: as nobody can say it later either, the
    /// user has to.
    fn linked(&self, agents: &[(&Its, Notes)], merged: Option<i64>, done: &HashSet<&str>) -> Result<Vec<More>> {
        let mut all = BTreeSet::new();
        for (its, notes) in agents {
            let record = match notes {
                Notes::Some(record) => record,
                Notes::None => continue,
                // It's the lead's. `left` says so, but not to that one itself.
                Notes::Broken if self.but.is_none() => continue,
                Notes::Broken => return Ok(vec![More::Unknown(Unknown::Lead(its.agent.clone(), its.file.clone()))]),
            };
            let Some(talk) = record.session.as_deref().filter(|talk| !talk.is_empty()) else { continue };
            match agents::seen(None).pulls(talk) {
                Ok(pulls) => all.extend(pulls),
                // It has none yet, as a worker's that nobody has told anything.
                Err(_) if record.turn.is_none() && record.user_wrote.is_none() && record.ordered.is_none() => {}
                Err(failed) => return Ok(vec![More::Unknown(Unknown::Asked(failed.to_string()))]),
            }
        }
        let mut found = vec![];
        for (of, number) in all {
            // Or it's this repository, by the name that it had then.
            if of != self.name {
                match github::now_called(&of) {
                    Ok(now) if now.as_ref() == Some(&self.name) => {}
                    Ok(_) => continue,
                    Err(failed) => {
                        found.insert(0, More::Unknown(Unknown::Asked(format!("{of}, {failed}"))));
                        return Ok(found);
                    }
                }
            }
            if Some(number) == merged {
                continue;
            }
            let Some(branch) = github::open_branch(&self.name, number)? else { continue };
            if !done.contains(branch.as_str()) && !self.tips(&branch)?.is_empty() {
                found.push(More::Linked(number, branch));
            }
        }
        Ok(found)
    }

    /// What the user wrote to it, and what it hasn't finished. That isn't asked by a lead of itself: it's working right now.
    fn left(&self, branch: &str, agents: &[Its]) -> Result<Vec<More>> {
        let mut all: Vec<String> = self.talks(branch, agents)?.into_iter().map(|talk| talk.line).collect();
        let lead = agents.iter().find(|its| its.agent == its.lead);
        // If its file can't be read, one line says that.
        if let Some(its) = lead.filter(|its| self.but.is_none() && (all.is_empty() || its.notes != Notes::Broken)) {
            all.extend(its.notes.left_open(&its.file, now()));
        }
        Ok(all.into_iter().map(More::Left).collect())
    }

    /// What the user wrote to its agents that nobody has dealt with yet. If a lead asks for itself, not what they wrote to that one: it
    /// asks as they have just told it to.
    fn talks(&self, branch: &str, agents: &[Its]) -> Result<Vec<Talk>> {
        let since = since(self.git().surely_mark(branch, "coordMergeWhen")?.as_deref());
        let is_open = |talk: &Talk| talk.when > since && (self.but.is_none() || talk.agent != talk.lead);
        Ok(talks(agents, now()).into_iter().filter(is_open).collect())
    }

    /// The same of a topic, as it is now.
    pub fn open_talks(&self, tree: &Tree, branch: &str) -> Result<Vec<Talk>> {
        let (_, agents) = turns::in_tree(&tree.path, tree.lead(), &HashSet::new())?;
        self.talks(branch, &agents)
    }

    // --- Who has seen that ---

    /// Notes that all of it that was written by then is told now, to whoever reads what this says.
    pub fn is_told(&self, branch: &str, by: f64) -> Result<()> {
        self.git().surely_set_mark(branch, "coordTold", Some(&format!("{:.0}", by.floor())))
    }

    /// Those that were written since that was last noted. Of the same second nobody knows.
    pub fn untold(&self, tree: &Tree, branch: &str) -> Result<Vec<Talk>> {
        let told = since(self.git().surely_mark(branch, "coordTold")?.as_deref());
        Ok(self.open_talks(tree, branch)?.into_iter().filter(|talk| talk.when >= told).collect())
    }

    // --- What goes with it ---

    /// All that would be lost without it. `only`: what is nowhere else but in the temporary folders of its sessions.
    pub fn lost(&self, tree: &Tree, branch: &str, only: Vec<Only>) -> Result<Lost> {
        let lines = |text: String| text.lines().map(str::to_owned).collect();
        let at = At(&tree.path);
        let files = lines(at.uncommitted(true)?);
        let ignored = at.others(true)?.iter().map(|name| name.to_string_lossy().into_owned()).collect();
        let pushed = there(branch);
        let mut all = vec!["HEAD"];
        if self.git().surely_commit(&pushed)?.is_some() {
            all.push(&pushed);
        }
        let commits = at.commits_beyond(&[&self.into()], &all)?;
        let talks = self.open_talks(tree, branch)?.into_iter().map(|talk| talk.line).collect();
        Ok(Lost { files, ignored, commits, only, pull: self.open(branch)?, hold: self.is_on_hold(branch)?, talks })
    }

    /// The file of a worker there that can't be read. What the user wrote to that one may be lost then too, and `lost` can't say so.
    pub fn unread(&self, tree: &Tree) -> Result<Option<String>> {
        let (_, agents) = turns::in_tree(&tree.path, tree.lead(), &HashSet::new())?;
        Ok(unread(&known(&agents)))
    }

    /// A short sum of all that `lost` says, which changes with any commit, there or on GitHub, with what is in its files, with a hold,
    /// with its pull request, and with what is only in those folders. Not with what the user writes: their yes to a drop can go to that lead.
    pub fn state(&self, tree: &Tree, branch: &str, only: &[Only]) -> Result<String> {
        let at = At(&tree.path);
        let mut sum = Sum(Sha256::new());
        sum.add(at.head()?.as_bytes());
        sum.add(at.uncommitted(true)?.as_bytes());
        sum.add(&at.changes()?);
        for is_ignored in [false, true] {
            for name in at.others(is_ignored)? {
                sum.add(name.as_os_str().as_bytes());
                // A folder that is ignored as a whole is a build, or packages.
                if !(is_ignored && name.as_os_str().as_bytes().ends_with(b"/")) {
                    let file = Path::new(&tree.path).join(&name);
                    sum.file(&file).map_err(|error| Failed::new(name.to_string_lossy(), Why::Broken(error.to_string())))?;
                }
            }
        }
        sum.add(self.git().surely_commit(&there(branch))?.unwrap_or_default().as_bytes());
        sum.add(format!("{:?} {}", self.open(branch)?, self.is_on_hold(branch)?).as_bytes());
        only.iter().for_each(|one| sum.add(one.key().as_bytes()));
        Ok(sum.short())
    }

    /// The ignored files that only this worktree has. Not folders, as those are builds and packages, nor a file that is the same in the
    /// main checkout, like a .env from the setup.
    pub fn own_ignored(&self, tree: &Tree) -> Result<Vec<String>> {
        let all = At(&tree.path).others(true)?;
        let own = all.iter().filter(|name| {
            let is_own = || !is_same(&Path::new(&tree.path).join(name), &Path::new(self.repo.checkout()).join(name));
            let name = name.as_os_str().as_bytes();
            !name.ends_with(b"/") && !name.ends_with(b".DS_Store") && is_own()
        });
        Ok(own.map(|name| name.to_string_lossy().into_owned()).collect())
    }

    // --- Its branches ---

    /// The commit that it's at, and the one that its branch has at the remote, as far as is known here.
    pub fn commits(&self, tree: &Tree) -> Result<(String, Option<String>)> {
        let at = At(&tree.path);
        let pushed = at.branch()?.map(|branch| self.git().surely_commit(&there(&branch)));
        Ok((at.head()?, pushed.transpose()?.flatten()))
    }

    /// Deletes a branch here, but only if it's still at the commit that was looked at. Whether it did.
    pub fn delete(&self, branch: &str, commit: &str) -> bool {
        self.git().commit(&format!("refs/heads/{branch}")).as_deref() == Some(commit) && self.git().delete(branch).is_ok()
    }

    /// The same at the remote. If that can't be asked, it says nothing of it.
    pub fn delete_there(&self, branch: &str, commit: Option<&str>) -> There {
        let Ok(Some(_)) = self.git().at_remote(branch) else { return There::Not };
        if commit.is_some_and(|commit| self.git().delete_at_remote(branch, commit).is_ok()) {
            return There::Deleted;
        }
        let now = self.git().at_remote(branch).ok().flatten();
        if commit.is_some() && now.as_deref() == commit {
            There::Kept
        } else {
            There::Newer
        }
    }
}

/// What is written down of each, read once for all that is asked of it: a file can break at any moment.
fn known(agents: &[Its]) -> Vec<(&Its, Notes)> {
    agents.iter().map(|its| (its, turns::last_known(Path::new(&its.file)))).collect()
}

/// The file of a worker that can't be read.
fn unread(known: &[(&Its, Notes)]) -> Option<String> {
    let its = known.iter().find(|(its, notes)| its.agent != its.lead && matches!(notes, Notes::Broken));
    its.map(|(its, _)| its.file.clone())
}

/// The one that a worktree is on, if that can be told.
pub fn branch(tree: &Tree) -> Option<String> {
    At(&tree.path).branch().ok().flatten()
}

/// A branch as the remote has it.
fn there(branch: &str) -> String {
    format!("refs/remotes/origin/{branch}")
}

/// Whether one of its panes shows an agent with a background job, or nobody can tell. An agent always shows something, unlike a shell.
fn job(space: &str) -> Result<Option<Use>> {
    let mut dark = None;
    for Pane { id, agent, .. } in herdr::panes(space)? {
        match herdr::screen(&id) {
            Ok(screen) if agents::seen(agent.as_deref()).shows_job(&screen) => return Ok(Some(Use::Job)),
            Ok(screen) if agent.is_none() || !screen.trim().is_empty() => {}
            _ => dark = dark.or(Some(Use::Dark(id))),
        }
    }
    Ok(dark)
}

/// The agents in all worktrees, right now.
pub fn agents() -> Result<Vec<Agent>> {
    herdr::agents()
}

/// Both can be read, and have the same in them.
fn is_same(one: &Path, other: &Path) -> bool {
    let same = || -> io::Result<bool> {
        let (mut one, mut other) = (File::open(one)?, File::open(other)?);
        let (about, others) = (one.metadata()?, other.metadata()?);
        if !about.is_file() || !others.is_file() || about.len() != others.len() {
            return Ok(false);
        }
        let (mut part, mut others) = ([0; 65_536], [0; 65_536]);
        loop {
            let length = one.read(&mut part)?;
            if length == 0 {
                return Ok(other.read(&mut others)? == 0);
            }
            if other.read_exact(&mut others[..length]).is_err() || part[..length] != others[..length] {
                return Ok(false);
            }
        }
    };
    same().unwrap_or(false)
}

/// A sum of several things, each told from the next.
struct Sum(Sha256);

impl Sum {
    fn short(self) -> String {
        self.0.finalize().iter().take(6).map(|byte| format!("{byte:02x}")).collect()
    }

    fn add(&mut self, bytes: &[u8]) {
        self.0.update((bytes.len() as u64).to_le_bytes());
        self.0.update(bytes);
    }

    /// What is in a file, where a link leads, and all that is in a folder, as in another repository there.
    fn file(&mut self, path: &Path) -> io::Result<()> {
        let kind = fs::symlink_metadata(path)?.file_type();
        if kind.is_symlink() {
            self.add(fs::read_link(path)?.as_os_str().as_bytes());
        } else if kind.is_file() {
            let mut one = Sha256::new();
            io::copy(&mut File::open(path)?, &mut one)?;
            self.add(&one.finalize());
        } else if kind.is_dir() {
            let mut names = fs::read_dir(path)?.map(|one| Ok(one?.file_name())).collect::<io::Result<Vec<_>>>()?;
            names.sort();
            for name in names {
                self.add(name.as_bytes());
                self.file(&path.join(&name))?;
            }
        }
        // Anything else, such as a pipe, has nothing in it, and reading it could take for ever.
        Ok(())
    }
}
