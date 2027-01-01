//! The folders for temporary files that a topic's sessions leave behind, such as copies of the repository that they tried something in, each
//! with its build. Once the worktree is gone nothing says whose they are, so that is written down before, and stays until they are gone too.
//!
//! Only what surely belongs to those sessions goes, by the agent's own record of them, and nothing that is still in use or has something
//! that is nowhere else. In any doubt it stays, and somebody is told.

use super::only::{let_in, shown, why, Elsewhere, Found, Told};
use super::{known, there, Place};
use crate::agents;
use crate::ask::git::At;
use crate::ask::lock::locked;
use crate::ask::{pause, processes, turns, Failed, Result, Why};
use crate::shared::kept::One;
use crate::shared::turn::{Its, Notes, Record};
use crate::sweep::logic::{Cleared, Left, Only, Stays, Strange, Tree};
use crate::system::{is_nothing, save};
use crate::time::now;
use std::collections::{HashMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::time::Duration;
use std::{fs, io, mem};

/// How many seconds its sessions may take to end, once their panes are closed.
const ENDS: f64 = 20.0;

impl Place {
    /// What is nowhere else but in the temporary folders of its sessions. Not what can't be told: with that in it, a folder stays anyway.
    pub fn only_there(&self, tree: &Tree) -> Result<Vec<Only>> {
        let trees = trees(tree);
        let all = folders(&talks(&agents_in(tree)?), &trees);
        let commits = self.commits_of(tree, At(&tree.path).branch()?.as_deref())?;
        let elsewhere = Elsewhere { project: &self.repo.common, trees: &trees, commits: &commits, all: &all };
        Ok(all.iter().flat_map(|folder| elsewhere.only_in(folder).only).collect())
    }

    /// What to keep in mind of it: whose folders go with it, and that the user agreed to lose this. Also says which ones don't, and why.
    /// `waiting`: those that are gone, and whose folders aren't yet: the worktree of one can have been in the same place.
    pub fn goes_with(
        &self,
        tree: &Tree,
        branch: &str,
        agreed: &[Only],
        waiting: &[Left],
    ) -> Result<(Left, Vec<(String, Strange)>)> {
        let (trees, agents) = (trees(tree), agents_in(tree)?);
        let talks = talks(&agents);
        let its = folders(&talks, &trees);
        let known: Vec<String> = talks.iter().chain(waiting.iter().flat_map(|left| &left.talks)).cloned().collect();
        let agent = agents::seen(None);
        let unknown = folders(&unknown(&known, &trees), &trees).into_iter().map(|folder| (folder, Strange::Unknown));
        // Wherever they began.
        let all = talks.iter().flat_map(|talk| agent.temp_folders(talk, Path::new("/"))).map(|one| (one, Strange::Elsewhere));
        let mut strange: Vec<_> = unknown.chain(all).filter(|(folder, _)| !its.contains(folder)).collect();
        strange.dedup_by(|one, other| one.0 == other.0);
        let mut strange: Vec<_> = strange.into_iter().map(|(folder, why)| (shown(&folder), why)).collect();
        strange.extend(talks.iter().filter(|talk| agent.temp_unread(talk)).map(|talk| (talk.clone(), Strange::Unread)));
        let left = Left {
            id: Some(format!("{} {:.3}", tree.space, now())),
            repo: Some(self.repo.common.clone()),
            label: Some(tree.label.clone()),
            commits: self.commits_of(tree, Some(branch))?,
            agreed: agreed.iter().map(Only::key).collect(),
            talks,
            folders: its.iter().map(|folder| shown(folder)).collect(),
            processes: processes_of(&agents),
            trees,
            ..Left::default()
        };
        Ok((left, strange))
    }

    /// The one that its worktree is at, and then all that this or its branch, also the one at the remote, has been at: once they are gone
    /// nothing in the project leads to them.
    fn commits_of(&self, tree: &Tree, branch: Option<&str>) -> Result<Vec<String>> {
        let at = At(&tree.path);
        let branch =
            branch.map(|branch| [format!("refs/heads/{branch}"), there(branch)]).into_iter().flatten().collect::<Vec<_>>();
        let (head, pushed) = self.commits(tree)?;
        let names: Vec<&str> = ["HEAD"].into_iter().chain(branch.iter().map(String::as_str)).collect();
        Ok([head].into_iter().chain(pushed).chain(at.were_at(&names)?).collect())
    }

    /// Writes that down, as it is now. Without any conversation there is nothing to know.
    pub fn keep(&self, left: &Left) -> Result<()> {
        change(|all| {
            let (before, others): (Vec<_>, _) = mem::take(all).into_iter().partition(|one| one.id == left.id);
            *all = others;
            let mut left = left.clone();
            // Another sweep can be at one of them right now.
            let going = before.into_iter().flat_map(|one| one.going).filter(|aside| Path::new(aside).exists());
            left.going.extend(going);
            left.going.sort();
            left.going.dedup();
            if !left.talks.is_empty() || !left.going.is_empty() {
                all.push(left);
            }
        })
    }

    /// The topics of this repository that are gone, and whose folders weren't all free yet.
    pub fn left_over(&self) -> Result<Vec<Left>> {
        let is_ours = |left: &Left| left.repo.as_ref() == Some(&self.repo.common);
        // It couldn't be removed, so it's still there with all that it has.
        let stayed = |left: &Left| left.gone.is_none() && left.trees.iter().any(|tree| Path::new(tree).exists());
        let mut ours = vec![];
        if file().exists() {
            change(|all| {
                all.retain(|left| !(is_ours(left) && stayed(left)));
                ours = all.iter().filter(|left| is_ours(left)).cloned().collect();
            })?;
        }
        Ok(ours)
    }

    /// Deletes those of its folders that may go by now.
    pub fn clear(&self, left: &mut Left) -> Cleared {
        // A conversation can go on in another topic.
        let others = talks(&turns::all_there(Path::new(&self.repo.common)));
        let go_on: Vec<String> = left.talks.iter().filter(|talk| others.contains(talk)).cloned().collect();
        let known = [&left.talks[..], &others].concat();
        let (go_on, unknown) = (folders(&go_on, &left.trees), folders(&unknown(&known, &left.trees), &left.trees));
        let all = folders(&left.talks, &left.trees);
        let (trees, commits) = (left.trees.clone(), left.commits.clone());
        let gone = left.folders.iter().map(PathBuf::from).filter(|folder| !folder.exists());
        let with_gone: Vec<PathBuf> = all.iter().cloned().chain(gone).collect();
        let elsewhere = Elsewhere { project: &self.repo.common, trees: &trees, commits: &commits, all: &with_gone };

        let mut cleared = Cleared::default();
        for aside in mem::take(&mut left.going).into_iter().filter(|aside| aside.contains(ASIDE) && Path::new(aside).exists()) {
            let size = Used::now().leaves(Path::new(&aside)).and_then(|()| size(Path::new(&aside)).map_err(Stays::Unsure));
            match size.and_then(|size| delete_aside(Path::new(&aside)).map(|()| size.on_disk)) {
                Ok(freed) => cleared.frees(freed),
                Err(why) => {
                    left.going.push(aside.clone());
                    cleared.stays.push((aside, why));
                }
            }
        }
        for folder in left.folders.iter().filter(|folder| !all.iter().any(|one| one == Path::new(folder))) {
            let why = "nothing says any more which session it belongs to, as its conversation is gone";
            cleared.stays.push((folder.clone(), Stays::Unsure(why.to_owned())));
        }
        let mut looks = (ENDS - (now() - left.gone.unwrap_or_default())).clamp(0.0, ENDS) as u32;
        // Those of sessions that aren't Heel's stay anyway, but they can need one that goes.
        let others = unknown.iter().filter(|folder| !all.contains(folder));
        let others = others.map(|folder| Judged {
            folder: folder.clone(),
            why: vec![Stays::Runs],
            needs: elsewhere.needs(folder),
            was: None,
        });
        let (others, mut judged, mut waiting): (Vec<_>, _, _) = (others.collect(), vec![], all.clone());
        loop {
            let (used, runs) = (Used::now(), left.processes.iter().any(|one| still_runs(one)));
            let may = |folder: PathBuf| {
                let unsure = |why: &str| Err(Stays::Unsure(why.to_owned()));
                let may = match () {
                    () if go_on.contains(&folder) => unsure("its conversation goes on in another worktree"),
                    () if unknown.contains(&folder) => unsure("a session that isn't Heel's had it too"),
                    () if runs => Err(Stays::Runs),
                    () => used.leaves(&folder),
                };
                (folder, may)
            };
            let all: Vec<_> = mem::take(&mut waiting).into_iter().map(may).collect();
            // While none may go, nobody has to know what those need that are looked at again.
            let none_goes = all.iter().all(|(_, may)| may.is_err()) && judged.iter().all(|one: &Judged| !one.why.is_empty());
            judged.extend(all.into_iter().map(|(folder, may)| match may {
                Ok(()) => judge(folder, &elsewhere, &left.agreed),
                Err(why) => {
                    let needs = if none_goes && why.is_for_now() { vec![] } else { elsewhere.needs(&folder) };
                    Judged { needs, folder, why: vec![why], was: None }
                }
            }));
            while let Some(next) = next(&judged, &others) {
                match self.delete_folder(left, &mut judged[next]) {
                    Ok(freed) => {
                        cleared.frees(freed);
                        judged.remove(next);
                    }
                    Err(why) => judged[next].why.push(why),
                }
            }
            let is_for_now = |one: &Judged| matches!(&one.why[..], [why] if why.is_for_now());
            if looks == 0 || !judged.iter().any(is_for_now) {
                break;
            }
            let (again, stay): (Vec<_>, _) = judged.into_iter().partition(is_for_now);
            (waiting, judged) = (again.into_iter().map(|one| one.folder).collect(), stay);
            looks -= 1;
            pause(Duration::from_secs(1));
        }
        for one in &judged {
            let mut all = judged.iter().chain(&others);
            let for_another = all.find(|other| other.needs.contains(&one.folder)).filter(|_| one.why.is_empty());
            cleared.stays.extend(for_another.map(|other| (shown(&one.folder), Stays::Needed(shown(&other.folder)))));
        }
        cleared.stays.extend(judged.into_iter().flat_map(|one| one.why.into_iter().map(move |why| (shown(&one.folder), why))));
        // Another sweep can have been here meanwhile.
        cleared.stays.retain(|(folder, _)| Path::new(folder).exists());
        left.going.retain(|aside| Path::new(aside).exists());
        cleared
    }

    /// Deletes one that may go, and says how many bytes that freed. It gets another name for that: cut off halfway, the rest can't be judged
    /// any more, and where it was, a session that goes on can have made a new one by then.
    fn delete_folder(&self, left: &mut Left, one: &mut Judged) -> std::result::Result<u64, Stays> {
        let folder = &one.folder;
        let aside = PathBuf::from(format!("{}{ASIDE}{:.3}", shown(folder), now()));
        left.going.push(shown(&aside));
        // A full disk must not keep it there.
        let _ = self.keep(left);
        // Once more, as all that was done since then can take a while.
        Used::now().leaves(folder)?;
        let size = size(folder).map_err(Stays::Unsure)?;
        if one.was != Some(size.written) {
            return Err(Stays::Written);
        }
        // A link that is there by now is no more than that.
        fs::rename(folder, &aside).map_err(cant_be_deleted)?;
        one.folder = aside.clone();
        // Another sweep can have written there meanwhile, and there was no such folder then.
        let _ = self.keep(left);
        delete_aside(&aside)?;
        left.going.retain(|one| *one != shown(&aside));
        Ok(size.on_disk)
    }
}

/// What the name of one that is being deleted has in it.
const ASIDE: &str = ".heel-deletes-";

fn cant_be_deleted(error: io::Error) -> Stays {
    Stays::Unsure(format!("it can't be deleted: {error}"))
}

/// It never follows a link, also not one that gets there meanwhile.
fn delete_aside(aside: &Path) -> std::result::Result<(), Stays> {
    match fs::remove_dir_all(aside) {
        Err(error) if aside.exists() => Err(cant_be_deleted(error)),
        _ => Ok(()),
    }
}

fn agents_in(tree: &Tree) -> Result<Vec<Its>> {
    Ok(turns::in_tree(&tree.path, tree.lead(), &HashSet::new())?.1)
}

fn records(agents: &[Its]) -> Vec<Record> {
    let record = |(_, notes)| if let Notes::Some(record) = notes { Some(*record) } else { None };
    known(agents).into_iter().filter_map(record).collect()
}

/// The conversations that these agents have had in their worktrees.
fn talks(agents: &[Its]) -> Vec<String> {
    let all = records(agents).into_iter().flat_map(|record| record.sessions_before.into_iter().chain(record.session));
    all.filter(|talk| !talk.is_empty()).collect()
}

/// The conversations that began in that worktree and are none of these.
fn unknown(talks: &[String], trees: &[String]) -> Vec<String> {
    let mut all = trees.last().map(|tree| agents::seen(None).talks_in(Path::new(tree))).unwrap_or_default();
    all.retain(|talk| !talks.contains(talk));
    all
}

/// As `still_runs` takes them.
fn processes_of(agents: &[Its]) -> Vec<String> {
    records(agents)
        .into_iter()
        .filter_map(|record| Some(format!("{} {}", record.pid?, record.pid_began.unwrap_or_default())))
        .collect()
}

fn still_runs(process: &str) -> bool {
    process.split_once(' ').is_some_and(|(pid, began)| pid.parse().is_ok_and(|pid| turns::still_runs(pid, began)))
}

/// Where it is: as herdr has it, and by its real path, as the agents have it.
fn trees(tree: &Tree) -> Vec<String> {
    let real = fs::canonicalize(&tree.path).map_or_else(|_| tree.path.clone(), |real| shown(&real));
    vec![tree.path.clone(), real]
}

/// Those that are there, of these conversations, which began in that worktree.
fn folders(talks: &[String], trees: &[String]) -> Vec<PathBuf> {
    let Some(began_in) = trees.last().map(Path::new).filter(|tree| tree.is_absolute() && tree.parent().is_some()) else {
        return vec![];
    };
    let mut all: Vec<PathBuf> = talks.iter().flat_map(|talk| agents::seen(None).temp_folders(talk, began_in)).collect();
    all.sort();
    all.dedup();
    all
}

// --- What is written down of them ---

fn file() -> PathBuf {
    crate::state().join("temp-folders.json")
}

/// For whoever has the lock. One that is broken is put aside, or nothing could ever be written down again.
fn read() -> Result<Vec<Left>> {
    let failed = |why: String| Failed::new(shown(&file()), Why::Broken(why));
    let text = match fs::read(file()) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(vec![]),
        text => text.map_err(|error| failed(error.to_string()))?,
    };
    let all: Vec<serde_json::Value> = serde_json::from_slice(&text).map_err(|error| {
        let aside = file().with_extension("json.broken");
        let now = match fs::rename(file(), &aside) {
            Ok(()) => format!("It's {} now, and the temporary folders that only it knew of stay", aside.display()),
            Err(error) => format!("It can't be put aside either: {error}"),
        };
        failed(format!("{error}. {now}"))
    })?;
    Ok(all.iter().filter_map(Left::read).collect())
}

/// One change at a time, by all projects. Once nothing is left, the file goes.
fn change(change: impl FnOnce(&mut Vec<Left>)) -> Result<()> {
    locked("temp-folders", || {
        let before = read()?;
        let mut all = before.clone();
        change(&mut all);
        let done = match all.as_slice() {
            same if same == before => return Ok(()),
            [] => fs::remove_file(file()),
            all => save(&file(), &all.iter().map(One::written).collect()),
        };
        done.map_err(|error| Failed::new(shown(&file()), Why::Broken(error.to_string())))
    })?
}

// --- Whether it's in use ---

/// What is in use right now, or why that can't be told.
struct Used {
    by_sessions: Result<Vec<PathBuf>>,
    open: std::result::Result<Vec<String>, String>,
    mounts: Option<Vec<String>>,
}

impl Used {
    fn now() -> Self {
        Used { by_sessions: agents::seen(None).temp_in_use(), open: processes::open_files(), mounts: processes::mounts() }
    }

    /// Whether that folder is free: no session that runs has it, and no process is in it or has a file open there.
    fn leaves(&self, folder: &Path) -> std::result::Result<(), Stays> {
        let its = self.by_sessions.as_ref().map_err(|failed| Stays::Unsure(failed.to_string()))?;
        if its.iter().any(|one| one.starts_with(folder) || folder.starts_with(one)) {
            return Err(Stays::Runs);
        }
        // What isn't plain text can be written in another way there.
        let is_plain = shown(folder).bytes().all(|c| c.is_ascii_alphanumeric() || b"/._-+".contains(&c));
        let unsure = |why: String| Stays::Unsure(format!("nobody can tell whether a process uses it{why}"));
        let hides = |name: &String| if name.is_empty() { String::new() } else { format!(", as {name} lets nobody look at it") };
        let open = self.open.as_ref().map_err(|name| unsure(hides(name)))?;
        if !is_plain {
            return Err(unsure(String::new()));
        }
        if open.iter().any(|file| Path::new(file).starts_with(folder)) {
            return Err(Stays::Open);
        }
        let mounts = self.mounts.as_ref().ok_or_else(|| Stays::Unsure("nobody can tell what is mounted there".to_owned()))?;
        if let Some(one) = mounts.iter().find(|one| Path::new(one).starts_with(folder)) {
            return Err(Stays::Unsure(format!("{one} is mounted there")));
        }
        Ok(())
    }
}

/// What is known of one of the folders.
struct Judged {
    folder: PathBuf,
    /// All that keeps it.
    why: Vec<Stays>,
    /// The others that something in it came from. Without these nobody can tell what is only in it, or it doesn't work any more.
    needs: Vec<PathBuf>,
    /// None if nobody can tell.
    was: Option<u64>,
}

/// Of one that nothing uses.
fn judge(folder: PathBuf, elsewhere: &Elsewhere, agreed: &[String]) -> Judged {
    let_in(&folder);
    // Before anything is looked at: whatever is written there from now on can be missed.
    let was = size(&folder);
    let Found { mut only, unsure, needs } = elsewhere.only_in(&folder);
    only.retain(|one| !agreed.contains(&one.key()));
    let unsure = unsure.into_iter().filter(|why| was.as_ref().err() != Some(why)).chain(was.as_ref().err().cloned());
    let mut why: Vec<Stays> = unsure.map(Stays::Unsure).collect();
    why.extend(Some(only).filter(|only| !only.is_empty()).map(Stays::Only));
    Judged { folder, why, needs, was: was.ok().map(|size| size.written) }
}

/// The next one that may go, if there is any: not one that one needs that stays, as those others do, and those that need another one first.
fn next(all: &[Judged], others: &[Judged]) -> Option<usize> {
    let needs = |one: &Judged, other: &Judged| one.needs.contains(&other.folder);
    let mut stays: Vec<&Judged> = all.iter().filter(|one| !one.why.is_empty()).chain(others).collect();
    let mut at = 0;
    while let Some(one) = stays.get(at).copied() {
        let more = all.iter().filter(|other| needs(one, other) && !stays.iter().any(|its| its.folder == other.folder));
        stays.extend(more.collect::<Vec<_>>());
        at += 1;
    }
    let may_go = |one: &Judged| !stays.iter().any(|its| its.folder == one.folder);
    let is_free = |one: &Judged| may_go(one) && !all.iter().any(|other| needs(other, one));
    // Two can need each other.
    all.iter().position(is_free).or_else(|| all.iter().position(may_go))
}

/// How big a folder is, and what tells a write there.
#[derive(Default)]
struct Size {
    /// What its files take up on the disk. One that has another name elsewhere stays there, and frees nothing.
    on_disk: u64,
    /// A sum of how big each part is and when something was written to it: another one after each write.
    written: u64,
}

fn size(folder: &Path) -> Told<Size> {
    let (mut all, mut names) = (Size::default(), HashMap::new());
    let mut todo = vec![folder.to_owned()];
    while let Some(at) = todo.pop() {
        for one in fs::read_dir(&at).map_err(|error| why(&at, &error))? {
            let one = one.map_err(|error| why(&at, &error))?;
            let about = match one.metadata() {
                Err(error) if is_nothing(&error) => continue, // it's gone by now
                about => about.map_err(|error| why(&one.path(), &error))?,
            };
            // Of a file, when it was changed counts other names of it too: clones in two of these folders share git's files, and each one has
            // changed once the other one is gone.
            let when = if about.is_dir() { (about.ctime(), about.ctime_nsec()) } else { (about.mtime(), about.mtime_nsec()) };
            let mut part = DefaultHasher::new();
            (about.ino(), about.len(), when).hash(&mut part);
            all.written = all.written.wrapping_add(part.finish());
            let its = about.blocks() * 512;
            if about.is_dir() {
                todo.push(one.path());
                all.on_disk += its;
            } else {
                let seen = names.entry(about.ino()).or_insert(0);
                *seen += 1;
                all.on_disk += if *seen == about.nlink() { its } else { 0 };
            }
        }
    }
    Ok(all)
}
