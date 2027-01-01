//! What is only in the temporary folders of a topic's sessions: the commits and the changed files that would be gone with them.
//!
//! A commit is elsewhere too if a repository that stays has it, or if it came over the network. What a clone itself says of that can be
//! long out of date, so all that is on this computer is asked. In any doubt it counts as only there, or as what can't be told.

use super::Sum;
use crate::ask::git::{Change, Did, Stray};
use crate::ask::{Failed, Result};
use crate::sweep::logic::Only;
use crate::system::is_nothing;
use sha2::{Digest, Sha256};
use std::cell::OnceCell;
use std::collections::{HashMap, HashSet};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Component, Path, PathBuf};
use std::time::UNIX_EPOCH;
use std::{fs, io};

/// What was found, or in words why that can't be told.
pub type Told<T> = std::result::Result<T, String>;

pub fn why(path: &Path, error: &io::Error) -> String {
    format!("{}: {error}", path.display())
}

pub fn shown(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

/// What tells whether something is elsewhere too.
pub struct Elsewhere<'a> {
    /// The git folder of the project's repository, which also has all that was committed in the topic's worktree.
    pub project: &'a str,
    /// Where that worktree is or was.
    pub trees: &'a [String],
    /// The commit that it's at or was, and then all that it had been at before. Once it's gone, and squashed into one, nothing in the
    /// project leads to them, but they are no loss.
    pub commits: &'a [String],
    /// The folders of the topic's sessions, which all go, also those that are gone.
    pub all: &'a [PathBuf],
}

/// Where a repository has commits from.
enum Source {
    /// From another computer, which nobody asks: what came from there is there.
    Network,
    /// From the one with that git folder, which stays. What is in there can be looked up.
    Stays(PathBuf),
    /// The same, but it's in these folders too.
    Goes(PathBuf),
    /// From one that isn't there any more, or that goes with the worktree. `was_here`: it was in these folders.
    Gone { was_here: bool },
}

/// How they came from there.
enum How {
    /// It's a remote, and under these names it keeps what that one had. `cloned`: it can be the one that it was cloned from.
    Remote { name: String, kept: Vec<String>, cloned: bool },
    /// It was cloned, at that time and with that commit. With a tag, as in `git clone --branch v1 --depth 1`, no branch has that one.
    Cloned { commit: String, when: i64 },
    /// This one came with its last fetch. One that was asked for by its number has no other name.
    Fetched(String),
}

impl Elsewhere<'_> {
    fn source(&self, address: &str, from: &Path) -> Source {
        let Some(path) = on_this_computer(address) else { return Source::Network };
        let path = from.join(path);
        // By the words, as it can be gone.
        let mut plain = PathBuf::new();
        for part in path.components() {
            match part {
                Component::ParentDir => drop(plain.pop()),
                Component::CurDir => {}
                part => plain.push(part),
            }
        }
        match git_at(&path) {
            Some(git) if self.folder_of(&git).is_some() => Source::Goes(git),
            Some(git) if !self.trees.iter().any(|tree| git.starts_with(tree)) => Source::Stays(git),
            _ => Source::Gone { was_here: self.folder_of(&plain).is_some() },
        }
    }

    fn folder_of(&self, path: &Path) -> Option<&PathBuf> {
        self.all.iter().find(|one| path.starts_with(one))
    }

    /// All that a repository says of where its commits came from.
    fn sources(&self, git: &Path) -> Told<Vec<(Source, How)>> {
        let failed = |failed: Failed| format!("{}: {failed}", git.display());
        let stray = Stray::found(text(git)?);
        let (remotes, log) = (stray.remotes().map_err(failed)?, stray.log().map_err(failed)?);
        let mut all = vec![];
        for (n, remote) in remotes.into_iter().enumerate() {
            let sources = remote.addresses.iter().map(|address| self.source(address, top(git)));
            let (afar, here): (Vec<_>, Vec<_>) = sources.partition(|source| matches!(source, Source::Network));
            // What was pushed to one of them is under the same names.
            let kept = if here.is_empty() { remote.kept } else { vec![] };
            let (name, cloned) = (remote.name, n == 0);
            all.extend(here.into_iter().map(|from| (from, How::Remote { name: name.clone(), kept: vec![], cloned })));
            all.extend(afar.into_iter().next().map(|from| (from, How::Remote { name, kept, cloned })));
        }
        let others = cloned(&log).into_iter().chain(git_folders(git).into_iter().flat_map(|git| fetched(&git)));
        all.extend(others.map(|(address, how)| (self.source(&address, top(git)), how)));
        Ok(all)
    }

    /// Whether a repository was only made up in these folders, to try something: it began after the session did, without a commit of the
    /// project or any from outside. What is in it is as temporary as any other file there. `seen`: those that led to it.
    fn is_made_up(&self, git: &Path, seen: &mut HashSet<PathBuf>) -> Told<bool> {
        if !seen.insert(git.to_owned()) {
            return Ok(true);
        }
        let failed = |failed: Failed| format!("{}: {failed}", git.display());
        let first = Stray::found(text(git)?).first_commits().map_err(failed)?;
        // One that somebody has copied there is older. Some ways to copy set back when the folder itself was made.
        let began = self.began(git);
        if !first.iter().all(|(_, when)| began.is_some_and(|began| *when >= began)) {
            return Ok(false);
        }
        let first: Vec<&str> = first.iter().map(|(commit, _)| commit.as_str()).collect();
        if Stray::known(self.project).has(&first, "commit").map_err(failed)?.contains(&true) {
            return Ok(false);
        }
        for (source, _) in self.sources(git)? {
            match source {
                Source::Goes(other) if self.is_made_up(&other, seen)? => {}
                // Of a shallow one nobody can tell any more what it began with.
                Source::Gone { was_here: true } if !git.join("shallow").exists() => {}
                _ => return Ok(false),
            }
        }
        Ok(true)
    }

    /// When the session did that this is in the folder of.
    fn began(&self, path: &Path) -> Option<i64> {
        self.folder_of(path).and_then(|folder| born(folder).max(folder.parent().and_then(born)))
    }

    /// The other ones of the folders that something in this one came from, and that it doesn't work or can't be judged without.
    pub fn needs(&self, folder: &Path) -> Vec<PathBuf> {
        self.needed(folder, &look(folder, self.project))
    }

    fn needed(&self, folder: &Path, inside: &Inside) -> Vec<PathBuf> {
        let can_lend = |one: &&PathBuf| {
            let its = look(one, self.project);
            *one != folder && !(its.repos.is_empty() && its.half.is_empty() && its.unsure.is_empty())
        };
        let any = OnceCell::new();
        let from = |git: &PathBuf| match self.sources(git).and_then(|sources| Ok((sources, files_at(git)?))) {
            Ok((sources, files)) => {
                let from =
                    sources.into_iter().filter_map(|(from, _)| if let Source::Goes(git) = from { Some(git) } else { None });
                from.chain(lent(git)).chain(files).filter_map(|from| self.folder_of(&from).cloned()).collect::<Vec<_>>()
            }
            // Of one that can't be asked nobody can tell: it can be any of them that has a repository.
            Err(_) if can_keep_it_anywhere(git) => self.all.to_vec(),
            Err(_) => {
                let any = any.get_or_init(|| self.all.iter().filter(can_lend).cloned().collect::<Vec<_>>());
                let lent = lent(git).into_iter().filter_map(|from| self.folder_of(&from).cloned());
                any.iter().cloned().chain(lent).collect()
            }
        };
        // Something can be where nobody could look.
        let hidden = self.all.iter().filter(|_| inside.is_hidden).cloned();
        let all = inside.repos.iter().flat_map(from).chain(hidden);
        all.filter(|from| from != folder).collect()
    }

    /// Looks at all of it, whatever can't be told of a part: the user has to know of the rest.
    pub fn only_in(&self, folder: &Path) -> Found {
        let inside = look(folder, self.project);
        let needs = self.needed(folder, &inside);
        let Inside { repos, half, mut trees, copies, lost, mut known, unsure, .. } = inside;
        let mut found = Found { unsure, needs, ..Found::default() };
        let (mut passed, mut made_up, mut odd) = (HashSet::new(), HashSet::new(), HashSet::new());
        // Files can be in a place that only the settings of a repository name.
        let (mut far, mut outside, mut nowhere) = (vec![], vec![], HashSet::new());
        for git in &repos {
            match files_at(git) {
                Ok(Some(at)) if !at.is_dir() => drop(nowhere.insert(git)),
                Ok(Some(at)) if at.starts_with(folder) => {
                    let its = Some((at, git.clone())).filter(|one| !trees.contains(one));
                    far.extend(its.filter(|(at, _)| !is_replaced(at, git, &trees)));
                }
                // It's in use there, or that one goes too.
                Ok(Some(at)) => {
                    found.unsure.push(format!("{}: its files are in {}", git.display(), at.display()));
                    outside.push((at, git.clone()));
                }
                Ok(None) => {}
                // Of one without a plain name it's said below, and of one with odd settings too.
                Err(why) if text(git).is_ok_and(|git| Stray::found(git).is_harmless().is_ok()) => found.unsure.push(why),
                Err(_) => {}
            }
        }
        let mut trees_of: HashMap<PathBuf, Vec<&Path>> = HashMap::new();
        for (tree, git) in trees.iter().chain(&far).chain(&outside) {
            trees_of.entry(git.clone()).or_default().push(tree);
        }
        nowhere.extend(repos.iter().filter(|git| !trees_of.contains_key(*git)));
        // What is ignored where only the settings of one say that its files are is no package of a build.
        let around = trees.iter().map(|(tree, git)| (tree, text(git).map(Stray::found)));
        let around = around.chain(copies.iter().map(|copy| (copy, Ok(Stray::known(self.project)))));
        let (all, mut own_files) = (repos.iter().chain(&half).collect::<Vec<_>>(), HashSet::new());
        for (tree, git) in around {
            let Ok(git) = git else { continue };
            let [these, files] = self.passed_over(tree, &git, &all, &trees_of);
            passed.extend(these);
            own_files.extend(files);
        }
        known.extend(far.iter().map(|(at, _)| at.clone()));
        trees.extend(far);
        // Of what such a one has lost, the clone around it says it.
        let half = half.iter().filter(|one| !own_files.contains(*one));
        found.unsure.extend(half.map(|one| format!("{}: git can't read that", one.display())));
        for git in &repos {
            let worktrees = worktrees(git).unwrap_or_else(|why| found.cant_tell(why));
            if let Some(tree) = worktrees.iter().find(|tree| !tree.starts_with(folder)) {
                found.unsure.push(format!("{} is a worktree of {}", tree.display(), git.display()));
            }
            if passed.contains(git) {
                continue;
            }
            let only = |(commit, line): (String, String)| {
                let what = format!("{} {line}", commit.get(..7).unwrap_or(&commit));
                Only { repo: shown(top(git)), what, state: String::new() }
            };
            match self.commits_only_in(git, &[]) {
                Ok(Some(commits)) => found.only.extend(commits.into_iter().map(only)),
                Ok(None) => {
                    passed.insert(git.clone());
                    made_up.insert(git.clone());
                }
                Err(why) => {
                    found.unsure.push(why);
                    odd.extend(text(git).ok().filter(|git| Stray::found(git).is_harmless().is_err()).map(|_| git));
                }
            }
        }
        // Somebody has moved one of the two, or has named both only to git. But that of a submodule is left there when its folder goes.
        let is_judged = |git: &PathBuf| passed.contains(git) || own_files.contains(git);
        let nowhere = repos.iter().filter(|git| nowhere.contains(git) && !is_judged(git) && outer_of(git).is_none());
        let nowhere = nowhere.filter(|git| fs::symlink_metadata(git.join("index")).is_ok());
        found.unsure.extend(nowhere.map(|git| format!("{}: nobody can tell where its files are", git.display())));
        // What is new in these, git says of the clone that they're in. But not of one that was made up, which nobody asks.
        let is_asked = |git: &PathBuf| !common(git).is_ok_and(|git| made_up.contains(&git));
        let asked = trees.iter().map(|(tree, git)| (tree, is_asked(git))).chain(copies.iter().map(|copy| (copy, true)));
        let asked: Vec<(&PathBuf, bool)> = asked.collect();
        for at in &lost {
            let around = asked.iter().filter(|(tree, _)| at.starts_with(tree));
            let innermost = around.max_by_key(|(tree, is_asked)| (tree.components().count(), *is_asked));
            if innermost.is_some_and(|(_, is_asked)| *is_asked) {
                continue;
            }
            if is_written_since(at, self.began(at)).unwrap_or_else(|why| found.cant_tell(why)) {
                let state = state(at).unwrap_or_else(|why| found.cant_tell(why));
                found.only.push(Only { repo: shown(at), what: "files of a repository that isn't there".to_owned(), state });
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
                // Of one with odd settings it's said already.
                Ok(common) if passed.contains(&common) || odd.contains(&common) => {}
                Ok(_) => match text(git).and_then(|git| Ok((git, text(tree)?))) {
                    Ok((its, at)) => {
                        found.add_files(tree, Stray::found(its).uncommitted(at), false, self.project, &known);
                        // Commits that aren't there yet, or changes that were put aside for that, have no other name.
                        for name in
                            ["rebase-merge", "rebase-apply", "MERGE_AUTOSTASH"].iter().filter(|name| git.join(name).exists())
                        {
                            let state = state(&git.join(name)).unwrap_or_else(|why| found.cant_tell(why));
                            found.only.push(Only { repo: shown(tree), what: format!("git isn't through there: {name}"), state });
                        }
                    }
                    Err(why) => found.unsure.push(why),
                },
            }
        }
        // What git itself would say in such a copy goes by the worktree that it was made from: that can have gone on since then, or be gone.
        // The project says what is new there, and the topic's commit what else it has. That can be a file that is ignored but for that.
        for copy in &copies {
            let (project, commit) = (Stray::known(self.project), self.commits.first());
            match text(copy) {
                Ok(at) => {
                    let all = project.uncommitted(at).and_then(|mut all| {
                        let known = commit.map_or(Ok(vec![]), |commit| project.files_of(commit))?;
                        let seen: HashSet<String> = all.iter().map(|one| one.name.clone()).collect();
                        // Of a link git has said it: what it leads to is none of it.
                        let is_file = |name: &String| fs::symlink_metadata(copy.join(name)).is_ok_and(|about| about.is_file());
                        let more = known.into_iter().filter(|name| !seen.contains(name) && is_file(name));
                        all.extend(more.map(|name| Change { line: name.clone(), name, added: vec![] }));
                        Ok(all)
                    });
                    found.add_files(copy, all, true, self.project, &known);
                }
                Err(why) => found.unsure.push(why),
            }
        }
        found
    }

    /// Those in that clone or copy that git passes over there, as the packages that a build has got. They go like other files that it ignores,
    /// as they do with the topic's own worktree. But not one with a commit of the project or one that was made in it, or with files elsewhere.
    /// Then all those that are files of the clone themselves.
    fn passed_over(
        &self,
        tree: &Path,
        its: &Stray,
        all: &[&PathBuf],
        trees_of: &HashMap<PathBuf, Vec<&Path>>,
    ) -> [Vec<PathBuf>; 2] {
        let is_within = |at: &Path| at.starts_with(tree) && at != tree;
        let trees = |git: &PathBuf| trees_of.get(git).into_iter().flatten().copied();
        let is_inner = |git: &&&PathBuf| is_within(top(git)) && !git.starts_with(tree.join(".git")) && trees(git).all(is_within);
        let inner: Vec<&PathBuf> = all.iter().filter(is_inner).copied().collect();
        let names = inner.iter().flat_map(|git| [top(git)].into_iter().chain(trees(git))).filter_map(Path::to_str);
        let (Some(at), names) = (tree.to_str(), names.collect::<Vec<_>>()) else { return Default::default() };
        if names.is_empty() {
            return Default::default();
        }
        // Where git can't tell, each is looked at.
        let [ignored, files] = its.passes_over(at, &names).unwrap_or_default();
        let is_ignored = |at: &Path| at.to_str().is_some_and(|at| ignored.contains(&at));
        let is_files = |git: &&PathBuf| top(git).to_str().is_some_and(|name| files.contains(&name));
        // What a shallow one begins with can be any commit.
        let is_whole = |git: &Path| !git.join("shallow").exists();
        let is_another = |git: &PathBuf| match text(git).map(|git| Stray::found(git).first_commits()) {
            _ if !is_whole(git) || !is_whole(Path::new(self.project)) || git_folders(git).len() > 1 => false,
            Ok(Ok(first)) => {
                let first: Vec<&str> = first.iter().map(|(commit, _)| commit.as_str()).collect();
                Stray::known(self.project).has(&first, "commit").is_ok_and(|its| !its.contains(&true))
            }
            // In a copy of the worktree one can have its commits from there. It was looked at when that was there still.
            _ => borrows(git).iter().any(|from| !from.exists() && self.trees.iter().any(|tree| from.starts_with(tree))),
        };
        let is_untouched = |its: &str, git: &Path| Stray::found(its).was_worked_in(top(git) == git).is_ok_and(|was| !was);
        let is_passed = |git: &&PathBuf| match git.to_str() {
            Some(its) if is_ignored(top(git)) => trees(git).all(is_ignored) && is_untouched(its, git) && is_another(git),
            // Of what is new in there, the clone around it says that it isn't committed.
            Some(_) => is_files(git) && is_another(git),
            None => false,
        };
        [
            inner.iter().filter(|git| is_passed(git)).map(|git| (*git).clone()).collect(),
            inner.iter().filter(|git| is_files(git)).map(|git| (*git).clone()).collect(),
        ]
    }

    /// The commits that are only in that repository, each with its first line. None if it's one that was made up there.
    /// `on`: those that are being looked at already, as two can have something from each other.
    fn commits_only_in(&self, git: &Path, on: &[&Path]) -> Told<Option<Vec<(String, String)>>> {
        let objects = git.join("objects");
        let objects = fs::canonicalize(&objects).map_err(|error| why(&objects, &error))?;
        if self.folder_of(&objects).is_none() {
            // They stay, but after a while git deletes those there that it knows no name for.
            return Err(format!("{}: its commits are in {}", top(git).display(), objects.display()));
        }
        if self.is_made_up(git, &mut HashSet::new())? {
            return Ok(None);
        }
        let sources = self.sources(git)?;
        let is_from_afar = |(from, _): &(Source, How)| matches!(from, Source::Network);
        if !sources.is_empty() && sources.iter().all(is_from_afar) && is_as_cloned(git) {
            return Ok(Some(vec![]));
        }
        let (stray, failed) = (Stray::found(text(git)?), |failed: Failed| format!("{}: {failed}", git.display()));
        let log = stray.log().map_err(failed)?;
        // Then the names of its first remote can be from before that got the address of another one.
        let is_from_here = |(from, how): &(Source, How)| matches!(how, How::Cloned { .. }) && !matches!(from, Source::Network);
        let is_from_here = sources.iter().any(is_from_here);
        let (mut kept, mut came, mut remotes) = (vec![], vec![], vec![]);
        let (mut others, mut beside) = (vec![self.project.to_owned()], vec![]);
        for (from, how) in &sources {
            match (from, how) {
                (Source::Stays(other), _) => others.push(shown(other)),
                (Source::Goes(other), _) if other != git && !on.contains(&other.as_path()) => beside.push(other),
                (Source::Network, How::Remote { name, kept: names, cloned }) if !(*cloned && is_from_here) => {
                    kept.extend(names.iter().map(String::as_str));
                    // Without any it can be one on this computer that only pushes to another one.
                    remotes.extend((!names.is_empty()).then_some(name.as_str()));
                }
                (Source::Network, How::Fetched(commit)) => came.push(commit.clone()),
                (Source::Network, How::Cloned { commit, when }) => {
                    came.push(commit.clone());
                    came.extend(stray.tagged_before(*when).map_err(failed)?);
                }
                _ => {}
            }
        }
        // By a name of its own, as for a pull request. What isn't surely the address of another computer isn't taken for one.
        let is_address = |from: &str| from.contains("://") || from.split_once(':').is_some_and(|(host, _)| host.contains('@'));
        let is_afar = |from: &str| remotes.contains(&from) || is_address(from) && on_this_computer(from).is_none();
        came.extend(log.iter().filter(|did| did.from().is_some_and(is_afar)).map(|did| did.commit.clone()));
        // A tag can have a name of its own, which isn't that of its commit.
        let came: Vec<String> = came.iter().map(|one| format!("{one}^{{commit}}")).collect();
        let there = stray.has(&came.iter().map(String::as_str).collect::<Vec<_>>(), "commit").map_err(failed)?;
        let came: Vec<String> = came.into_iter().zip(there).filter(|(_, there)| *there).map(|(commit, _)| commit).collect();
        let mut commits = commits_in(git, &kept, &came)?;
        // By its logs. What was copied along with it is older than its folder.
        let born = born(git);
        let made_here = log.iter().filter(|did| did.was_made() && born.is_none_or(|born| did.when >= born));
        let made_here: HashSet<&str> = made_here.map(|did| did.commit.as_str()).collect();
        others.sort();
        others.dedup();
        let mut only_looked_at = HashSet::new();
        for other in others {
            if let Some(from) = lent(Path::new(&other)).iter().find(|from| self.folder_of(from).is_some()) {
                return Err(format!("{other} has something from {}", from.display()));
            }
            let all: Vec<&str> = commits.iter().map(|(commit, _)| commit.as_str()).collect();
            let there = Stray::known(&other).has(&all, "commit").map_err(failed)?;
            if !there.contains(&true) {
                continue;
            }
            // One that nothing leads to there goes too, after a while. That is fine if it came from there, and somebody has dropped it since
            // then. But it can also have been fetched from here, only to look at it.
            let led_to =
                Stray::known(&other).all_commits(if other == self.project { self.commits } else { &[] }).map_err(failed)?;
            let mut there = there.into_iter();
            commits.retain(|(commit, _)| {
                let (is_there, is_left) =
                    (there.next() == Some(true), made_here.contains(commit.as_str()) && !led_to.contains(commit));
                if is_there && is_left {
                    only_looked_at.insert(commit.clone());
                }
                !is_there || is_left
            });
        }
        // One beside it goes too. But what is no loss there is none here, as in the copies that a build makes of a clone of its own. Only that
        // one can't know that a commit was made here.
        beside.sort();
        beside.dedup();
        for other in beside {
            if commits.is_empty() {
                break;
            }
            if let Ok(Some(only)) = self.commits_only_in(other, &[on, &[git]].concat()) {
                let only: HashSet<String> = only.into_iter().map(|(commit, _)| commit).collect();
                let known = commits_in(other, &[], &[])?.into_iter().map(|(commit, _)| commit);
                let known: HashSet<String> = known.filter(|commit| !only.contains(commit)).collect();
                commits.retain(|(commit, _)| !known.contains(commit) || only_looked_at.contains(commit));
            }
        }
        Ok(Some(commits))
    }
}

/// The path, if that address leads to this computer. Of a server on it nobody knows the path.
fn on_this_computer(address: &str) -> Option<&str> {
    const NOWHERE: &str = "/dev/null";
    let host = match address.split_once("://") {
        Some(("file", path)) => return Some(path),
        Some((_, rest)) => rest.split('/').next().unwrap_or_default(),
        // As in git@github.com:example/app.git.
        None => match address.split_once(':').filter(|(host, _)| !host.contains('/')) {
            Some((host, _)) => host,
            None => return Some(address),
        },
    };
    let host = host.rsplit('@').next().unwrap_or_default().trim_start_matches('[');
    let is_here = ["localhost", "127.", "::1", "0.0.0.0"].iter().any(|here| host.starts_with(here));
    is_here.then_some(NOWHERE)
}

/// When it was made, in whole seconds.
fn born(path: &Path) -> Option<i64> {
    let born = fs::metadata(path).ok()?.created().ok()?;
    Some(born.duration_since(UNIX_EPOCH).ok()?.as_secs() as i64)
}

/// What was found in a folder.
#[derive(Default)]
pub struct Found {
    /// The commits and the changed files that are there and nowhere else.
    pub only: Vec<Only>,
    /// What can't be told, in words. With any of that the folder stays.
    pub unsure: Vec<String>,
    /// The other ones of these folders that something in it came from.
    pub needs: Vec<PathBuf>,
}

impl Found {
    /// Of these files there, those that the project doesn't have like that, under any name. And what was added of them, but not in a copy:
    /// it has no index of its own.
    /// `known`: the folders with files of a repository that are looked at by themselves.
    fn add_files(&mut self, tree: &Path, all: Result<Vec<Change>>, is_copy: bool, project: &str, known: &HashSet<PathBuf>) {
        let failed = |failed: Failed| format!("{}: {failed}", tree.display());
        let (mut new, mut files, mut added) = (vec![], vec![], vec![]);
        for Change { line, name, added: its } in all.map_err(failed).unwrap_or_else(|why| self.cant_tell(why)) {
            let (is_new, line) = (line.starts_with("??"), if is_copy { name.clone() } else { line });
            added.extend(its.into_iter().filter(|_| !is_copy).map(|its| (its, line.clone())));
            let (file, is_plain) = (tree.join(&name), !name.contains(['\n', '\r', '\u{fffd}']));
            match fs::symlink_metadata(&file) {
                // Git takes it for a repository of its own. If it isn't looked at as one, nobody has said yet what is in there.
                Ok(about) if about.is_dir() => new.extend((!known.contains(&file) && has_any(&file)).then_some((file, line))),
                Ok(about) if about.is_symlink() && is_new => {} // it has nothing of its own
                Ok(about) if about.is_file() && is_plain => files.push((file, line)),
                Err(error) if is_nothing(&error) && is_plain => {}
                _ => new.push((file, line)),
            }
        }
        // Those that nobody can look up count as new.
        let mut look_up = |all: &[String], has: &dyn Fn(&[&str]) -> Result<Vec<bool>>| {
            has(&all.iter().map(String::as_str).collect::<Vec<_>>()).map_err(failed).unwrap_or_else(|why| {
                self.unsure.push(why);
                vec![false; all.len()]
            })
        };
        let paths: Vec<String> = files.iter().map(|(file, _)| shown(file)).collect();
        let there = look_up(&paths, &|all| Stray::known(project).has_files(all));
        new.extend(files.into_iter().zip(there).filter(|(_, there)| !there).map(|(file, _)| file));
        let names: Vec<String> = added.iter().map(|(its, _)| its.clone()).collect();
        let there = look_up(&names, &|all| Stray::known(project).has(all, "blob"));
        for (file, what) in new {
            let state = state(&file).unwrap_or_else(|why| self.cant_tell(why));
            self.only.push(Only { repo: shown(tree), what, state });
        }
        for ((state, line), _) in added.into_iter().zip(there).filter(|(_, there)| !there) {
            self.only.push(Only { repo: shown(tree), what: format!("{line}, as it was added"), state });
        }
    }

    fn cant_tell<T: Default>(&mut self, why: String) -> T {
        self.unsure.push(why);
        T::default()
    }
}

/// The git folders that a repository has names in: its own, and that of each worktree of it, which can be in the middle of something.
fn git_folders(git: &Path) -> Vec<PathBuf> {
    let others = fs::read_dir(git.join("worktrees")).into_iter().flatten().flatten().map(|one| one.path());
    [git.to_owned()].into_iter().chain(others.filter(|one| one.join("HEAD").exists())).collect()
}

/// As `Stray::commits`, of all of those.
fn commits_in(git: &Path, kept: &[&str], came: &[String]) -> Told<Vec<(String, String)>> {
    let (mut all, mut seen) = (vec![], HashSet::new());
    for git in git_folders(git) {
        let its = Stray::found(text(&git)?).commits(kept, came).map_err(|failed| format!("{}: {failed}", git.display()))?;
        all.extend(its.into_iter().filter(|(commit, _)| seen.insert(commit.clone())));
    }
    Ok(all)
}

/// Whether nothing was pushed or fetched into a bare clone since it was made: git writes all commits into one file then, all names into
/// another one, and HEAD last. When it packs them anew, the commits are the last ones.
fn is_as_cloned(git: &Path) -> bool {
    fn is_empty(folder: &Path) -> bool {
        let all = fs::read_dir(folder).and_then(|all| all.collect::<io::Result<Vec<_>>>());
        all.is_ok_and(|all| all.iter().all(|one| one.file_type().is_ok_and(|kind| kind.is_dir()) && is_empty(&one.path())))
    }
    let when = |name: &str| fs::symlink_metadata(git.join(name)).map(|about| (about.mtime(), about.mtime_nsec()));
    let (Ok(settings), Ok(names), Ok(head)) = (when("config"), when("packed-refs"), when("HEAD")) else { return false };
    let all = |folder: &str| fs::read_dir(git.join(folder)).into_iter().flatten().flatten().map(|one| one.file_name());
    let packs: Vec<_> = all("objects/pack").filter(|name| name.to_string_lossy().ends_with(".idx")).collect();
    // Of the pack itself it can be when somebody last had need of it.
    let [pack] = packs.as_slice() else { return false };
    let is_packed = when(&format!("objects/pack/{}", pack.to_string_lossy())).is_ok_and(|pack| pack <= names);
    let has_one = is_packed && all("objects").all(|name| name == "pack" || name == "info");
    has_one && settings <= head && names <= head && is_empty(&git.join("refs"))
}

/// How a repository was cloned, and from where, by its log.
fn cloned(log: &[Did]) -> Option<(String, How)> {
    let from = |did: &Did| {
        Some((did.what.strip_prefix("clone: from ")?.to_owned(), How::Cloned { commit: did.commit.clone(), when: did.when }))
    };
    log.iter().find_map(from)
}

fn fetched(git: &Path) -> Vec<(String, How)> {
    let all = fs::read(git.join("FETCH_HEAD")).unwrap_or_default();
    // "<commit>, not-for-merge, branch 'main' of github.com:example/app", with tabs, or only the address after them.
    let one = |line: &str| {
        let (commit, from) = (line.split('\t').next()?, line.split('\t').nth(2)?);
        let from = from.rsplit_once("' of ").map_or(from, |(_, from)| from);
        Some((from.to_owned(), How::Fetched(commit.to_owned())))
    };
    String::from_utf8_lossy(&all).lines().filter_map(one).collect()
}

/// The git folder of the one that this repository is a submodule's of: it has it in its own. It's left there when the submodule goes.
fn outer_of(git: &Path) -> Option<&Path> {
    let all = git.ancestors().skip(1).filter(|at| at.ends_with("modules"));
    all.filter_map(Path::parent).find(|at| at.join("HEAD").exists())
}

/// Whether there is something else by now where a submodule's repository has its files: another submodule, or files of the one that has it.
/// Then that one says what is new there.
fn is_replaced(at: &Path, git: &Path, trees: &[(PathBuf, PathBuf)]) -> bool {
    let Some(outer) = outer_of(git) else { return false };
    if let Some((_, git)) = trees.iter().find(|(tree, _)| tree == at) {
        return outer_of(git).is_some();
    }
    let tree = trees.iter().find(|(_, git)| git == outer).map(|(tree, _)| tree.clone());
    let has_it = |tree: PathBuf| {
        let name = at.strip_prefix(&tree).ok()?.to_str()?;
        Stray::found(outer.to_str()?).has_inner(tree.to_str()?, name).ok()
    };
    tree.or_else(|| files_at(outer).ok()?).and_then(has_it) == Some(false)
}

/// Whether its settings can say that its commits, its names or its files are in some folder, which doesn't look like a repository then. A
/// newer git has that among its extensions.
fn can_keep_it_anywhere(git: &Path) -> bool {
    let file = common(git).map(|git| git.join("config")).ok().filter(|file| file.is_file());
    let text = file.and_then(|file| fs::read(file).ok());
    let text = text.map(|text| String::from_utf8_lossy(&text).to_ascii_lowercase());
    text.is_none_or(|text| text.contains("[extensions") || text.contains("worktree"))
}

/// Where the files of that repository are, if its settings say that. By its real path, if it's there.
fn files_at(git: &Path) -> Told<Option<PathBuf>> {
    let at = Stray::found(text(git)?).files_at().map_err(|failed| format!("{}: {failed}", git.display()))?;
    let Some(at) = at.map(|at| git.join(at)) else { return Ok(None) };
    match fs::canonicalize(&at) {
        Err(error) if is_nothing(&error) => Ok(Some(at)),
        real => real.map(Some).map_err(|error| why(&at, &error)),
    }
}

/// Where it has commits and files from without having them itself, as with `git clone --shared`, or where that folder itself leads.
fn lent(git: &Path) -> Vec<PathBuf> {
    [git.join("objects")].into_iter().chain(borrows(git)).filter_map(|from| fs::canonicalize(from).ok()).collect()
}

/// The first ones of those, as they're written there.
fn borrows(git: &Path) -> Vec<PathBuf> {
    let objects = git.join("objects");
    let all = fs::read(objects.join("info/alternates")).unwrap_or_default();
    String::from_utf8_lossy(&all).lines().map(|line| objects.join(line)).collect()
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

/// Whether there is more in that folder than what makes it one of a repository. Also if nobody can tell.
fn has_any(folder: &Path) -> bool {
    let all = fs::read_dir(folder).and_then(|all| all.map(|one| Ok(one?.file_name())).collect::<io::Result<Vec<_>>>());
    all.map_or(true, |all| all.iter().any(|name| name != ".git"))
}

/// Whether any file in that folder was written since then: what somebody has unpacked there is older. Or whether it's in there longer, as if
/// the folder was moved here from where its repository is: then it can have been changed before that.
fn is_written_since(folder: &Path, when: Option<i64>) -> Told<bool> {
    let mut todo = vec![folder.to_owned()];
    while let Some(at) = todo.pop() {
        for one in fs::read_dir(&at).map_err(|error| why(&at, &error))? {
            let one = one.map_err(|error| why(&at, &error))?;
            let about = one.metadata().map_err(|error| why(&one.path(), &error))?;
            match about.is_dir() {
                _ if one.file_name() == ".git" => {}
                true => todo.push(one.path()),
                false if when.is_none_or(|when| about.mtime() >= when || about.ctime() < when) => return Ok(true),
                false => {}
            }
        }
    }
    Ok(false)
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
    /// What was one, but lacks one of its parts, if it isn't called ".git".
    half: Vec<PathBuf>,
    /// Those with files of one that isn't there.
    lost: Vec<PathBuf>,
    /// All folders with files that are judged by what their ".git" says, or of which it's said that they can't be.
    known: HashSet<PathBuf>,
    /// What can't be told.
    unsure: Vec<String>,
    /// Whether there is a part that nobody could look into.
    is_hidden: bool,
}

/// Looks through all of it, and follows no link. What can't be read, is another user's or another disk is passed over, and said.
fn look(folder: &Path, project: &str) -> Inside {
    let mut inside = Inside::default();
    let own = match fs::symlink_metadata(folder) {
        Ok(own) => own,
        Err(error) => return Inside { unsure: vec![why(folder, &error)], is_hidden: true, ..inside },
    };
    let (mut todo, mut quiet) = (vec![folder.to_owned()], vec![]);
    while let Some(at) = todo.pop() {
        let all = fs::read_dir(&at).and_then(|all| all.collect::<io::Result<Vec<_>>>());
        let all = all.unwrap_or_else(|error| {
            inside.unsure.push(why(&at, &error));
            inside.is_hidden = true;
            vec![]
        });
        let (mut parts, mut has_objects) = (0, false);
        let is_log = at.components().any(|one| one.as_os_str() == "logs");
        for one in all {
            let (name, path) = (one.file_name(), one.path());
            let mut sees = || -> Told<()> {
                let about = one.metadata().map_err(|error| {
                    inside.is_hidden = true;
                    why(&path, &error)
                })?;
                // The parts of one can be links to those of another one.
                parts += usize::from(name == "HEAD" || (name == "objects" || name == "refs") && path.is_dir());
                has_objects |= name == "objects" && path.is_dir();
                let is_quiet = is_log || name == "FETCH_HEAD" || name == "alternates" || name == "gitdir";
                let is_locked = about.mode() & 0o400 == 0 || about.uid() != own.uid();
                if about.is_file() && (is_quiet || is_locked) {
                    quiet.push(path.clone());
                }
                if about.is_dir() {
                    if (about.dev(), about.uid()) != (own.dev(), own.uid()) {
                        inside.is_hidden = true;
                        return Err(format!("{} is another disk or another user's", path.display()));
                    }
                    todo.push(path.clone());
                }
                if name == ".git" {
                    let leads = leads_to(&path, &about, project);
                    if !matches!(leads, Ok(Git::Lost | Git::Nothing)) {
                        inside.known.insert(at.clone());
                    }
                    match leads? {
                        Git::Its(git) => inside.trees.push((at.clone(), git)),
                        Git::Copied => inside.copies.push(at.clone()),
                        Git::Lost => inside.lost.push(at.clone()),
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
        } else if parts == 2 && has_objects && !at.ends_with(".git") && is_of_git(&at.join("objects")) {
            inside.half.push(at);
        }
    }
    // Git doesn't always say that it can't read a file of its own, such as a log or the commit of an older stash.
    let repos: HashSet<&Path> = inside.repos.iter().map(PathBuf::as_path).collect();
    for file in quiet.iter().filter(|file| file.ancestors().any(|at| repos.contains(at))) {
        inside.unsure.extend(fs::File::open(file).err().map(|error| why(file, &error)));
    }
    inside
}

/// Whether a folder named "objects" is git's, and not one of a program, as the Python package GitPython has it: with a folder for many of them,
/// or for those whose names begin alike. Also if nobody can tell.
fn is_of_git(objects: &Path) -> bool {
    let is_its = |name: &[u8]| name == b"pack" || name == b"info" || name.len() == 2 && name.iter().all(u8::is_ascii_hexdigit);
    fs::read_dir(objects).map_or(true, |mut all| all.any(|one| one.map_or(true, |one| is_its(one.file_name().as_bytes()))))
}

/// Lets the user into each folder in there that locks them out. Only folders are changed for that: a file there can be the same one as
/// elsewhere. What can't be changed can't be read either, and is said then.
pub fn let_in(folder: &Path) {
    let Ok(own) = fs::symlink_metadata(folder) else { return };
    let mut todo = vec![folder.to_owned()];
    while let Some(at) = todo.pop() {
        let about = fs::symlink_metadata(&at);
        let Some(about) = about.ok().filter(|about| about.is_dir() && (about.dev(), about.uid()) == (own.dev(), own.uid()))
        else {
            continue;
        };
        let mode = about.permissions().mode();
        if mode & 0o700 != 0o700 {
            let _ = fs::set_permissions(&at, fs::Permissions::from_mode(mode | 0o700));
        }
        let all = fs::read_dir(&at).into_iter().flatten().flatten();
        todo.extend(all.filter(|one| one.file_type().is_ok_and(|kind| kind.is_dir())).map(|one| one.path()));
    }
}

/// What a folder's ".git" says of it.
enum Git {
    /// That is its git folder.
    Its(PathBuf),
    /// It was copied from a worktree of the project.
    Copied,
    /// It names one that isn't there, as in the packed source of a program, or has only a part of one without commits. What is beside it can
    /// have been changed since then, and nobody can say so.
    Lost,
    /// It's empty.
    Nothing,
}

/// It's the git folder itself, or a file that names it, or a link. Fails if it's a copy of something else, or if what it leads to is gone.
fn leads_to(its: &Path, about: &fs::Metadata, project: &str) -> Told<Git> {
    let (mut named, mut is_beside) = (its.to_owned(), false);
    if about.is_file() {
        let Some(path) = names(its).map_err(|error| why(its, &error))? else {
            return Ok(if about.len() == 0 { Git::Nothing } else { Git::Lost });
        };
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
        None if about.is_dir() && named.join("objects").exists() => Err(format!("{}: git can't read that", its.display())),
        None if is_beside => Ok(Git::Lost),
        None if about.is_dir() => {
            let is_empty = fs::read_dir(its).map_err(|error| why(its, &error))?.next().is_none();
            Ok(if is_empty { Git::Nothing } else { Git::Lost })
        }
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
