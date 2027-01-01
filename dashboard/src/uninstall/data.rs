//! What is there of Heel on this machine, and what git and GitHub say of its clone.

use super::logic::{self, is_fixed_color, Agent, Theirs, Yours};
use crate::ask::{git, herdr};
use crate::install::data::{all_in, look};
use crate::install::logic::THEME;
use crate::installed::Places;
use crate::system::{are_same, is_nothing, leads_nowhere, lost_on_the_way};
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
    let to = fs::read_link(link).ok().map(|to| link.with_file_name("").join(to));
    to.is_some_and(|to| to.ancestors().skip(1).any(|above| are_same(above, folder)))
}

/// The command that is on the PATH.
pub fn command(to: &Places) -> PathBuf {
    to.home.join(".local/bin/heel")
}

/// All that an install puts outside of the clone, and the one theme that the program writes itself.
pub fn links(to: &Places, clone: &Path) -> Vec<PathBuf> {
    let (themes, skills) = (all_in(&to.home.join(".claude/themes")), all_in(&to.home.join(".claude/skills")));
    let ends = |file: &Path, ending: &str| file.to_string_lossy().ends_with(ending);
    let mut all = vec![command(to)];
    all.extend(skills);
    all.extend(themes.iter().filter(|theme| ends(theme, ".json")).cloned());
    all.extend(["coordinator.md", "dashboard"].map(|name| to.data.join(name)));
    all.retain(|link| leads_into(link, clone));
    // Where the settings are looked for without XDG_CONFIG_HOME. While they are away, it's all that says so: see hidden.
    if fs::read_link(&to.at_home).is_ok_and(|leads| leads == to.data) && !leads_nowhere(&to.at_home) {
        all.push(to.at_home.clone());
    }
    let is_ours = |theme: &&PathBuf| match look(theme).leads_to {
        None => theme.is_file() && theme.ends_with(THEME),
        Some(leads) => leads == THEME && theme.file_name().is_some_and(|name| is_fixed_color(&name.to_string_lossy())),
    };
    all.extend(themes.iter().filter(is_ours).cloned());
    all
}

/// Where that can't tell, and why: a folder that is there and can't be read, or whose files can't, or that leads to a disk that isn't
/// there now, as one above it can too. What of Heel is in it nobody knows.
pub fn hidden(to: &Places) -> Vec<(PathBuf, io::Error)> {
    let listed = [".claude/themes", ".claude/skills"].map(|name| to.home.join(name));
    let files = [command(to), to.data.join("dashboard")];
    let folders = files.iter().filter_map(|file| file.parent()).chain([to.at_home.as_path()]);
    let mut lost: Vec<&Path> = listed.iter().map(PathBuf::as_path).chain(folders).filter_map(lost_on_the_way).collect();
    lost.sort();
    lost.dedup();
    let lost = lost.into_iter().map(|folder| (folder.to_owned(), io::Error::other("it leads to a folder that isn't there now")));
    let of_listed = listed.iter().filter_map(|folder| Some((folder.clone(), unseen(folder)?)));
    let of_files = files.iter().filter_map(|file| Some((file.parent()?.to_owned(), unseen_file(file)?)));
    of_listed.chain(of_files).chain(lost).collect()
}

/// Why what is in that folder can't be told. With the right to list it alone, all of its files look as if they weren't there.
fn unseen(folder: &Path) -> Option<io::Error> {
    match fs::read_dir(folder) {
        Err(error) => Some(error).filter(|error| !is_nothing(error)),
        Ok(all) => all.filter_map(|one| one.map_or_else(Some, |one| unseen_file(&one.path()))).next(),
    }
}

fn unseen_file(file: &Path) -> Option<io::Error> {
    file.symlink_metadata().err().filter(|error| !is_nothing(error))
}

/// Links as an install makes them that lead nowhere now, as after the folder of a Heel was moved.
pub fn lost(to: &Places) -> Vec<PathBuf> {
    let leads = |link: &Path, ends: &str| leads_nowhere(link) && fs::read_link(link).is_ok_and(|to| to.ends_with(ends));
    let named = |link: &PathBuf| {
        let name = link.file_name().unwrap_or_default().to_string_lossy();
        name.starts_with("heel") && leads(link, &format!("skills/{name}"))
    };
    let mut all = all_in(&to.home.join(".claude/skills"));
    all.retain(named);
    let others =
        [(command(to), "bin/heel"), (to.data.join("coordinator.md"), "coordinator.md"), (to.data.join("dashboard"), "dashboard")];
    all.extend(others.into_iter().filter(|(link, ends)| leads(link, ends)).map(|(link, _)| link));
    all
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

/// What Heel remembers, if that isn't in the folder with the settings. By the link that an install made there, as the one that
/// XDG_STATE_HOME says now may be another.
pub fn state(to: &Places) -> Option<PathBuf> {
    let link = to.data.join("state");
    let folder = match link.read_link() {
        _ if !link.exists() => to.state.clone(),
        Ok(leads) if leads.is_absolute() => leads,
        _ => link.canonicalize().ok()?,
    };
    let settings = to.data.canonicalize().unwrap_or_else(|_| to.data.clone());
    let is_outside = folder.canonicalize().is_ok_and(|folder| !folder.starts_with(settings));
    (folder.is_dir() && is_outside).then_some(folder)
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

/// Whether the clone is where get.sh puts one.
fn is_in_place(clone: &Path, place: &Path) -> bool {
    !place.is_symlink() && place.is_dir() && are_same(clone, place)
}

/// All that GitHub has now. It isn't asked for a clone that stays anyway.
pub fn at_github(clone: &Path, place: &Path) -> Option<String> {
    let all = is_in_place(clone, place).then(|| git::At(&clone.to_string_lossy()).all_at_remote())?;
    all.ok().filter(|all| !all.is_empty())
}

/// Whether the clone is the one that get.sh made, and all in it is surely ours: a file by the name that we give it, and a commit because
/// GitHub has it. Else why it stays. What git can't tell isn't sure either. `github`: what that has. It was asked before, as that can take
/// long, and what comes into the clone meanwhile would be missed.
pub fn whose(clone: &Path, place: &Path, github: Option<&str>) -> Result<Yours, Theirs> {
    if !is_in_place(clone, place) {
        return Err(Theirs::MadeByThem);
    }
    let named = clone.to_string_lossy();
    let git = git::At(&named);
    match git.surely_is_clone() {
        Ok(true) => {}
        Ok(false) if clone.join(".git").symlink_metadata().is_err() => return Err(Theirs::MadeByThem),
        Ok(false) => return Err(Theirs::NoGit("it's no whole repository".to_owned())),
        Err(failed) => return Err(Theirs::NoGit(failed.why.to_string())),
    }
    // Also those that git ignores, and those whose changes it was told not to show.
    let status = git.run_to_its_end(&["status", "--porcelain", "--ignored", "--untracked-files=all"]);
    let flags = git.run_to_its_end(&["ls-files", "-v"]);
    let (Ok(status), Ok(flags)) = (status, flags) else { return Err(Theirs::Files(None)) };
    if let Some(file) = logic::file_of_theirs(&status, &flags) {
        return Err(Theirs::Files(Some(file)));
    }
    if let Some(file) = missed_by_git(clone, clone) {
        return Err(Theirs::Files(Some(file.strip_prefix(clone).unwrap_or(&file).to_string_lossy().into_owned())));
    }
    if let Some(file) = in_gits_folder(&git, &clone.join(".git")).map_err(|_| Theirs::Files(None))? {
        return Err(Theirs::Files(Some(format!(".git/{file}"))));
    }
    if !git.worktrees().is_ok_and(|all| logic::is_alone(&all)) {
        return Err(Theirs::Worktree);
    }
    let github = github.ok_or(Theirs::Unasked)?;
    let refs = git.run(&["for-each-ref", "--format=%(objectname) %(refname)"]).map_err(|_| Theirs::Commits)?;
    let is_ours = logic::are_at_github(&refs, github) && is_readable(&clone.join(".git/objects")).unwrap_or(false);
    if !is_ours || !has_only(&git, &refs, github).unwrap_or(false) {
        return Err(Theirs::Commits);
    }
    Ok(Yours)
}

/// The first thing in there that git doesn't show, or only warns of, though it may be the user's: a repository of its own in a folder that
/// has files of ours too, and a folder that can't be read.
fn missed_by_git(clone: &Path, folder: &Path) -> Option<PathBuf> {
    let Ok(all) = fs::read_dir(folder) else { return Some(folder.to_owned()) };
    for file in all {
        let Ok(file) = file else { return Some(folder.to_owned()) };
        let path = file.path();
        let is_its_own = path == clone.join(".git");
        if !is_its_own && file.file_name().eq_ignore_ascii_case(".git") {
            return Some(path);
        }
        let is_folder = file.file_type().map_or(true, |kind| kind.is_dir());
        if let Some(found) = (is_folder && !is_its_own).then(|| missed_by_git(clone, &path)).flatten() {
            return Some(found);
        }
    }
    None
}

/// The first file in `.git` that isn't surely git's own. Its objects and names are looked at by way of git.
fn in_gits_folder(git: &git::At, folder: &Path) -> io::Result<Option<String>> {
    let first = |within: &str, is_ours: &dyn Fn(&str) -> bool| -> io::Result<Option<String>> {
        let folder = folder.join(within);
        if folder.symlink_metadata().is_err_and(|error| is_nothing(&error)) {
            return Ok(None);
        }
        for file in fs::read_dir(folder)? {
            let name = file?.file_name().to_string_lossy().into_owned();
            if !is_ours(&name) {
                return Ok(Some(format!("{within}{name}")));
            }
        }
        Ok(None)
    };
    let found = first("", &logic::is_gits)?
        .or(first("hooks/", &|name| name.ends_with(".sample"))?) // git's own examples
        .or(first("info/", &|name| matches!(name, "exclude" | "refs"))?)
        .or(first("rr-cache/", &|_| false)?); // how the user solved a conflict
    if found.is_some() {
        return Ok(found);
    }
    // Git passes over a folder that it can't read, as one with the user's tags or the names of their worktrees.
    for file in fs::read_dir(folder)? {
        let file = file?;
        let name = file.file_name().to_string_lossy().into_owned();
        if name != "objects" && file.file_type()?.is_dir() && !is_readable(&file.path()).unwrap_or(false) {
            return Ok(Some(name));
        }
    }
    let exclude = folder.join("info/exclude");
    if exclude.exists() && !logic::is_untouched(&String::from_utf8_lossy(&fs::read(exclude)?)) {
        return Ok(Some("info/exclude".to_owned()));
    }
    let settings = git.settings().map_err(|failed| io::Error::other(failed.to_string()))?;
    Ok((!logic::is_of_a_clone(&settings)).then(|| "config".to_owned()))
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
