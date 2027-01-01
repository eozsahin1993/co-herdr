//! The folders for temporary files that a topic's sessions leave behind, such as copies of the repository that they tried something in, each
//! with its build. Once the worktree is gone nothing says whose they are, so that is written down before, and stays until they are gone too.
//!
//! Only what surely belongs to those sessions goes, by the agent's own record of them, and nothing that is still in use or has something
//! that is nowhere else. In any doubt it stays, and somebody is told.

use super::{known, Place, Sum};
use crate::agents;
use crate::ask::git::{Change, Stray};
use crate::ask::lock::locked;
use crate::ask::{pause, processes, turns, Failed, Result, Why};
use crate::shared::kept::One;
use crate::shared::turn::{Its, Notes, Record};
use crate::sweep::logic::{Cleared, Left, Only, Stays, Strange, Tree};
use crate::system::{is_nothing, save};
use crate::time::now;
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::time::Duration;
use std::{fs, io, mem};

/// How many seconds its sessions may take to end, once their panes are closed.
const ENDS: f64 = 20.0;

/// What was found, or in words why that can't be told.
type Told<T> = std::result::Result<T, String>;

impl Place {
    /// What is nowhere else but in the temporary folders of its sessions. Not what can't be told: with that in it, a folder stays anyway.
    pub fn only_there(&self, tree: &Tree) -> Result<Vec<Only>> {
        let trees = trees(tree);
        let all = folders(&talks(&agents_in(tree)?), &trees);
        let elsewhere = Elsewhere { project: &self.repo.common, trees: &trees, head: None, all: &all };
        Ok(all.iter().flat_map(|folder| only_in(folder, &elsewhere, false).only).collect())
    }

    /// What to keep in mind of it: whose folders go with it, and that the user agreed to lose this. Also says which ones don't, and why.
    /// `waiting`: those that are gone, and whose folders aren't yet: the worktree of one can have been in the same place.
    pub fn goes_with(
        &self,
        tree: &Tree,
        head: &str,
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
            head: Some(head.to_owned()),
            agreed: agreed.iter().map(Only::key).collect(),
            talks,
            folders: its.iter().map(|folder| shown(folder)).collect(),
            processes: processes_of(&agents),
            trees,
            ..Left::default()
        };
        Ok((left, strange))
    }

    /// Writes that down, as it is now. Without any conversation there is nothing to know.
    pub fn keep(&self, left: &Left) -> Result<()> {
        change(|all| {
            all.retain(|one| one.id != left.id);
            if !left.talks.is_empty() {
                all.push(left.clone());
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

    /// Deletes those of its folders that may go by now. `waiting`: all that are gone, and whose folders aren't yet.
    pub fn clear(&self, left: &Left, waiting: &[Left]) -> Cleared {
        // A conversation can go on in another topic.
        let others = talks(&turns::all_there(Path::new(&self.repo.common)));
        let go_on: Vec<String> = left.talks.iter().filter(|talk| others.contains(talk)).cloned().collect();
        let known: Vec<String> = waiting.iter().flat_map(|left| &left.talks).chain(&others).cloned().collect();
        let (go_on, unknown) = (folders(&go_on, &left.trees), folders(&unknown(&known, &left.trees), &left.trees));
        let all = folders(&left.talks, &left.trees);
        let head = left.head.as_deref().filter(|head| !head.is_empty());
        let elsewhere = Elsewhere { project: &self.repo.common, trees: &left.trees, head, all: &all };

        let mut cleared = Cleared::default();
        let mut stays = |folder: &Path, why: Stays| cleared.stays.push((shown(folder), why));
        let unsure = |why: &str| Stays::Unsure(why.to_owned());
        for folder in left.folders.iter().map(Path::new).filter(|folder| !all.iter().any(|one| one == folder) && folder.exists())
        {
            stays(folder, unsure("nothing says any more which session it belongs to, as its conversation is gone"));
        }
        let mut waiting = vec![];
        for folder in &all {
            match () {
                () if go_on.contains(folder) => stays(folder, unsure("its conversation goes on in another worktree")),
                () if unknown.contains(folder) => stays(folder, unsure("a session that isn't Heel's had it too")),
                () => waiting.push(folder.clone()),
            }
        }
        let mut looks = (ENDS - (now() - left.gone.unwrap_or_default())).clamp(0.0, ENDS) as u32;
        while !waiting.is_empty() {
            let (used, runs) = (Used::now(), left.processes.iter().any(|one| still_runs(one)));
            // All of them before the first one goes: what is in one can have come from another one.
            let may = |folder: PathBuf| {
                let may = if runs { Err(vec![Stays::Runs]) } else { may_go(&folder, &elsewhere, &left.agreed, &used) };
                (folder, may)
            };
            let judged: Vec<_> = mem::take(&mut waiting).into_iter().map(may).collect();
            for (folder, may) in judged {
                match may.and_then(|()| delete(&folder).map_err(|why| vec![why])) {
                    Ok(freed) => cleared.freed = Some(cleared.freed.unwrap_or_default() + freed),
                    Err(why) if looks > 0 && matches!(why[..], [Stays::Runs | Stays::Open]) => waiting.push(folder),
                    Err(why) => why.into_iter().for_each(|why| stays(&folder, why)),
                }
            }
            if !waiting.is_empty() {
                looks -= 1;
                pause(Duration::from_secs(1));
            }
        }
        cleared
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

fn shown(path: &Path) -> String {
    path.to_string_lossy().into_owned()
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
    open: Option<Vec<String>>,
}

impl Used {
    fn now() -> Self {
        Used { by_sessions: agents::seen(None).temp_in_use(), open: processes::open_files() }
    }

    /// Whether that folder is free: no session that runs has it, and no process is in it or has a file open there.
    fn leaves(&self, folder: &Path) -> std::result::Result<(), Stays> {
        let its = self.by_sessions.as_ref().map_err(|failed| Stays::Unsure(failed.to_string()))?;
        if its.iter().any(|one| one.starts_with(folder) || folder.starts_with(one)) {
            return Err(Stays::Runs);
        }
        // What isn't plain text can be written in another way there.
        let is_plain = shown(folder).bytes().all(|c| c.is_ascii_alphanumeric() || b"/._-+".contains(&c));
        let open = self.open.as_ref().filter(|_| is_plain);
        let open = open.ok_or_else(|| Stays::Unsure("nobody can tell whether a process uses it".to_owned()))?;
        if open.iter().any(|file| Path::new(file).starts_with(folder)) {
            return Err(Stays::Open);
        }
        Ok(())
    }
}

/// Whether it may go, or all that keeps it.
fn may_go(folder: &Path, elsewhere: &Elsewhere, agreed: &[String], used: &Used) -> std::result::Result<(), Vec<Stays>> {
    used.leaves(folder).map_err(|why| vec![why])?;
    let Found { mut only, unsure } = only_in(folder, elsewhere, true);
    only.retain(|one| !agreed.contains(&one.key()));
    let mut stays: Vec<Stays> = unsure.into_iter().map(Stays::Unsure).collect();
    stays.extend(Some(only).filter(|only| !only.is_empty()).map(Stays::Only));
    if stays.is_empty() {
        Ok(())
    } else {
        Err(stays)
    }
}

/// Deletes one that may go, and says how many bytes that freed.
fn delete(folder: &Path) -> std::result::Result<u64, Stays> {
    let freed = size(folder).map_err(Stays::Unsure)?;
    // Once more, as all that was done since then can take a while.
    Used::now().leaves(folder)?;
    match fs::remove_dir_all(folder) {
        // It never follows a link, also not one that gets there meanwhile.
        Err(error) if folder.exists() => Err(Stays::Unsure(format!("it can't be deleted: {error}"))),
        _ => Ok(freed),
    }
}

fn why(path: &Path, error: &io::Error) -> String {
    format!("{}: {error}", path.display())
}

/// What its files take up on the disk. One that has another name elsewhere stays there, and frees nothing.
fn size(folder: &Path) -> Told<u64> {
    let (mut sum, mut names) = (0, HashMap::new());
    let mut todo = vec![folder.to_owned()];
    while let Some(at) = todo.pop() {
        for one in fs::read_dir(&at).map_err(|error| why(&at, &error))? {
            let one = one.map_err(|error| why(&at, &error))?;
            let about = match one.metadata() {
                Err(error) if is_nothing(&error) => continue, // it's gone by now
                about => about.map_err(|error| why(&one.path(), &error))?,
            };
            let its = about.blocks() * 512;
            if about.is_dir() {
                todo.push(one.path());
                sum += its;
            } else {
                let seen = names.entry(about.ino()).or_insert(0);
                *seen += 1;
                sum += if *seen == about.nlink() { its } else { 0 };
            }
        }
    }
    Ok(sum)
}

// --- What is only there ---

/// What tells whether something is elsewhere too.
struct Elsewhere<'a> {
    /// The git folder of the project's repository, which also has all that was committed in the topic's worktree.
    project: &'a str,
    /// Where that worktree is or was.
    trees: &'a [String],
    /// The commit that its branch was at, if that can be gone too: after a squash merge nothing else in the project leads to it.
    head: Option<&'a str>,
    /// The folders of the topic's sessions, which all go.
    all: &'a [PathBuf],
}

/// Where a repository has commits from.
enum Source {
    /// From another computer, which nobody asks: what came from there is there.
    Network,
    /// From the one with that git folder, which stays. What is in there can be looked up.
    Stays(PathBuf),
    /// The same, but it's in these folders too.
    Goes(PathBuf),
    /// From one that isn't there any more, or that goes with the worktree.
    Gone,
}

/// How they came from there.
enum How {
    /// It's a remote, and under these names it keeps what that one had.
    Remote(Vec<String>),
    /// It was cloned, at that time and with that commit. With a tag, as in `git clone --branch v1 --depth 1`, no branch has that one.
    Cloned { commit: String, when: String },
    /// This one came with its last fetch. One that was asked for by its number has no other name.
    Fetched(String),
}

impl Elsewhere<'_> {
    fn source(&self, address: &str, from: &Path) -> Source {
        let path = match address.split_once("://") {
            Some(("file", path)) => path,
            Some(_) => return Source::Network,
            // As in git@github.com:example/app.git.
            None if address.split('/').next().is_some_and(|first| first.contains(':')) => return Source::Network,
            None => address,
        };
        let path = from.join(path);
        if self.trees.iter().any(|tree| path == Path::new(tree) || path == Path::new(tree).join(".git")) {
            return Source::Stays(self.project.into());
        }
        match git_at(&path) {
            Some(git) if self.all.iter().any(|one| git.starts_with(one)) => Source::Goes(git),
            Some(git) if !self.trees.iter().any(|tree| git.starts_with(tree)) => Source::Stays(git),
            _ => Source::Gone,
        }
    }

    /// All that a repository says of where its commits came from.
    fn sources(&self, git: &Path) -> Told<Vec<(Source, How)>> {
        let remotes = Stray(text(git)?).remotes().map_err(|failed| format!("{}: {failed}", git.display()))?;
        let mut all: Vec<(String, How)> = remotes.into_iter().map(|one| (one.address, How::Remote(one.kept))).collect();
        all.extend(cloned(git));
        all.extend(fetched(git));
        Ok(all.into_iter().map(|(address, how)| (self.source(&address, top(git)), how)).collect())
    }

    /// Whether a repository was only made up in these folders, to try something: it has no commit of the project, nor any from outside. What
    /// is in it is as temporary as any other file there. `seen`: those that led to it.
    fn is_made_up(&self, git: &Path, seen: &mut HashSet<PathBuf>) -> Told<bool> {
        if !seen.insert(git.to_owned()) {
            return Ok(true);
        }
        let failed = |failed: Failed| format!("{}: {failed}", git.display());
        let first = Stray(text(git)?).first_commits().map_err(failed)?;
        let first: Vec<&str> = first.iter().map(String::as_str).collect();
        if Stray(self.project).has(&first, "commit").map_err(failed)?.contains(&true) {
            return Ok(false);
        }
        for (source, _) in self.sources(git)? {
            let Source::Goes(other) = source else { return Ok(false) };
            if !self.is_made_up(&other, seen)? {
                return Ok(false);
            }
        }
        Ok(true)
    }
}

/// What was found in a folder.
#[derive(Default)]
struct Found {
    /// The commits and the changed files that are there and nowhere else.
    only: Vec<Only>,
    /// What can't be told, in words. With any of that the folder stays.
    unsure: Vec<String>,
}

impl Found {
    /// Of these files there, those that the project doesn't have like that, under any name. `index`: what git goes by there, which can still
    /// have one that was added and is gone by now. A copy has none of its own.
    fn add_files(&mut self, tree: &Path, all: Result<Vec<Change>>, index: Option<PathBuf>, project: &str) {
        let failed = |failed: Failed| format!("{}: {failed}", tree.display());
        let (mut new, mut files) = (vec![], vec![]);
        for Change { line, name } in all.map_err(failed).unwrap_or_else(|why| self.cant_tell(why)) {
            let line = if index.is_some() { line } else { name.clone() };
            let (file, is_plain) = (tree.join(&name), !name.contains(['\n', '\r', '\u{fffd}']));
            match fs::symlink_metadata(&file) {
                Ok(about) if about.is_dir() => {} // a repository of its own, which is looked at by itself
                Ok(about) if about.is_file() && is_plain => files.push((file, line)),
                Err(error) if is_nothing(&error) && is_plain => new.extend(index.clone().map(|index| (index, line))),
                _ => new.push((file, line)),
            }
        }
        let paths: Vec<String> = files.iter().map(|(file, _)| shown(file)).collect();
        let there = Stray(project).has_files(&paths.iter().map(String::as_str).collect::<Vec<_>>()).map_err(failed);
        let there = there.unwrap_or_else(|why| {
            self.unsure.push(why);
            vec![false; paths.len()]
        });
        new.extend(files.into_iter().zip(there).filter(|(_, there)| !there).map(|(file, _)| file));
        for (file, what) in new {
            let state = state(&file).unwrap_or_else(|why| self.cant_tell(why));
            self.only.push(Only { repo: shown(tree), what, state });
        }
    }

    fn cant_tell<T: Default>(&mut self, why: String) -> T {
        self.unsure.push(why);
        T::default()
    }
}

/// Looks at all of it, whatever can't be told of a part: the user has to know of the rest. `opens`: also looks where the user is locked out,
/// by letting them in.
fn only_in(folder: &Path, elsewhere: &Elsewhere, opens: bool) -> Found {
    let Inside { repos, trees, copies, unsure } = look(folder, elsewhere.project, opens);
    let (mut found, mut made_up) = (Found { unsure, ..Found::default() }, HashSet::new());
    for git in &repos {
        let worktrees = worktrees(git).unwrap_or_else(|why| found.cant_tell(why));
        if let Some(tree) = worktrees.iter().find(|tree| !tree.starts_with(folder)) {
            found.unsure.push(format!("{} is a worktree of {}", tree.display(), git.display()));
        }
        let only = |what| Only { repo: shown(top(git)), what, state: String::new() };
        match commits_only_in(git, elsewhere) {
            Ok(Some(commits)) => found.only.extend(commits.into_iter().map(only)),
            Ok(None) => drop(made_up.insert(git.clone())),
            Err(why) => found.unsure.push(why),
        }
    }
    for (tree, git) in &trees {
        match common(git) {
            Err(why) => found.unsure.push(why),
            Ok(common) if !common.starts_with(folder) => {
                found.unsure.push(format!("{} is a worktree of {}", tree.display(), common.display()));
            }
            Ok(common) if !repos.contains(&common) => {
                found.unsure.push(format!("{}: its repository can't be read", tree.display()))
            }
            Ok(common) if made_up.contains(&common) => {}
            Ok(_) => match text(git).and_then(|git| Ok((git, text(tree)?))) {
                Ok((its, at)) => found.add_files(tree, Stray(its).uncommitted(at), Some(git.join("index")), elsewhere.project),
                Err(why) => found.unsure.push(why),
            },
        }
    }
    // What git itself would say in such a copy goes by the worktree that it was made from: that can have gone on since then, or be gone.
    for copy in &copies {
        match text(copy) {
            Ok(at) => found.add_files(copy, Stray(elsewhere.project).uncommitted(at), None, elsewhere.project),
            Err(why) => found.unsure.push(why),
        }
    }
    found
}

/// The commits that are only in that repository. None if it's one that was made up there.
fn commits_only_in(git: &Path, elsewhere: &Elsewhere) -> Told<Option<Vec<String>>> {
    let objects = git.join("objects");
    let objects = fs::canonicalize(&objects).map_err(|error| why(&objects, &error))?;
    if !elsewhere.all.iter().any(|one| objects.starts_with(one)) {
        // They stay, but after a while git deletes those there that it knows no name for.
        return Err(format!("{}: its commits are in {}", top(git).display(), objects.display()));
    }
    if elsewhere.is_made_up(git, &mut HashSet::new())? {
        return Ok(None);
    }
    let (stray, failed) = (Stray(text(git)?), |failed: Failed| format!("{}: {failed}", git.display()));
    let sources = elsewhere.sources(git)?;
    // Then the names of a remote can be from before it got the address of another one.
    let is_from_here = |(from, how): &(Source, How)| matches!(how, How::Cloned { .. }) && !matches!(from, Source::Network);
    let is_from_here = sources.iter().any(is_from_here);
    let (mut kept, mut came, mut when, mut others) = (vec![], vec![], None, vec![elsewhere.project.to_owned()]);
    let (mut shared, mut got) = (vec![], vec![]);
    for (from, how) in &sources {
        if let Source::Stays(other) = from {
            others.push(shown(other));
        }
        match (from, how) {
            (Source::Network, How::Remote(names)) if !is_from_here => kept.extend(names.iter().map(String::as_str)),
            (Source::Network, How::Cloned { commit, .. } | How::Fetched(commit)) => came.push(commit.as_str()),
            (Source::Stays(_), How::Remote(names)) => shared.extend(names.iter().map(String::as_str)),
            (Source::Stays(_), How::Cloned { commit, .. } | How::Fetched(commit)) => got.push(commit.as_str()),
            _ => {}
        }
        if let How::Cloned { when: its, .. } = how {
            when = Some(its.as_str());
        }
    }
    let there = stray.has(&came, "commit").map_err(failed)?;
    let came: Vec<&str> = came.into_iter().zip(there).filter(|(_, there)| *there).map(|(commit, _)| commit).collect();
    let mut commits = stray.commits(&kept, &came, when).map_err(failed)?;
    let shared = stray.commits_under(&shared, &got).map_err(failed)?;
    others.sort();
    others.dedup();
    for other in others {
        let all: Vec<&str> = commits.iter().map(|(commit, _)| commit.as_str()).collect();
        let there = Stray(&other).has(&all, "commit").map_err(failed)?;
        if !there.contains(&true) {
            continue;
        }
        // One that nothing leads to there goes too, after a while. That is fine if it was theirs, and somebody has dropped it since then. But
        // it can also have been fetched from here, only to look at it.
        let theirs = Stray(&other).all_commits(elsewhere.head.filter(|_| other == elsewhere.project)).map_err(failed)?;
        let mut there = there.into_iter();
        commits.retain(|(commit, _)| there.next() != Some(true) || !(theirs.contains(commit) || shared.contains(commit)));
    }
    Ok(Some(commits.into_iter().map(|(commit, line)| format!("{} {line}", commit.get(..7).unwrap_or(&commit))).collect()))
}

/// How a repository was cloned, and from where, by its log.
fn cloned(git: &Path) -> Option<(String, How)> {
    let log = fs::read_to_string(git.join("logs/HEAD")).ok()?;
    // "<before> <commit> <who> <when> <zone>", a tab, and what was done.
    let (who, did) = log.lines().next()?.split_once('\t')?;
    let (commit, when) = (who.split(' ').nth(1)?.to_owned(), who.rsplit(' ').nth(1)?.to_owned());
    Some((did.strip_prefix("clone: from ")?.to_owned(), How::Cloned { commit, when }))
}

fn fetched(git: &Path) -> Vec<(String, How)> {
    let all = fs::read_to_string(git.join("FETCH_HEAD")).unwrap_or_default();
    // "<commit>, not-for-merge, branch 'main' of github.com:example/app", with tabs, or only the address after them.
    let one = |line: &str| {
        let (commit, from) = (line.split('\t').next()?, line.split('\t').nth(2)?);
        let from = from.rsplit_once("' of ").map_or(from, |(_, from)| from);
        Some((from.to_owned(), How::Fetched(commit.to_owned())))
    };
    all.lines().filter_map(one).collect()
}

/// Changes with each write there, to that file or to one in that folder.
fn state(path: &Path) -> Told<String> {
    let mut sum = Sum(Sha256::new());
    let mut todo = vec![path.to_owned()];
    while let Some(at) = todo.pop() {
        let about = fs::symlink_metadata(&at).map_err(|error| why(&at, &error))?;
        sum.add(at.as_os_str().as_bytes());
        sum.add(format!("{} {} {}", about.len(), about.mtime(), about.mtime_nsec()).as_bytes());
        if about.is_dir() {
            let all = fs::read_dir(&at).and_then(|all| all.map(|one| Ok(one?.path())).collect::<io::Result<Vec<_>>>());
            let mut all = all.map_err(|error| why(&at, &error))?;
            all.sort();
            todo.append(&mut all);
        }
    }
    Ok(sum.short())
}

/// The repositories in a folder.
#[derive(Default)]
struct Inside {
    /// Their git folders, also those without files of their own.
    repos: Vec<PathBuf>,
    /// Each folder with files of one, and its git folder.
    trees: Vec<(PathBuf, PathBuf)>,
    /// The copies of the project's worktrees.
    copies: Vec<PathBuf>,
    /// What can't be told.
    unsure: Vec<String>,
}

/// Looks through all of it, and follows no link. What can't be read, is another user's or another disk is passed over, and said.
fn look(folder: &Path, project: &str, opens: bool) -> Inside {
    let mut inside = Inside::default();
    let own = match fs::symlink_metadata(folder) {
        Ok(own) => own,
        Err(error) => return Inside { unsure: vec![why(folder, &error)], ..inside },
    };
    let mut todo = vec![folder.to_owned()];
    while let Some(at) = todo.pop() {
        let opened = if opens { let_in(&at) } else { Ok(()) };
        let all = opened.and_then(|()| fs::read_dir(&at)?.collect::<io::Result<Vec<_>>>());
        let all = all.unwrap_or_else(|error| {
            inside.unsure.push(why(&at, &error));
            vec![]
        });
        let mut parts = 0;
        for one in all {
            let (name, path) = (one.file_name(), one.path());
            let mut sees = || -> Told<()> {
                let about = one.metadata().map_err(|error| why(&path, &error))?;
                // The parts of one can be links to those of another one.
                parts += usize::from(name == "HEAD" || (name == "objects" || name == "refs") && path.is_dir());
                if about.is_dir() {
                    if (about.dev(), about.uid()) != (own.dev(), own.uid()) {
                        return Err(format!("{} is another disk or another user's", path.display()));
                    }
                    todo.push(path.clone());
                }
                if name == ".git" {
                    match leads_to(&path, &about, project)? {
                        Git::Its(git) => inside.trees.push((at.clone(), git)),
                        Git::Copied => inside.copies.push(at.clone()),
                        Git::Nothing => {}
                    }
                }
                Ok(())
            };
            if let Err(why) = sees() {
                inside.unsure.push(why);
            }
        }
        if parts == 3 {
            inside.repos.push(at);
        }
    }
    inside
}

/// Only folders are changed for that: a file there can be the same one as elsewhere.
fn let_in(folder: &Path) -> io::Result<()> {
    let mode = fs::symlink_metadata(folder)?.permissions().mode();
    if mode & 0o700 == 0o700 {
        return Ok(());
    }
    fs::set_permissions(folder, fs::Permissions::from_mode(mode | 0o700))
}

/// What a folder's ".git" says of it.
enum Git {
    /// That is its git folder.
    Its(PathBuf),
    /// It was copied from a worktree of the project.
    Copied,
    /// It has nothing of git's, as the packed source of a program.
    Nothing,
}

/// It's the git folder itself, or a file that names it, or a link. Fails if it's a copy of something else, or if what it leads to is gone.
fn leads_to(its: &Path, about: &fs::Metadata, project: &str) -> Told<Git> {
    let (mut named, mut is_beside) = (its.to_owned(), false);
    if about.is_file() {
        let Some(path) = names(its).map_err(|error| why(its, &error))? else { return Ok(Git::Nothing) };
        // The one of a packed source names a place beside it, which it came without.
        is_beside = !path.starts_with('/') && !path.contains("worktrees/");
        named = its.with_file_name("").join(path);
    }
    let git = fs::canonicalize(&named).ok().filter(|git| fs::symlink_metadata(git.join("HEAD")).is_ok());
    // As in /code/app/.git/worktrees/feat-x.
    let repo = named.ancestors().nth(2).filter(|all| about.is_file() && named.starts_with(all.join("worktrees")));
    if let Some(repo) = repo {
        let is_its = |git: &PathBuf| worktree(git).is_some_and(|tree| fs::canonicalize(its).is_ok_and(|its| its == tree));
        return match git.filter(is_its) {
            Some(git) => Ok(Git::Its(git)),
            None if fs::canonicalize(repo).is_ok_and(|repo| fs::canonicalize(project).is_ok_and(|its| its == repo)) => {
                Ok(Git::Copied)
            }
            None => Err(format!("{} is a copy of a worktree of {}", its.with_file_name("").display(), repo.display())),
        };
    }
    match git {
        Some(git) => Ok(Git::Its(git)),
        None if about.is_dir() || is_beside => Ok(Git::Nothing),
        None => Err(format!("{} leads to {}, which isn't there", its.display(), named.display())),
    }
}

/// The git folder that such a file names.
fn names(file: &Path) -> io::Result<Option<String>> {
    Ok(fs::read_to_string(file)?.strip_prefix("gitdir: ").map(|path| path.trim_end_matches(['\r', '\n']).to_owned()))
}

/// The git folder of the repository that somebody means by that path, also if it's a worktree of it.
fn git_at(path: &Path) -> Option<PathBuf> {
    let (own, mut bare) = (path.join(".git"), path.as_os_str().to_owned());
    bare.push(".git");
    let git = match () {
        () if own.is_file() => path.join(names(&own).ok()??),
        () if own.is_dir() => own,
        () if path.join("HEAD").exists() => path.to_owned(),
        () => bare.into(),
    };
    common(&fs::canonicalize(git).ok()?).ok().filter(|git| git.join("HEAD").exists())
}

/// The git folder of the repository that a worktree's one belongs to, or itself.
fn common(git: &Path) -> Told<PathBuf> {
    let file = git.join("commondir");
    match fs::read_to_string(&file) {
        Err(error) if is_nothing(&error) => Ok(git.to_owned()),
        says => {
            let path = git.join(says.map_err(|error| why(&file, &error))?.trim_end_matches('\n'));
            fs::canonicalize(&path).map_err(|error| why(&path, &error))
        }
    }
}

/// The other worktrees of a repository that are there, and lead back to it: not those of the one that it's a copy of.
fn worktrees(git: &Path) -> Told<Vec<PathBuf>> {
    let all = match fs::read_dir(git.join("worktrees")) {
        Err(error) if is_nothing(&error) => return Ok(vec![]),
        all => all.map_err(|error| why(git, &error))?,
    };
    let leads_back =
        |file: &Path| Some(fs::canonicalize(file.with_file_name("").join(names(file).ok()??)).ok()?.starts_with(git));
    // One that can't be told is taken for its own.
    let its = all.flatten().filter_map(|one| worktree(&one.path())).filter(|file| leads_back(file).unwrap_or(true));
    Ok(its.filter_map(|file| file.parent().map(Path::to_owned)).collect())
}

/// The ".git" of the worktree with that git folder, by its real path, if it's there.
fn worktree(git: &Path) -> Option<PathBuf> {
    let says = fs::read_to_string(git.join("gitdir")).ok()?;
    fs::canonicalize(git.join(says.trim_end_matches('\n'))).ok()
}

/// What people call it: the folder with its files, if it has one.
fn top(git: &Path) -> &Path {
    git.parent().filter(|_| git.ends_with(".git")).unwrap_or(git)
}

fn text(path: &Path) -> Told<&str> {
    path.to_str().ok_or_else(|| format!("{}: its name is no text", path.display()))
}
