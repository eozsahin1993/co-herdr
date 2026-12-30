//! What is asked for a review, and what it leaves: its file, the label of the lead's pane, and what git keeps with the branch.

use super::logic::{begins, lead_pane, replaces, worktree_of, Told};
use crate::ask::git::{self, At};
use crate::ask::lock::locked;
use crate::ask::{github, herdr, processes, reviews, set, turns, Result};
use crate::shared::review::{Kind, Review, Verdict};
use crate::time::now;
use memchr::memmem;
use std::fs::File;
use std::io::{self, BufRead, BufReader};
use std::os::fd::{AsFd, BorrowedFd};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

/// The branch that is checked out here, None if there is none.
pub fn branch_here() -> Result<Option<String>> {
    let branch = git::run(&["branch", "--show-current"])?;
    Ok(Some(branch.trim_end().to_owned()).filter(|branch| !branch.is_empty()))
}

/// The branch, and what it's compared with.
pub struct Change {
    /// The repository's git folder.
    pub repo: String,
    /// Its last commit here, and as pushed.
    pub here: Option<String>,
    pub pushed: Option<String>,
    /// The branch that it goes into, and that one's commit.
    pub into: String,
    pub base: Option<String>,
    /// Where it's checked out.
    pub tree: Option<String>,
}

/// Gets what the remote has by now, and looks.
pub fn look(branch: &str) -> Result<Change> {
    let repo = String::from_utf8_lossy(&git::common()?).into_owned();
    let git = At(&repo);
    let local = |name: &str| git.commit(&format!("refs/heads/{name}"));
    let remote = |name: &str| git.commit(&format!("refs/remotes/origin/{name}"));
    let default = git::default_branch();
    // One of a stack goes into the one below it.
    let below = github::base_of(branch);
    let here = local(branch);
    if git.run(&["remote", "get-url", "origin"]).is_ok() {
        for name in [Some(default.as_str()), below.as_deref(), Some(branch)].into_iter().flatten() {
            git::fetch_one(name);
        }
    }
    let into = below.filter(|below| remote(below).is_some()).unwrap_or(default);
    let tree = git::worktrees().ok().and_then(|list| worktree_of(&list, branch).map(str::to_owned));
    Ok(Change { here, pushed: remote(branch), base: remote(&into).or_else(|| local(&into)), into, tree, repo })
}

/// Whose lead has it reviewed, if the branch isn't checked out there. The lead has its file in its own worktree, wherever it has gone
/// to work: its reviewer and its workers know that too. That is where sweep.sh looks, not in a clone.
pub fn note_lead(branch: &str, tree: Option<&str>) {
    let leads = set("TURN_FILE").and_then(|file| turns::tree_of(Path::new(&file)));
    let here = || Some(PathBuf::from(git::run(&["rev-parse", "--show-toplevel"]).ok()?.trim_end_matches('\n')));
    let Some(leads) = leads.or_else(here).filter(|leads| Some(leads.as_path()) != tree.map(Path::new)) else { return };
    if let Some(name) = leads.file_name() {
        let _ = At(&leads.to_string_lossy()).surely_set_mark(branch, "coordLead", Some(&name.to_string_lossy()));
    }
}

/// The pane of the lead whose branch that is.
pub fn pane_of(branch: &str, tree: Option<&str>) -> Option<String> {
    lead_pane(&herdr::agents().unwrap_or_default(), branch, tree)
}

/// Whether what this prints goes elsewhere than what it says of errors: into a file, or to another command. Claude Code has both in
/// one file, so then a reviewer doesn't see it.
pub fn goes_elsewhere() -> bool {
    let place = |end: BorrowedFd| {
        let info = File::from(end.try_clone_to_owned().ok()?).metadata().ok()?;
        Some((info.dev(), info.ino()))
    };
    place(io::stdout().as_fd()) != place(io::stderr().as_fd())
}

/// Now, in milliseconds since 1970.
pub fn clock() -> f64 {
    (now() * 1000.0).floor()
}

/// Writes down that it runs, and labels the lead's pane for the report. Its id, and whether it has the label.
pub fn begin(
    kind: &Kind,
    branch: &str,
    commit: &str,
    repo: String,
    pane: Option<String>,
    label: impl Fn(i64) -> String,
) -> Result<(String, bool)> {
    reviews::clear();
    let agent = processes::agent();
    let review = Review {
        kind: Some(kind.clone()),
        repo: Some(repo),
        branch: Some(branch.to_owned()),
        commit: Some(commit.to_owned()),
        pane: Some(pane.unwrap_or_default()),
        by: Some(herdr::pane().unwrap_or_default()),
        at: Some(clock()),
        ..Review::default()
    };
    let id = reviews::begin(agent, &review)?;
    let pane = labelled(&review);
    let shows = pane.zip(agent).is_some_and(|(pane, agent)| herdr::label(pane, &label_of(&id), &label(agent)).is_ok());
    Ok((id, shows))
}

fn label_of(id: &str) -> String {
    format!("review_{id}")
}

fn labelled(review: &Review) -> Option<&str> {
    review.pane.as_deref().filter(|pane| !pane.is_empty())
}

pub fn unlabel(id: &str, review: &Review) {
    if let Some(pane) = labelled(review) {
        let _ = herdr::drop_label(pane, &label_of(id)); // herdr drops it by itself later, and the report believes it only while its process runs
    }
}

/// Whether what is in that folder isn't all committed.
pub fn has_more(tree: &str) -> bool {
    At(tree).run(&["status", "--porcelain"]).is_ok_and(|status| !status.is_empty())
}

/// What of a final check counted last, and since when: see `Told`.
const LAST: &str = "coordVerdict";

/// Has git keep what that review says now, or what it said before if git couldn't take that, unless another one counts in its place. Then
/// its file is put away. One at a time, as git can take several seconds: an ok that was looked at before a no came must not be written after it.
pub fn settle(id: &str, now: Option<&Review>) -> Result<()> {
    let waits = || reviews::read(id).filter(|review| review.said.is_some());
    locked("review", || {
        let (mut next, mut again) = (now.cloned().or_else(waits), now.is_none());
        while let Some(review) = next {
            // Where the repository is gone, nothing can be merged, and git would never take it.
            let others = others(&review);
            if !At(review.repo()).is_gone() && !is_outdone(&review, &others, again)? {
                keep(&review)?;
                if review.said == Some(Verdict::Ok) {
                    reviews::alone(|| others.iter().for_each(|(id, no)| ends_no(id, no)))?;
                }
            }
            // Its reviewer can say something else meanwhile, and that waits in the same file.
            next = reviews::alone(|| {
                let now = reviews::read(id)?;
                let is_same = (&now.said, now.said_at) == (&review.said, review.said_at);
                if is_same {
                    reviews::put_away(id, &now);
                }
                (!is_same).then_some(now)
            })?;
            again = true;
        }
        Ok(())
    })?
}

/// Whether there is a verdict for that commit, whoever gave it: git has it, or it waits for that.
pub fn has_verdict(review: &Review) -> bool {
    let marks: &[&str] = if review.kind == Some(Kind::Check) { &["coordChecked", "coordSentBack"] } else { &["coordReviewed"] };
    let (repo, branch) = (At(review.repo()), review.branch.as_deref().unwrap_or_default());
    let waits = |id: &String| reviews::read(id).is_some_and(|other| other.said.is_some() && other.is_like(review));
    review.commit.is_some() && marks.iter().any(|name| repo.mark(branch, name) == review.commit)
        || reviews::all().iter().any(waits)
}

/// The final checks of the same commit that wait for git too. Its own is among them, with what its reviewer has said by now.
fn others(review: &Review) -> Vec<(String, Review)> {
    let all = reviews::all().into_iter().filter_map(|id| reviews::read(&id).map(|one| (id, one)));
    all.filter(|(_, one)| one.is_like(review) && Told::of(one).is_some()).collect()
}

/// A no that waited is over with an ok that counts over it, once git has that. One that has just come stays.
fn ends_no(id: &str, no: &Review) {
    let is_same = |now: &Review| (&now.said, now.said_at) == (&no.said, no.said_at);
    if let Some(now) = reviews::read(id).filter(|now| no.said == Some(Verdict::Fix) && is_same(now)) {
        reviews::put_away(id, &now);
    }
}

/// Whether another final check of the same commit counts in its place: one that waits for git too, or the one that git has. A no that
/// waits is never outdone by what git has, whatever that says of its time: an ok that came after it would have ended it.
fn is_outdone(review: &Review, others: &[(String, Review)], again: bool) -> Result<bool> {
    if !again && review.said == Some(Verdict::Fix) {
        return Ok(false); // whatever the others say of their time
    }
    let now = clock();
    let of = |review: &Review| Told::of(review).map(|told| told.known_at(now));
    let (told, within) = if again { (of(review), 1000.0) } else { (Told::given(review).map(|told| told.known_at(now)), 1.0) };
    let Some(told) = told else { return Ok(false) };
    let waiting = others.iter().filter_map(|(_, other)| of(other));
    // A no of which nobody knows the time was there before one that is given now, or no ok would ever count again.
    let has = if told.said == Verdict::Ok { kept(review)? } else { None };
    let has = has.map(|has| has.known_at(now)).filter(|has| again || has.since.is_some());
    Ok(waiting.chain(has).any(|other| told.is_outdone_by(&other, within)))
}

/// The oks for the same commit that git couldn't take yet are over with a no: they were there before it, whatever they say of their time.
/// To be called under `reviews::alone`.
pub fn end_oks(no: &Review) {
    let all = reviews::all().into_iter().filter_map(|id| reviews::read(&id).map(|one| (id, one)));
    all.filter(|(_, one)| one.said == Some(Verdict::Ok) && one.is_like(no)).for_each(|(id, one)| reviews::put_away(&id, &one));
}

/// The verdict that git has of its commit.
fn kept(review: &Review) -> Result<Option<Told>> {
    let (Some(repo), Some(branch), Some(commit)) = (&review.repo, &review.branch, &review.commit) else { return Ok(None) };
    let mark = |name| At(repo).surely_mark(branch, name);
    let has = |name| mark(name).map(|has| has.as_ref() == Some(commit));
    let said = match (has("coordSentBack")?, has("coordChecked")?) {
        (true, _) => Verdict::Fix,
        (_, true) => Verdict::Ok,
        _ => return Ok(None),
    };
    Ok(Some(Told::kept(said, commit, mark(LAST)?.as_deref())))
}

/// Has git keep which commit was reviewed, checked or sent back. A branch that is gone, here and on GitHub, leaves nothing behind.
fn keep(review: &Review) -> Result<()> {
    let (Some(kind), Some(repo), Some(branch), Some(commit)) = (&review.kind, &review.repo, &review.branch, &review.commit)
    else {
        return Ok(());
    };
    let git = At(repo);
    if !git.has_commit(commit)? {
        return Ok(());
    }
    // The branch as this kind of review reads it: as it is here, or as pushed. The other one can be ahead, or set back.
    let mut refs = ["refs/heads", "refs/remotes/origin"].map(|place| format!("{place}/{branch}"));
    if *kind != Kind::Diff {
        refs.reverse();
    }
    let tip = refs.iter().find_map(|name| git.commit(name));
    let on_branch = |commit: &str| tip.as_deref().is_some_and(|tip| git.is_in(commit, tip));
    let keep = |name| {
        let has = git.surely_mark(branch, name)?;
        if !replaces(commit, has.as_deref(), on_branch, |older, newer| git.is_in(older, newer)) {
            return Ok(());
        }
        git.surely_set_mark(branch, name, Some(commit))
    };
    let drop = |name| match git.surely_mark(branch, name)? {
        Some(has) if has == *commit => git.surely_set_mark(branch, name, None),
        _ => Ok(()),
    };
    match (kind, &review.said) {
        (Kind::Diff, _) => return keep("coordReviewed"),
        (Kind::Check, Some(Verdict::Ok)) => keep("coordChecked").and_then(|()| drop("coordSentBack"))?,
        // It can end in between: then the ok is gone, and never the no.
        (Kind::Check, Some(Verdict::Fix)) => drop("coordChecked").and_then(|()| keep("coordSentBack"))?,
        _ => return Ok(()),
    }
    // Last: as long as it isn't there, the marks count as a verdict of which nobody knows the time.
    let last = Told::of(review).map(|told| told.line(commit));
    git.surely_set_mark(branch, LAST, last.as_deref())
}

/// Those that the Claude Code has done which runs this.
pub fn open() -> Vec<(String, Review)> {
    let ids = processes::claude().map(reviews::of).unwrap_or_default();
    ids.into_iter().filter_map(|id| reviews::read(&id).map(|review| (id, review))).collect()
}

/// Whether that transcript is one of its reviewer, or of whoever else has read the change with it.
pub fn is_in(id: &str, transcript: &str) -> bool {
    let (mut line, begins) = (vec![], begins(id));
    let begins = memmem::Finder::new(&begins);
    let Ok(mut lines) = File::open(transcript).map(BufReader::new) else { return false };
    // It can have hundreds of megabytes, but not in one line.
    while lines.read_until(b'\n', &mut line).is_ok_and(|length| length > 0) {
        if begins.find(&line).is_some() {
            return true;
        }
        line.clear();
    }
    false
}
