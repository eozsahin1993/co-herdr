//! The folders for temporary files that a topic's sessions leave behind, such as copies of the repository that they tried something in, each
//! with its build. Once the worktree is gone nothing says whose they are, so that is written down before, and stays until they are gone too.
//!
//! Only what surely belongs to those sessions goes, by the agent's own record of them, and nothing that is still in use or has something
//! that is nowhere else. In any doubt it stays, and somebody is told.

use super::{known, Place, Sum};
use crate::agents;
use crate::ask::git::{has_files, At, Change, Stray};
use crate::ask::lock::locked;
use crate::ask::{pause, processes, turns, Failed, Result, Why};
use crate::shared::kept::One;
use crate::shared::turn::{Its, Notes, Record};
use crate::sweep::logic::{Cleared, Left, Only, Stays, Strange, Tree};
use crate::system::{is_nothing, save};
use crate::time::now;
use sha2::{Digest, Sha256};
use std::cell::OnceCell;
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
        let elsewhere = Elsewhere { repo: &self.repo.common, trees: &trees, head: None, all: OnceCell::new() };
        Ok(all.iter().flat_map(|folder| only_in(folder, &all, &elsewhere, false).only).collect())
    }

    /// What to keep in mind of it: whose folders go with it, and that the user agreed to lose this. Also says which ones don't, and why.
    pub fn goes_with(&self, tree: &Tree, head: &str, agreed: &[Only]) -> Result<(Left, Vec<(String, Strange)>)> {
        let (trees, agents) = (trees(tree), agents_in(tree)?);
        let talks = talks(&agents);
        let its = folders(&talks, &trees);
        // Wherever they began.
        let all = talks.iter().flat_map(|talk| agents::seen(None).temp_folders(talk, Path::new("/")));
        let mut strange: Vec<_> =
            folders(&unknown(&talks, &trees), &trees).into_iter().map(|one| (one, Strange::Unknown)).collect();
        strange.extend(all.map(|one| (one, Strange::Elsewhere)));
        strange.retain(|(folder, _)| !its.contains(folder));
        strange.dedup_by(|one, other| one.0 == other.0);
        let left = Left {
            id: Some(format!("{} {:.3}", tree.space, now())),
            repo: Some(self.repo.common.clone()),
            label: Some(tree.label.clone()),
            head: Some(head.to_owned()),
            agreed: agreed.iter().map(Only::key).collect(),
            talks,
            processes: processes_of(&agents),
            trees,
            ..Left::default()
        };
        Ok((left, strange.into_iter().map(|(folder, why)| (shown(&folder), why)).collect()))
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

    /// Deletes those of its folders that may go by now.
    pub fn clear(&self, left: &Left) -> Result<Cleared> {
        // A conversation can go on in another topic.
        let others = talks(&turns::all_there(Path::new(&self.repo.common)));
        let go_on: Vec<String> = left.talks.iter().filter(|talk| others.contains(talk)).cloned().collect();
        let (go_on, unknown) = (folders(&go_on, &left.trees), folders(&unknown(&left.talks, &left.trees), &left.trees));
        let all = folders(&left.talks, &left.trees);
        let head = left.head.as_deref().filter(|head| !head.is_empty());
        let elsewhere = Elsewhere { repo: &self.repo.common, trees: &left.trees, head, all: OnceCell::new() };

        let mut cleared = Cleared::default();
        let mut stays = |folder: &Path, why: Stays| cleared.stays.push((shown(folder), why));
        let mut waiting = vec![];
        for folder in &all {
            match () {
                () if go_on.contains(folder) => {
                    stays(folder, Stays::Unsure("its conversation goes on in another worktree".to_owned()))
                }
                () if unknown.contains(folder) => {
                    stays(folder, Stays::Unsure("a session that isn't Heel's had it too".to_owned()))
                }
                () => waiting.push(folder.clone()),
            }
        }
        let mut looks = (ENDS - (now() - left.gone.unwrap_or_default())).clamp(0.0, ENDS) as u32;
        while !waiting.is_empty() {
            let (used, runs) = (Used::now(), left.processes.iter().any(|one| still_runs(one)));
            for folder in mem::take(&mut waiting) {
                let gone = if runs { Err(vec![Stays::Runs]) } else { goes(&folder, &all, &elsewhere, &left.agreed, &used) };
                match gone {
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
        Ok(cleared)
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

/// Deletes it if it may go, and says how many bytes that freed. `all`: the folders of that topic's sessions.
fn goes(
    folder: &Path,
    all: &[PathBuf],
    elsewhere: &Elsewhere,
    agreed: &[String],
    used: &Used,
) -> std::result::Result<u64, Vec<Stays>> {
    used.leaves(folder).map_err(|why| vec![why])?;
    let Found { mut only, unsure } = only_in(folder, all, elsewhere, true);
    only.retain(|one| !agreed.contains(&one.key()));
    let mut stays: Vec<Stays> = unsure.into_iter().map(Stays::Unsure).collect();
    stays.extend(Some(only).filter(|only| !only.is_empty()).map(Stays::Only));
    if !stays.is_empty() {
        return Err(stays);
    }
    let freed = size(folder).map_err(|why| vec![Stays::Unsure(why)])?;
    // Once more, as all of that can take a while.
    Used::now().leaves(folder).map_err(|why| vec![why])?;
    match fs::remove_dir_all(folder) {
        // It never follows a link, also not one that gets there meanwhile.
        Err(error) if folder.exists() => Err(vec![Stays::Unsure(format!("it can't be deleted: {error}"))]),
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

/// Where else something can be: in the project's repository, with all that the topic had.
struct Elsewhere<'a> {
    repo: &'a str,
    /// Where its worktree is or was.
    trees: &'a [String],
    /// The commit that its branch was at, once that is gone: all in it was judged before.
    head: Option<&'a str>,
    all: OnceCell<Told<HashSet<String>>>,
}

impl Elsewhere<'_> {
    /// All commits of the project's repository.
    fn commits(&self) -> Told<&HashSet<String>> {
        let all = self.all.get_or_init(|| At(self.repo).all_commits().map_err(|failed| failed.to_string()));
        all.as_ref().map_err(Clone::clone)
    }

    /// Whether the address of a remote leads out of these folders, to one that is still there. Or it was the topic's worktree: that had
    /// nothing that the project's repository doesn't have, or that wasn't judged with it.
    fn has(&self, address: &str, from: &Path, all: &[PathBuf]) -> bool {
        let path = match address.split_once("://") {
            Some(("file", path)) => path,
            Some(_) => return true,
            // As in git@github.com:example/app.git.
            None if address.split('/').next().is_some_and(|first| first.contains(':')) => return true,
            None => address,
        };
        let path = from.join(path);
        self.trees.iter().any(|tree| path.starts_with(tree))
            || fs::canonicalize(path).is_ok_and(|real| !all.iter().any(|one| real.starts_with(one)))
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
    fn add(&mut self, told: Told<Vec<Only>>) {
        match told {
            Ok(only) => self.only.extend(only),
            Err(why) => self.unsure.push(why),
        }
    }
}

/// Looks at all of it, whatever can't be told of a part: the user has to know of the rest. A repository that was only made up there, to try
/// something, has nothing in common with the project, nor a remote outside of these folders: what is in it is as temporary as any other
/// file there. `opens`: also looks where the user is locked out, by letting them in.
fn only_in(folder: &Path, all: &[PathBuf], elsewhere: &Elsewhere, opens: bool) -> Found {
    let Inside { repos, trees, copies, unsure } = look(folder, elsewhere.repo, opens);
    let (mut found, mut made_up) = (Found { unsure, ..Found::default() }, HashSet::new());
    for git in &repos {
        found.add(worktrees(git).and_then(|all| match all.iter().find(|tree| !tree.starts_with(folder)) {
            Some(tree) => Err(format!("{} is a worktree of {}", tree.display(), git.display())),
            None => Ok(vec![]),
        }));
        let only = |what| Only { repo: shown(top(git)), what, state: String::new() };
        found.add(commits_only_in(git, all, elsewhere).map(|commits| match commits {
            Some(commits) => commits.into_iter().map(only).collect(),
            None => {
                made_up.insert(git.as_path());
                vec![]
            }
        }));
    }
    for (tree, git) in &trees {
        let its = common(git).and_then(|common| match () {
            () if !common.starts_with(folder) => Err(format!("{} is a worktree of {}", tree.display(), common.display())),
            () if !repos.contains(&common) => Err(format!("{}: its repository can't be read", tree.display())),
            () if made_up.contains(common.as_path()) => Ok(vec![]),
            () => changed_in(tree, git),
        });
        found.add(its);
    }
    copies.iter().for_each(|copy| found.add(new_in(copy, elsewhere.repo)));
    found
}

/// What isn't committed in a worktree with that git folder.
fn changed_in(tree: &Path, git: &Path) -> Told<Vec<Only>> {
    let all = Stray(text(git)?).uncommitted(text(tree)?, false).map_err(|failed| failed.to_string())?;
    let only = |change: Change| {
        let file = tree.join(&change.name);
        // Git can still have one that was added and is gone by now, and only its index leads to that.
        let is_gone = fs::symlink_metadata(&file).is_err_and(|error| is_nothing(&error));
        let state = state(&if is_gone { git.join("index") } else { file })?;
        Ok(Only { repo: shown(tree), what: change.line, state })
    };
    all.into_iter().map(only).collect()
}

/// The files that the project doesn't have like that, in a copy of a worktree of it that was made without git, as by `cp -R`. What git itself
/// would say there goes by that worktree: it can have gone on since then, or be gone. So each one is looked up by what is in it.
fn new_in(copy: &Path, project: &str) -> Told<Vec<Only>> {
    let failed = |failed: Failed| format!("{}: {failed}", copy.display());
    let (mut links, mut files) = (vec![], vec![]);
    for Change { name, .. } in Stray(project).uncommitted(text(copy)?, true).map_err(failed)? {
        let file = copy.join(&name);
        match fs::symlink_metadata(&file) {
            _ if name.contains('\u{fffd}') => return Err(format!("{}: its name is no text", file.display())),
            Err(error) if is_nothing(&error) => {} // the project has it
            Err(error) => return Err(why(&file, &error)),
            Ok(about) if about.is_dir() => {} // a repository of its own, which is looked at by itself
            Ok(about) if about.is_file() => files.push(name),
            Ok(_) => links.push(name),
        }
    }
    let paths: Vec<String> = files.iter().map(|name| shown(&copy.join(name))).collect();
    let there = has_files(project, &paths.iter().map(String::as_str).collect::<Vec<_>>()).map_err(failed)?;
    let new = files.into_iter().zip(there).filter(|(_, there)| !there).map(|(name, _)| name);
    let only = |name: String| Ok(Only { repo: shown(copy), state: state(&copy.join(&name))?, what: name });
    new.chain(links).map(only).collect()
}

/// The commits that are only in that repository. None if it's one that was made up there.
fn commits_only_in(git: &Path, all: &[PathBuf], elsewhere: &Elsewhere) -> Told<Option<Vec<String>>> {
    let stray = Stray(text(git)?);
    let failed = |failed: Failed| format!("{}: {failed}", git.display());
    let remotes = stray.remotes().map_err(failed)?;
    let remotes: Vec<_> = remotes.iter().filter(|remote| elsewhere.has(&remote.address, top(git), all)).collect();
    let first = stray.first_commits().map_err(failed)?;
    let project = elsewhere.commits()?;
    let is_projects = first.iter().any(|commit| project.contains(commit));
    if remotes.is_empty() && !is_projects {
        return Ok(None);
    }
    let kept: Vec<&str> = remotes.iter().flat_map(|remote| &remote.kept).map(String::as_str).collect();
    let fetched = fetched(git).into_iter().filter(|(_, from)| elsewhere.has(from, top(git), all)).map(|(commit, _)| commit);
    let came: Vec<String> = cloned_at(git).into_iter().chain(fetched).collect();
    let but = came.iter().map(String::as_str).chain(elsewhere.head);
    let but: Vec<&str> = but.filter(|commit| stray.has_commit(commit)).collect();
    // The tags of another project came with the clone, and can be of commits that no branch has. Those of this one it has itself.
    let mut commits = stray.commits(&kept, &but, is_projects).map_err(failed)?;
    commits.retain(|(commit, _)| !project.contains(commit));
    Ok(Some(commits.into_iter().map(|(commit, line)| format!("{} {line}", commit.get(..7).unwrap_or(&commit))).collect()))
}

/// The commit that a clone began with, by its log. With a tag, as in `git clone --branch v1 --depth 1`, no branch has it.
fn cloned_at(git: &Path) -> Option<String> {
    let log = fs::read_to_string(git.join("logs/HEAD")).ok()?;
    let (first, did) = log.lines().next()?.split_once('\t')?;
    first.split(' ').nth(1).filter(|_| did.starts_with("clone: from ")).map(str::to_owned)
}

/// The commits that came with its last fetch, and from where each did. One that was asked for by its number has no other name.
fn fetched(git: &Path) -> Vec<(String, String)> {
    let all = fs::read_to_string(git.join("FETCH_HEAD")).unwrap_or_default();
    // "<commit>, not-for-merge, branch 'main' of github.com:example/app", with tabs, or only the address after them.
    let one = |line: &str| {
        let (commit, from) = (line.split('\t').next()?, line.split('\t').nth(2)?);
        Some((commit.to_owned(), from.rsplit_once("' of ").map_or(from, |(_, from)| from).to_owned()))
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
        let says = fs::read_to_string(its).map_err(|error| why(its, &error))?;
        let Some(path) = says.strip_prefix("gitdir: ") else { return Ok(Git::Nothing) };
        // The one of a packed source names a place beside it, which it came without.
        is_beside = !path.starts_with('/') && !path.contains("worktrees/");
        named = its.with_file_name("").join(path.trim_end_matches(['\r', '\n']));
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
    let leads_back = |file: &Path| {
        let says = fs::read_to_string(file).ok()?;
        let its = fs::canonicalize(file.with_file_name("").join(says.strip_prefix("gitdir: ")?.trim_end_matches('\n'))).ok()?;
        Some(its.starts_with(git))
    };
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
