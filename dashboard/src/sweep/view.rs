//! What sweep.sh says.

use super::logic::{Cleared, Did, How, Judged, Lost, More, Only, Reason, Stays, Strange, There, Tree, Unknown, Use, Verdict};
use crate::text::clean;

pub const USAGE: &str =
    "usage: sweep.sh [--remove <topic>... | --remove-done | --check <topic> [--but <pane>] | --drop <topic> <state>]";

/// So many files that are in no folder of their own are named, so many lines of what git ignores, and so many of anything else.
const NAMED: usize = 10;
const IGNORED: usize = 40;
const LINES: usize = 20;

fn verdict(verdict: Verdict) -> &'static str {
    match verdict {
        Verdict::Done => "done",
        Verdict::Read => "read",
        Verdict::Keep => "keep",
        Verdict::Ask => "ask",
    }
}

/// `into`: the default branch.
pub fn reason(reason: &Reason, into: &str) -> String {
    match reason {
        Reason::InUse(why) => in_use(why),
        Reason::Uncommitted => "uncommitted files".to_owned(),
        Reason::Hold => "on hold".to_owned(),
        Reason::Open(number) => format!("pull request #{number} is open"),
        Reason::Detached => "detached HEAD: look at it yourself".to_owned(),
        Reason::NothingYet => "nothing committed yet".to_owned(),
        Reason::MoreOnGitHub => format!("commits on GitHub that are neither here nor in {into}"),
        Reason::NotMerged => "commits in no merged pull request".to_owned(),
        Reason::Merged(how, more) => {
            let how = match how {
                How::AllIn => format!("all in {into}"),
                How::Pull(number) => format!("pull request #{number} is merged"),
            };
            match &more[..] {
                [] => how,
                [more @ (More::Unread(_) | More::Pull(..))] => open(more),
                more => format!("{how}, but {}", all_of(more.iter().map(open))),
            }
        }
    }
}

fn all_of(what: impl Iterator<Item = String>) -> String {
    what.collect::<Vec<_>>().join(". Also, ")
}

fn in_use(why: &Use) -> String {
    let who = |others: bool| if others { "another agent in it" } else { "its lead or a worker" };
    match why {
        Use::Working { others } => format!("{} is working", who(*others)),
        Use::Blocked { others } => format!("{} is blocked: it waits on an answer", who(*others)),
        Use::Unknown => "herdr can't tell what another agent in it is doing".to_owned(),
        Use::Job => "its lead or a worker has a background job running".to_owned(),
        Use::Dark(pane) => format!(
            "nobody can tell whether its lead or a worker has a background job running, as the pane {pane} shows nothing or can't be \
             read. Look at it, and close it if nothing runs there"
        ),
        Use::Base(number) => format!("pull request #{number} is based on it"),
    }
}

fn unread(file: &str) -> String {
    format!(
        "nobody knows whether the user wrote to a worker, nor which pull requests it has open, as its file is missing or can't be read. Once both are \
         settled, delete that and its marks: {file}*"
    )
}

fn open(more: &More) -> String {
    match more {
        More::Unread(file) => unread(file),
        More::Pull(number, branch) => format!("its lead has pull request #{number} open too, from {branch}"),
        More::Branch(branch) => format!("its lead has {branch} too, with commits in no merged pull request"),
        More::Linked(number, branch) => {
            format!("pull request #{number} from {branch} is open, which its lead or a worker has worked with, or only named")
        }
        More::Unknown(why) => {
            let why = match why {
                Unknown::Lead(lead, file) => {
                    format!("what the hook of {lead} had to write down is missing or can't be read: {file}")
                }
                Unknown::Asked(why) => why.clone(),
            };
            format!("nobody can tell whether its lead has another pull request open: {why}")
        }
        More::Only(all) => only(all),
        More::Left(why) => why.clone(),
    }
}

/// The first of them. All are in what --check says.
fn only(all: &[Only]) -> String {
    let first = all.first().map(Only::line).unwrap_or_default();
    let more = if all.len() > 1 { format!(", and {} more", all.len() - 1) } else { String::new() };
    format!("this is only in a temporary folder of its sessions: {}{more}", clean(&first))
}

/// "keep  w1     feat-x        feat/x         on hold". None: git, herdr or GitHub gave no answer.
pub fn line(tree: &Tree, judged: Option<&Judged>, into: &str) -> String {
    let (found, branch, why) = judged.map_or((Verdict::Keep, "?", "can't tell what's open in it".to_owned()), |judged| {
        (judged.reason.verdict(), judged.branch.as_deref().unwrap_or("(detached)"), reason(&judged.reason, into))
    });
    format!("{:<5} {:<6} {:<36} {:<40} {why}", verdict(found), tree.space, tree.label, branch)
}

pub fn no_topic(name: &str) -> String {
    format!("{name}: not a topic's worktree of this repo, left alone")
}

// --- --check ---

pub fn is_done(tree: &Tree, reason: &str, own: &[String]) -> String {
    let own = if own.is_empty() { String::new() } else { format!(", with ignored files that only it has: {}", named(own)) };
    format!("{}: done ({reason}){own}", tree.label)
}

pub fn isnt_done(tree: &Tree, reason: &str) -> String {
    format!("{}: not finished ({reason})", tree.label)
}

pub fn unknown(tree: &Tree) -> String {
    format!("{}: can't tell what's open in it, so it stays", tree.label)
}

pub const NEVER: &str = "it can't be dropped while that is so";

/// `file`: the one of a worker, if that is why. `reason`: what was said already.
pub fn cant_drop(file: Option<&str>, reason: &str) -> String {
    match file.map(unread) {
        None => "can't tell all that would be lost, so it can't be dropped".to_owned(),
        Some(why) if why == reason => "it can't be dropped before that".to_owned(),
        Some(why) => format!("it can't be dropped yet: {why}"),
    }
}

pub fn would_lose(lost: &Lost, into: &str, state: &str) -> String {
    let lines = |what: &str, all: &[String], limit: usize| {
        let some = all.iter().take(limit).map(|line| format!("\n  {}", clean(line))).collect::<String>();
        (!all.is_empty()).then(|| format!("{what}, {}:{some}", all.len()))
    };
    // The files first: they matter more than a build folder.
    let (folders, mut ignored): (Vec<String>, Vec<String>) = lost.ignored.iter().cloned().partition(|name| name.ends_with('/'));
    ignored.extend(folders);
    let all = [
        lines("uncommitted files", &lost.files, LINES),
        lines("files and folders that git ignores", &ignored, IGNORED),
        lines(&format!("commits that are not in {into}"), &lost.commits, LINES),
        lines(
            "commits and changed files that are only in the temporary folders of its sessions",
            &lost.only.iter().map(Only::line).collect::<Vec<_>>(),
            LINES,
        ),
        lost.pull.map(|number| format!("pull request #{number}: GitHub closes it, as its branch goes")),
        lost.hold.then(|| "it's on hold: the user is talking with its lead, or wants it kept".to_owned()),
        (!lost.talks.is_empty()).then(|| lost.talks.iter().map(|line| clean(line)).collect::<Vec<_>>().join("\n")),
    ];
    let all: Vec<String> = all.into_iter().flatten().collect();
    let all = if all.is_empty() { "nothing".to_owned() } else { all.join("\n") };
    format!("dropping it would lose:\n{all}\nstate: {state}")
}

fn named(files: &[String]) -> String {
    let more = files.len().saturating_sub(NAMED);
    let some = files.iter().take(NAMED).map(|name| clean(name)).collect::<Vec<_>>().join(", ");
    if more > 0 {
        format!("{some} and {more} more")
    } else {
        some
    }
}

// --- --remove and --drop ---

pub fn did(tree: &Tree, did: &Did, into: &str) -> String {
    let what = match did {
        Did::Removed { here, there, own, talks, strange } => {
            let here = if *here { ", local branch deleted" } else { "" };
            let there = match there {
                There::Not => "",
                There::Deleted => ", remote branch deleted",
                There::Kept => ", remote branch kept: it couldn't be deleted",
                There::Newer => ", remote branch kept: it got new commits meanwhile",
            };
            let own = if own.is_empty() { String::new() } else { format!(", ignored files that only it had: {}", named(own)) };
            let talks = if talks.is_empty() {
                String::new()
            } else {
                let talks = all_of(talks.iter().map(|line| clean(line)));
                format!("\n{} {}: this went with it, and nobody had dealt with it: {talks}", tree.space, tree.label)
            };
            let strange = strange.iter().map(|(folder, why)| {
                let why = match why {
                    Strange::Unknown => {
                        "stays: a session had it that began there, and no agent of Heel's is known to have had that one"
                    }
                    Strange::Elsewhere => "doesn't go with it: its session began elsewhere",
                    Strange::Unread => {
                        "can have a temporary folder, which stays: the line of this conversation that names it can't be read"
                    }
                };
                format!("\n{} {}: {} {why}", tree.space, tree.label, clean(folder))
            });
            format!("removed{here}{there}{own}{talks}{}", strange.collect::<String>())
        }
        Did::Left(judged) => format!("{} ({}), left alone", verdict(judged.reason.verdict()), reason(&judged.reason, into)),
        Did::New(talks) => {
            let talks = all_of(talks.iter().map(|line| clean(line)));
            format!("read ({talks}), left alone, as that came after the last look at it. Once it's settled, it can go")
        }
        Did::Busy => "keep (an agent in it is working or blocked), left alone".to_owned(),
        Did::Turned => "its lead had another turn meanwhile, left alone".to_owned(),
        Did::Changed => "it has changed since the user saw what would be lost, left alone".to_owned(),
        Did::CantDrop(file) => {
            let why = file.as_deref().map_or("can't tell all that would be lost".to_owned(), unread);
            format!("it can't be dropped ({why}), left alone")
        }
        Did::CantRead => "can't read its commits, left alone".to_owned(),
        Did::CantTell => "can't tell what's open in it, left alone".to_owned(),
    };
    format!("{} {}: {what}", tree.space, tree.label)
}

// --- The temporary folders of its sessions ---

/// `all`: whether none of them stays.
pub fn freed(label: &str, bytes: u64, all: bool) -> String {
    let which = if all { "the" } else { "some of the" };
    format!("{label}: {which} temporary folders of its sessions are deleted, which freed {}", size(bytes))
}

/// A line for each that stays.
pub fn stay(label: &str, cleared: &Cleared) -> Vec<String> {
    let why = |why: &Stays| match why {
        Stays::Runs => "its session still runs".to_owned(),
        Stays::Open => "a process uses it".to_owned(),
        Stays::Written => "something was written there just now".to_owned(),
        Stays::Needed(other) => format!("{} can have something from it, and stays", clean(other)),
        Stays::Only(all) => only(all),
        Stays::Unsure(why) => clean(why),
    };
    cleared.stays.iter().map(|(folder, its)| format!("{label}: {} stays: {}", clean(folder), why(its))).collect()
}

/// As people count them: 3.2 GB, 640 MB.
fn size(bytes: u64) -> String {
    match bytes as f64 {
        bytes if bytes >= 999.5e6 => format!("{:.1} GB", bytes / 1e9),
        bytes if bytes >= 999.5e3 => format!("{:.0} MB", bytes / 1e6),
        bytes => format!("{:.0} kB", bytes / 1e3),
    }
}
