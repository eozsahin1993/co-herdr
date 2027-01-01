//! The folders for temporary files that a topic's sessions leave behind, such as copies of the repository that they tried something in, each
//! with its build. Once the worktree is gone nothing says whose they are, so that is written down before, and stays until they are gone too.
//!
//! Only what surely belongs to those sessions goes, by the agent's own record of them, and nothing that is still in use or has something
//! that is nowhere else. In any doubt it stays, and somebody is told.

use super::{known, Place, Sum};
use crate::agents;
use crate::ask::git::{At, Stray};
use crate::ask::lock::locked;
use crate::ask::{pause, processes, turns, Failed, Result, Why};
use crate::shared::kept::One;
use crate::shared::turn::{Its, Notes};
use crate::sweep::logic::{Cleared, Left, Only, Stays, Tree};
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
    /// What is nowhere else but in the temporary folders of its sessions. Of one that can't be read, nothing: that one stays anyway.
    pub fn only_there(&self, tree: &Tree) -> Result<Vec<Only>> {
        let trees = trees(tree);
        let all = folders(&talks(&agents_in(tree)?), &trees);
        let elsewhere = Elsewhere { repo: &self.repo.common, trees: &trees, head: None, all: OnceCell::new() };
        Ok(all.iter().flat_map(|folder| only_in(folder, &all, &elsewhere, false).unwrap_or_default()).collect())
    }

    /// What to keep in mind of it: whose folders go with it, and that the user agreed to lose this. Also says which there are of sessions
    /// that began in that worktree, and that none of its agents is known to have had.
    pub fn goes_with(&self, tree: &Tree, head: &str, agreed: &[Only]) -> Result<(Left, Vec<String>)> {
        read()?; // whoever can't read it can't add to it either
        let (trees, talks) = (trees(tree), talks(&agents_in(tree)?));
        let mut others = agents::seen(None).talks_in(Path::new(&trees[1]));
        others.retain(|talk| !talks.contains(talk));
        let left = Left {
            id: Some(format!("{} {:.3}", tree.space, now())),
            repo: Some(self.repo.common.clone()),
            label: Some(tree.label.clone()),
            head: Some(head.to_owned()),
            agreed: agreed.iter().map(Only::key).collect(),
            talks,
            ..Left::default()
        };
        let strange = folders(&others, &trees).iter().map(|folder| shown(folder)).collect();
        Ok((Left { trees, ..left }, strange))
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
        let mut all: Vec<Left> = read()?.into_iter().filter(is_ours).collect();
        if all.iter().any(stayed) {
            change(|all| all.retain(|left| !(is_ours(left) && stayed(left))))?;
            all.retain(|left| !stayed(left));
        }
        Ok(all)
    }

    /// Deletes those of its folders that may go by now.
    pub fn clear(&self, left: &Left) -> Result<Cleared> {
        // A conversation can go on in another topic.
        let others = talks(&turns::all(Path::new(&self.repo.common), &HashSet::new()));
        let (go_on, talks): (Vec<String>, Vec<String>) = left.talks.iter().cloned().partition(|talk| others.contains(talk));
        let (go_on, mut waiting) = (folders(&go_on, &left.trees), folders(&talks, &left.trees));
        waiting.retain(|folder| !go_on.contains(folder));
        let all = [go_on.clone(), waiting.clone()].concat();
        let head = left.head.as_deref().filter(|head| !head.is_empty());
        let elsewhere = Elsewhere { repo: &self.repo.common, trees: &left.trees, head, all: OnceCell::new() };

        let mut cleared = Cleared::default();
        let mut stays = |folder: &Path, why: Stays| cleared.stays.push((shown(folder), why));
        go_on.iter().for_each(|folder| stays(folder, Stays::Unsure("its conversation goes on in another worktree".to_owned())));
        let mut looks = (ENDS - (now() - left.gone.unwrap_or_default())).clamp(0.0, ENDS) as u32;
        while !waiting.is_empty() {
            let used = Used::now();
            for folder in mem::take(&mut waiting) {
                match goes(&folder, &all, &elsewhere, &left.agreed, &used) {
                    Ok(freed) => cleared.freed = Some(cleared.freed.unwrap_or_default() + freed),
                    Err(Stays::Runs | Stays::Open) if looks > 0 => waiting.push(folder),
                    Err(why) => stays(&folder, why),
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

/// The conversations that these agents have had in their worktrees.
fn talks(agents: &[Its]) -> Vec<String> {
    let records =
        known(agents).into_iter().filter_map(|(_, notes)| if let Notes::Some(record) = notes { Some(record) } else { None });
    records.flat_map(|record| record.sessions_before.into_iter().chain(record.session)).filter(|talk| !talk.is_empty()).collect()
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

fn read() -> Result<Vec<Left>> {
    let failed = |why: String| Failed::new(shown(&file()), Why::Broken(why));
    let text = match fs::read(file()) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(vec![]),
        text => text.map_err(|error| failed(error.to_string()))?,
    };
    let all: Vec<serde_json::Value> = serde_json::from_slice(&text).map_err(|error| failed(error.to_string()))?;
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
) -> std::result::Result<u64, Stays> {
    used.leaves(folder)?;
    let mut only = only_in(folder, all, elsewhere, true).map_err(Stays::Unsure)?;
    only.retain(|one| !agreed.contains(&one.key()));
    if !only.is_empty() {
        return Err(Stays::Only(only));
    }
    let freed = size(folder).map_err(Stays::Unsure)?;
    // Once more, as all of that can take a while.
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

/// The commits and the changed files that are in a repository there and nowhere else. One that was only made up there, to try something, has
/// nothing in common with the project, nor a remote outside of these folders: what is in it is as temporary as any other file there.
/// Fails if that can't be told. `opens`: also looks where the user is locked out, by letting them in.
fn only_in(folder: &Path, all: &[PathBuf], elsewhere: &Elsewhere, opens: bool) -> Told<Vec<Only>> {
    let inside = look(folder, opens)?;
    let (mut only, mut real) = (vec![], HashSet::new());
    for git in &inside.repos {
        if let Some(tree) = worktrees(git)?.into_iter().find(|tree| !tree.starts_with(folder)) {
            return Err(format!("{} is a worktree of {}", tree.display(), git.display()));
        }
        if let Some(commits) = commits_only_in(git, all, elsewhere)? {
            only.extend(commits.into_iter().map(|what| Only { repo: shown(top(git)), what, state: String::new() }));
            real.insert(git.as_path());
        }
    }
    for (tree, git) in &inside.trees {
        let common = common(git)?;
        if !common.starts_with(folder) {
            return Err(format!("{} is a worktree of {}", tree.display(), common.display()));
        }
        if !real.contains(common.as_path()) {
            continue;
        }
        for change in Stray(text(git)?).uncommitted(text(tree)?).map_err(|failed| failed.to_string())? {
            let state = state(&tree.join(&change.name))?;
            only.push(Only { repo: shown(tree), what: change.line, state });
        }
    }
    Ok(only)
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
    let began = cloned_at(git);
    let but: Vec<&str> = began.as_deref().into_iter().chain(elsewhere.head).filter(|commit| stray.has_commit(commit)).collect();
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
}

/// Looks through all of it, and follows no link. Fails if a part of it can't be read, is another user's, or another disk.
fn look(folder: &Path, opens: bool) -> Told<Inside> {
    let own = fs::symlink_metadata(folder).map_err(|error| why(folder, &error))?;
    let mut inside = Inside::default();
    let mut todo = vec![folder.to_owned()];
    while let Some(at) = todo.pop() {
        if opens {
            let_in(&at).map_err(|error| why(&at, &error))?;
        }
        let mut parts = 0;
        for one in fs::read_dir(&at).map_err(|error| why(&at, &error))? {
            let one = one.map_err(|error| why(&at, &error))?;
            let (name, path) = (one.file_name(), one.path());
            let kind = one.file_type().map_err(|error| why(&path, &error))?;
            if kind.is_dir() {
                let about = one.metadata().map_err(|error| why(&path, &error))?;
                if (about.dev(), about.uid()) != (own.dev(), own.uid()) {
                    return Err(format!("{} is another disk or another user's", path.display()));
                }
                todo.push(path.clone());
            }
            if name == ".git" {
                let git = if kind.is_file() { leads_to(&path)? } else { fs::canonicalize(&path).ok() };
                // One that leads to nothing, as in the packed source of a program, has nothing of git's.
                inside.trees.extend(git.filter(|git| git.join("HEAD").exists()).map(|git| (at.clone(), git)));
            }
            parts += usize::from(name == "HEAD" || kind.is_dir() && (name == "objects" || name == "refs"));
        }
        if parts == 3 {
            inside.repos.push(at);
        }
    }
    Ok(inside)
}

/// Only folders are changed for that: a file there can be the same one as elsewhere.
fn let_in(folder: &Path) -> io::Result<()> {
    let mode = fs::symlink_metadata(folder)?.permissions().mode();
    if mode & 0o700 == 0o700 {
        return Ok(());
    }
    fs::set_permissions(folder, fs::Permissions::from_mode(mode | 0o700))
}

/// The git folder that such a file names, if it's there.
fn leads_to(file: &Path) -> Told<Option<PathBuf>> {
    let says = fs::read_to_string(file).map_err(|error| why(file, &error))?;
    let path = says.strip_prefix("gitdir: ").map(|path| file.with_file_name("").join(path.trim_end_matches(['\r', '\n'])));
    Ok(path.and_then(|path| fs::canonicalize(path).ok()))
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

/// The other worktrees of a repository that are there.
fn worktrees(git: &Path) -> Told<Vec<PathBuf>> {
    let all = match fs::read_dir(git.join("worktrees")) {
        Err(error) if is_nothing(&error) => return Ok(vec![]),
        all => all.map_err(|error| why(git, &error))?,
    };
    let its = all.flatten().filter_map(|one| {
        let says = fs::read_to_string(one.path().join("gitdir")).ok()?;
        fs::canonicalize(one.path().join(says.trim_end_matches('\n')).parent()?).ok()
    });
    Ok(its.collect())
}

/// What people call it: the folder with its files, if it has one.
fn top(git: &Path) -> &Path {
    git.parent().filter(|_| git.ends_with(".git")).unwrap_or(git)
}

fn text(path: &Path) -> Told<&str> {
    path.to_str().ok_or_else(|| format!("{}: its name is no text", path.display()))
}
