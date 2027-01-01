//! What is there of Heel on this machine, and what git and GitHub say of its clone.

use super::logic::{self, is_fixed_color, Agent, Theirs, Yours};
use crate::ask::{git, herdr};
use crate::install::data::{all_in, look};
use crate::install::logic::THEME;
use crate::installed::Places;
use crate::system::are_same;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// Those in every herdr that runs. One that doesn't run has none.
pub fn agents() -> crate::ask::Result<Vec<Agent>> {
    let all = herdr::agents_everywhere()?.into_iter();
    Ok(all.map(|one| Agent { runs: one.status.as_deref() != Some("unknown") || one.kind.is_some(), name: one.name }).collect())
}

/// Whether herdr has the plugin. Fails if it's there and doesn't say so.
pub fn has_plugin(id: &str) -> crate::ask::Result<bool> {
    if herdr::is_installed() {
        herdr::knows_plugin(id)
    } else {
        Ok(false)
    }
}

/// Where get.sh puts the clone.
pub fn place(to: &Places) -> PathBuf {
    to.home.join(".local/share/heel")
}

/// Whether that link leads into the folder, also where one of the two goes through another link, as with a home that is one.
fn leads_into(link: &Path, folder: &Path) -> bool {
    let to = fs::read_link(link).ok().filter(|to| to.is_absolute());
    to.is_some_and(|to| to.ancestors().skip(1).any(|above| are_same(above, folder)))
}

/// All that an install puts outside of the clone, and the one theme that the program writes itself.
pub fn links(to: &Places, clone: &Path) -> Vec<PathBuf> {
    let (themes, skills) = (all_in(&to.home.join(".claude/themes")), all_in(&to.home.join(".claude/skills")));
    let ends = |file: &Path, ending: &str| file.to_string_lossy().ends_with(ending);
    let mut all = vec![to.home.join(".local/bin/heel")];
    all.extend(skills);
    all.extend(themes.iter().filter(|theme| ends(theme, ".json")).cloned());
    all.extend(["coordinator.md", "dashboard"].map(|name| to.data.join(name)));
    all.retain(|link| leads_into(link, clone));
    // Where the settings are looked for without XDG_CONFIG_HOME.
    if fs::read_link(&to.at_home).is_ok_and(|leads| leads == to.data) {
        all.push(to.at_home.clone());
    }
    let is_ours = |theme: &&PathBuf| match look(theme).leads_to {
        None => theme.is_file() && theme.ends_with(THEME),
        Some(leads) => leads == THEME && theme.file_name().is_some_and(|name| is_fixed_color(&name.to_string_lossy())),
    };
    all.extend(themes.iter().filter(is_ours).cloned());
    all
}

/// Where that can't tell, and why: a folder that is there and can't be read. What of Heel is in it nobody knows.
pub fn hidden(to: &Places) -> Vec<(PathBuf, io::Error)> {
    let folders = [".claude/themes", ".claude/skills"].map(|name| to.home.join(name)).into_iter();
    let folders = folders.filter_map(|folder| Some((fs::read_dir(&folder).err()?, folder)));
    let files = [to.home.join(".local/bin/heel"), to.data.join("dashboard")].into_iter();
    let files = files.filter_map(|file| Some((file.symlink_metadata().err()?, file.parent()?.to_owned())));
    let is_there = |error: &io::Error| !matches!(error.kind(), io::ErrorKind::NotFound | io::ErrorKind::NotADirectory);
    folders.chain(files).filter(|(error, _)| is_there(error)).map(|(error, folder)| (folder, error)).collect()
}

/// Another Heel that the command `heel` leads to. What herdr has is that one's.
pub fn other(to: &Places, clone: &Path) -> Option<PathBuf> {
    let heel = to.home.join(".local/bin/heel").canonicalize().ok()?;
    let its = heel.parent()?.parent()?;
    (heel.ends_with("bin/heel") && its.join("get.sh").is_file() && !are_same(its, clone)).then(|| its.to_owned())
}

/// What an install moved out of its way: the user's.
pub fn kept(to: &Places) -> Vec<PathBuf> {
    let folders = [".local/bin", ".claude/skills", ".claude/themes"].map(|name| to.home.join(name));
    let mut all: Vec<PathBuf> = folders.iter().chain([&to.data]).flat_map(|folder| all_in(folder)).collect();
    all.retain(|file| file.file_name().is_some_and(|name| name.to_string_lossy().contains(".before-heel")));
    all
}

pub fn removes(link: &Path) -> io::Result<()> {
    match fs::remove_file(link) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        done => done,
    }
}

/// Why the clone isn't gone.
pub enum Left {
    /// It's all there.
    Whole(io::Error),
    /// Only a rest of it, in that folder.
    Rest(PathBuf, io::Error),
}

/// It gets another name first, beside it. So at its place it's there as a whole or not at all: half a clone could neither finish this nor
/// be used, and would be in the way of a new one.
pub fn removes_clone(clone: &Path) -> Result<(), Left> {
    // Nothing is made for it, as the disk may be full.
    let is_free = |file: &PathBuf| file.symlink_metadata().is_err_and(|error| error.kind() == io::ErrorKind::NotFound);
    let named = |n| clone.with_file_name(format!("heel.old.{}-{n}", std::process::id()));
    let rest = (0..100).map(named).find(is_free).unwrap_or_else(|| named(0));
    fs::rename(clone, &rest).map_err(Left::Whole)?;
    fs::remove_dir_all(&rest).map_err(|error| Left::Rest(rest, error))
}

/// Whether the clone is the one that get.sh made, and all in it is surely ours: a file by the name that we give it, and a commit because
/// GitHub has it. Else why it stays. What git can't tell isn't sure either.
pub fn whose(clone: &Path, place: &Path) -> Result<Yours, Theirs> {
    if place.is_symlink() || !place.is_dir() || !are_same(clone, place) {
        return Err(Theirs::MadeByThem);
    }
    let named = clone.to_string_lossy();
    let git = git::At(&named);
    if !git.is_clone() {
        return Err(Theirs::MadeByThem);
    }
    // Also those that git ignores, and those whose changes it was told not to show.
    let status = git.run_to_its_end(&["status", "--porcelain", "--ignored", "--untracked-files=all"]);
    let flags = git.run_to_its_end(&["ls-files", "-v"]);
    let (Ok(status), Ok(flags)) = (status, flags) else { return Err(Theirs::Files(None)) };
    if let Some(file) = logic::file_of_theirs(&status, &flags) {
        return Err(Theirs::Files(Some(file)));
    }
    if let Some(hook) = hook(&clone.join(".git/hooks")).map_err(|_| Theirs::Files(None))? {
        return Err(Theirs::Files(Some(format!(".git/hooks/{hook}"))));
    }
    if !git.worktrees().is_ok_and(|all| logic::is_alone(&all)) {
        return Err(Theirs::Worktree);
    }
    let github = git.all_at_remote().ok().filter(|all| !all.is_empty()).ok_or(Theirs::Unasked)?;
    let refs = git.run(&["for-each-ref", "--format=%(objectname) %(refname)"]).map_err(|_| Theirs::Commits)?;
    let is_ours = logic::are_at_github(&refs, &github) && is_readable(&clone.join(".git/objects")).unwrap_or(false);
    if !is_ours || !has_only(&git, &refs, &github).unwrap_or(false) {
        return Err(Theirs::Commits);
    }
    Ok(Yours)
}

/// One that isn't git's own example.
fn hook(folder: &Path) -> io::Result<Option<String>> {
    if !folder.exists() {
        return Ok(None);
    }
    for file in fs::read_dir(folder)? {
        let name = file?.file_name().to_string_lossy().into_owned();
        if !name.ends_with(".sample") {
            return Ok(Some(name));
        }
    }
    Ok(None)
}

/// Whether each commit in it is one that GitHub has. Also those that nothing leads to any more, here or at GitHub, as one whose worktree
/// and branch are gone. So what counts is main, which only grows, and what GitHub has now: a release that `heel update` got is on no
/// branch that this clone knows. What a name of this clone leads to is asked for too: git fails if that isn't there.
fn has_only(git: &git::At, refs: &str, github: &str) -> crate::ask::Result<bool> {
    let known = git.kinds_of(&logic::at_github(github))?;
    let known: Vec<&str> = [vec!["refs/remotes/origin/main"], logic::commits(&known)].concat();
    let objects = git.all_objects()?;
    let Some(all) = logic::all_commits(&objects) else { return Ok(false) };
    git.are_all_in(&[all, logic::ids(refs)].concat(), &known)
}

/// Whether git can read all that is in there. It lists the objects of a pack by another file, and says nothing of one without it.
fn is_readable(folder: &Path) -> io::Result<bool> {
    for file in fs::read_dir(folder)? {
        let file = file?.path();
        let is_fine = if file.is_dir() {
            is_readable(&file)?
        } else {
            fs::File::open(&file)?;
            file.extension().is_none_or(|ending| ending != "pack") || file.with_extension("idx").is_file()
        };
        if !is_fine {
            return Ok(false);
        }
    }
    Ok(true)
}
