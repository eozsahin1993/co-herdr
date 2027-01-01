//! What is there of Heel on this machine, and what git and GitHub say of its clone.

use super::logic::{self, is_fixed_color, Agent, Theirs, Yours};
use crate::ask::{git, herdr};
use crate::install::data::{all_in, look};
use crate::install::logic::THEME;
use crate::installed::Places;
use crate::system::{are_same, new_folder};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// Those in every herdr that runs. One that doesn't run has none.
pub fn agents() -> crate::ask::Result<Vec<Agent>> {
    let all = herdr::agents_everywhere()?.into_iter();
    Ok(all.map(|one| Agent { runs: one.status.as_deref() != Some("unknown") || one.kind.is_some(), name: one.name }).collect())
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
    let rest = new_folder(clone.parent().unwrap_or(clone), "heel.old.").map_err(Left::Whole)?;
    if let Err(error) = fs::rename(clone, &rest) {
        let _ = fs::remove_dir(&rest);
        return Err(Left::Whole(error));
    }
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
    if !logic::are_at_github(&refs, &github) || !has_only(&git, &github).unwrap_or(false) {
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
/// branch that this clone knows.
fn has_only(git: &git::At, github: &str) -> crate::ask::Result<bool> {
    let known = git.kinds_of(&logic::at_github(github))?;
    let known: Vec<&str> = [vec!["refs/remotes/origin/main"], logic::commits(&known)].concat();
    let Some(all) = logic::all_commits(&git.all_objects()?).map(|all| all.join("\n")) else { return Ok(false) };
    git.are_all_in(&all.lines().collect::<Vec<_>>(), &known)
}
