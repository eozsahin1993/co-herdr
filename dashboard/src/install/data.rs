//! What is on this machine, and what an install changes there: links, folders, and files of the user's that it moves out of the way.

use super::logic::{is_gone, is_gone_theme, settings_file, At, Found, Lack, THEME};
use crate::ask::{self, git, github, has, herdr, processes, run_to_its_end, set};
use crate::installed::Places;
use crate::settings::logic::lines;
use crate::system::{are_same, json, load, place_to_keep};
use serde_json::Value;
use std::fs::{self, File};
use std::io;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

pub fn look(path: &Path) -> At {
    let leads_to = fs::read_link(path).ok().map(|to| to.to_string_lossy().into_owned());
    At { leads_to, is_there: path.exists() }
}

pub fn is_same(path: &Path, from: &str) -> bool {
    are_same(path, Path::new(from))
}

/// Whether nothing is there, not even a link that leads nowhere.
fn is_free(path: &Path) -> bool {
    path.symlink_metadata().is_err()
}

/// All in that folder but what is hidden, by name. None if there is no such folder.
pub fn all_in(folder: &Path) -> Vec<PathBuf> {
    let mut all: Vec<_> = fs::read_dir(folder).into_iter().flatten().flatten().map(|file| file.path()).collect();
    all.retain(|file| !name_of(file).starts_with('.'));
    all.sort();
    all
}

fn name_of(file: &Path) -> String {
    file.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

/// The files there with that ending.
fn files_in(folder: &Path, ending: &str) -> Vec<PathBuf> {
    let mut all = all_in(folder);
    all.retain(|file| name_of(file).ends_with(ending));
    all
}

// --- The clone ---

pub fn is_clone(here: &str) -> bool {
    git::At(here).is_clone()
}

pub fn is_on_main(here: &str) -> bool {
    is_clone(here) && git::At(here).on().as_deref() == Some("main")
}

pub fn has_changes(here: &str) -> bool {
    git::At(here).has_changes().unwrap_or(true)
}

/// Changes, or commits that main hasn't at GitHub. In doubt it has.
pub fn has_own_work(here: &str) -> bool {
    let ahead = || git::At(here).run(&["rev-list", "--count", "origin/main..HEAD"]);
    has_changes(here) || !ahead().is_ok_and(|count| count.trim() == "0")
}

/// Whether what is checked out is on a branch or has a tag, so that nothing of it is lost once something else is. In doubt it isn't.
pub fn is_kept(here: &str) -> bool {
    git::At(here).run(&["for-each-ref", "--count=1", "--contains", "HEAD"]).is_ok_and(|kept| !kept.is_empty())
}

/// Whether this clone was ever installed from. Each install leaves dashboard/bin/ there, which git ignores. But that is there before
/// the first one too, as install.sh gets the program into it: then it also leaves a note, `unused`.
pub fn was_used(here: &str) -> bool {
    let bin = Path::new(here).join("dashboard/bin");
    bin.exists() && !bin.join("unused").exists()
}

/// From now on it was. One that this user can't write to can't be moved to another version either.
pub fn uses(here: &str) {
    let bin = Path::new(here).join("dashboard/bin");
    let _ = fs::create_dir_all(&bin);
    let _ = fs::remove_file(bin.join("unused"));
    // An install.sh that was stopped left it, before it had its name. Or two ran at the same moment, and it went into that of the other.
    for new in ["dashboard/bin.new", "dashboard/bin/bin.new"].map(|new| Path::new(here).join(new)) {
        let _ = fs::remove_file(new.join("unused"));
        let _ = fs::remove_dir(new);
    }
}

/// Checks that release out. Its own install.sh and `heel uninstall` can be from before that note, and before a program was called as this
/// one is. So neither stays, unless that release runs the same program: what they don't know would count as the user's. Gives back what git
/// said.
pub fn goes_to(here: &str, tag: &str) -> ask::Result<String> {
    let git = git::At(here);
    git.gets_tag(tag)?;
    let said = git.goes_to_tag(tag)?;
    uses(here);
    let names = format!("{here}/dashboard/binary.sh");
    if let Ok(its) = ask::run("bash", &["-c", "source \"$0\" && echo \"$program\"", &names]) {
        let its = its.trim_end().rsplit('/').next().unwrap_or_default().to_owned();
        let is_ours = |name: &str| {
            let key = name.strip_prefix("heel-").unwrap_or_default();
            key.len() == 12 && key.bytes().all(|one| one.is_ascii_hexdigit())
        };
        let programs = all_in(&Path::new(here).join("dashboard/bin")).into_iter().filter(|file| is_ours(&name_of(file)));
        programs.filter(|file| name_of(file) != its).for_each(|file| drop(fs::remove_file(file)));
    }
    Ok(said)
}

/// The skills that it has.
pub fn skills(here: &str) -> Vec<String> {
    let all = all_in(&Path::new(here).join("skills"));
    all.iter().filter(|skill| skill.is_dir()).map(|skill| name_of(skill)).collect()
}

/// What fetch.sh says, where the program is there already.
pub fn fits_the_program(here: &str, dry: bool) -> ask::Result<String> {
    let said = run_to_its_end(&format!("{here}/dashboard/fetch.sh"), if dry { &["--dry-run"] } else { &[] })?;
    Ok(said.trim_end().to_owned())
}

// --- What was installed before ---

/// Whether anything of an install is there.
pub fn is_first(to: &Places) -> bool {
    is_free(&to.home.join(".local/bin/heel")) && is_free(&to.data)
}

/// Whether one from before 0.4.0 is in use, by its link to the role: that was in a folder in ~/.claude. A main from shortly before 0.4.0
/// had it in its place of now already, but only the old command. Another program can be called coh too.
pub fn is_from_before(to: &Places) -> bool {
    let bin = to.home.join(".local/bin");
    let command = look(&bin.join("coh"));
    let is_ours = |clone: &str| !command.is_there || Path::new(clone).join("roles/coordinator.md").exists();
    let has_old_command = command.leads_to.as_ref().and_then(|to| to.strip_suffix("/bin/coh")).is_some_and(is_ours);
    if has_old_command && look(&bin.join("heel")).leads_to.is_none() {
        return true;
    }
    let is_role = |role: PathBuf| look(&role).leads_to.is_some_and(|to| to.ends_with("/roles/coordinator.md"));
    look(&to.data.join("coordinator.md")).leads_to.is_none()
        && all_in(&to.home.join(".claude")).iter().any(|folder| is_role(folder.join("coordinator.md")))
}

/// Where the clone was at the last install, by the role's link: it may have been moved since. "" if there was none.
pub fn earlier_clone(to: &Places) -> String {
    let role = look(&to.data.join("coordinator.md")).leads_to.unwrap_or_default();
    role.strip_suffix("/roles/coordinator.md").unwrap_or(&role).to_owned()
}

/// Our links whose file is gone from Heel. Not those to a fixed color, which an open session may need.
pub fn gone_links(here: &str, was: &str, to: &Places) -> Vec<PathBuf> {
    let folders = [("bin", ".local/bin"), ("skills", ".claude/skills"), ("themes", ".claude/themes")];
    let all = folders.iter().flat_map(|(name, folder)| all_in(&to.home.join(folder)).into_iter().map(move |link| (*name, link)));
    let is_gone = |(folder, link): &(&str, PathBuf)| {
        let at = look(link);
        let is_here = |name: &str| Path::new(here).join(folder).join(name).exists();
        let leads_to = at.leads_to.as_deref().filter(|_| !at.is_there && !is_fixed_color(link));
        leads_to.is_some_and(|to| is_gone(to, folder, here, was, is_here))
    };
    all.filter(is_gone).map(|(_, link)| link).collect()
}

/// What an earlier install moved out of the way of that link.
pub fn kept_beside(link: &Path) -> Vec<PathBuf> {
    let begins = name_of(link) + ".before-";
    let mut all = link.parent().map(all_in).unwrap_or_default();
    all.retain(|file| name_of(file).starts_with(&begins) && file.exists());
    all
}

pub fn removes(link: &Path) -> io::Result<()> {
    fs::remove_file(link)
}

// --- What it puts there ---

/// The folder with the settings, and its state/. If one can't be made: which one, and why.
pub fn makes_folders(to: &Places) -> Result<(), (PathBuf, io::Error)> {
    let makes = |folder: &Path| fs::create_dir_all(folder).map_err(|error| (folder.to_owned(), error));
    let links = |from: &Path, link: &Path| symlink(from, link).map_err(|error| (link.to_owned(), error));
    makes(&to.data)?;
    let state = to.data.join("state");
    // From another machine, as with a repo that has all of ~/.config: it's this one's only.
    if !state.exists() && !is_free(&state) {
        fs::remove_file(&state).map_err(|error| (state.clone(), error))?;
    }
    if is_free(&state) {
        // Not into itself, by an XDG_STATE_HOME that is the same as XDG_CONFIG_HOME.
        if to.state.starts_with(&to.data) {
            makes(&state)?;
        } else {
            makes(&to.state)?;
            links(&to.state, &state)?;
        }
    }
    if is_free(&to.at_home) {
        makes(to.at_home.parent().unwrap_or(&to.home))?;
        links(&to.data, &to.at_home)?;
    }
    Ok(())
}

/// Has the path lead there. Where what was in its place is kept, if that was the user's.
pub fn links(from: &str, path: &Path, found: &Found) -> io::Result<Option<PathBuf>> {
    fs::create_dir_all(path.parent().unwrap_or(Path::new("/")))?;
    let kept = match found {
        Found::Theirs => {
            let kept = place_to_keep(path);
            fs::rename(path, &kept)?;
            Some(kept)
        }
        Found::OursFromBefore(_) => fs::remove_file(path).map(|()| None)?,
        Found::Ours | Found::Nothing => None,
    };
    // Back into its place, if the link can't be made.
    let back = |_: &io::Error| kept.iter().for_each(|kept| drop(fs::rename(kept, path)));
    symlink(from, path).inspect_err(back)?;
    Ok(kept)
}

/// All at once, so that it's never half there.
pub fn writes(file: &Path, text: &str) -> io::Result<()> {
    fs::create_dir_all(file.parent().unwrap_or(Path::new("/")))?;
    let new = file.with_extension("md.new");
    fs::write(&new, text).and_then(|()| fs::rename(&new, file)).inspect_err(|_| drop(fs::remove_file(&new)))
}

pub fn has_text(file: &Path) -> bool {
    fs::metadata(file).is_ok_and(|file| file.len() > 0)
}

// --- Settings ---

/// A link of the user's that was made inside of projects/, as that was there already.
pub fn link_that_doesnt_count(to: &Places) -> Option<PathBuf> {
    let projects = to.data.join("projects");
    let inside = projects.join("projects");
    (look(&projects).leads_to.is_none() && look(&inside).leads_to.is_some()).then_some(inside)
}

/// The settings of projects in the place of long ago, each with its place of now.
pub fn old_projects(to: &Places) -> Vec<(PathBuf, PathBuf)> {
    let old = files_in(&to.home.join(".claude/coordinator/projects"), ".md");
    let new = |old: &Path| to.data.join("projects").join(old.file_name().unwrap_or_default());
    old.into_iter().filter(|old| old.exists()).map(|old| (old.clone(), new(&old))).collect()
}

/// Whether anything is there, also a link that leads nowhere: that is the user's.
pub fn is_taken(path: &Path) -> bool {
    !is_free(path)
}

/// Also onto another disk, where the new one is there before the old one goes. If either fails, only the old one is left.
pub fn moves(old: &Path, new: &Path) -> io::Result<()> {
    fs::create_dir_all(new.parent().unwrap_or(Path::new("/")))?;
    if fs::rename(old, new).is_ok() {
        return Ok(());
    }
    copies(old, new).and_then(|()| fs::remove_file(old)).inspect_err(|_| drop(fs::remove_file(new)))
}

/// A link stays one, as to a file that the user keeps elsewhere.
pub fn copies(old: &Path, new: &Path) -> io::Result<()> {
    match fs::read_link(old) {
        Ok(to) => symlink(to, new),
        Err(_) => fs::copy(old, new).map(drop),
    }
}

pub fn projects(to: &Places) -> Vec<PathBuf> {
    let mut all = files_in(&to.data.join("projects"), ".md");
    all.retain(|file| file.exists());
    all
}

/// By its file, in the words of settings.sh, where a name can be in no encoding at all.
pub fn project_of(file: &Path) -> String {
    let name = lines::text(file.file_name().unwrap_or_default().as_bytes());
    name.strip_suffix(".md").unwrap_or(&name).to_owned()
}

// --- The fixed colors ---

pub fn theme_of(file: &Path) -> String {
    let name = name_of(file);
    name.strip_suffix(".json").unwrap_or(&name).to_owned()
}

fn is_fixed_color(file: &Path) -> bool {
    is_gone_theme(&theme_of(file), &look(file), |clone| Path::new(clone).join("roles/coordinator.md").exists())
}

/// Our links to them.
pub fn gone_themes(to: &Places) -> Vec<PathBuf> {
    let mut all = files_in(&to.home.join(".claude/themes"), ".json");
    all.retain(|file| is_fixed_color(file));
    all
}

/// From now on that one leads to the theme that is left.
pub fn leads_to_the_theme(theme: &Path) -> io::Result<()> {
    fs::remove_file(theme)?;
    symlink(THEME, theme)
}

/// What can name a theme: the user's own settings, and those of the sessions that are open or that herdr starts again. None if that
/// can't be told.
pub fn what_names_themes(to: &Places) -> Option<Vec<String>> {
    let can_read = |file: &Path| File::open(file).is_ok();
    let open = processes::commands()?;
    let mut files = vec![to.home.join(".claude/settings.json"), to.home.join(".claude.json")];
    // A lead or a worker has it in the file that it was started with.
    for file in open.lines().filter_map(settings_file).map(PathBuf::from) {
        if !can_read(&file) {
            return None;
        }
        files.push(file);
    }
    // herdr keeps the command of each, and starts it again with the same file, as after a restart of the Mac. Until then nothing of it
    // runs. One whose file is gone with its worktree has no color to lose.
    for kept in herdr::kept() {
        let mut again = vec![];
        settings_files(&json(&fs::read(&kept).ok()?)?, &mut again);
        if again.iter().any(|file| file.exists() && !can_read(file)) {
            return None;
        }
        files.push(kept);
        files.extend(again);
    }
    let texts = files.iter().filter_map(|file| fs::read(file).ok()).map(|text| String::from_utf8_lossy(&text).into_owned());
    Some(texts.chain([open.clone()]).collect())
}

/// Those that are named anywhere in there.
fn settings_files(all: &Value, found: &mut Vec<PathBuf>) {
    match all {
        Value::String(text) if text.starts_with('/') && text.ends_with(".settings.json") => found.push(text.into()),
        Value::Array(all) => all.iter().for_each(|one| settings_files(one, found)),
        Value::Object(all) => all.values().for_each(|one| settings_files(one, found)),
        _ => {}
    }
}

// --- What else there is ---

/// What this machine should have, and hasn't.
pub fn lacks(to: &Places) -> Vec<Lack> {
    let tools = ["herdr", "claude", "git", "gh", "jq"].into_iter().filter(|tool| !has(tool)).map(Lack::Tool);
    let mut lacks: Vec<Lack> = tools.collect();
    if github::is_there() && !github::has_extension("github/gh-stack") {
        lacks.push(Lack::Stack);
    }
    if github::is_there() && !github::takes_login() {
        lacks.push(Lack::Login);
    }
    if herdr::is_installed() && herdr::lacks_its_hook("claude") {
        lacks.push(Lack::Hook);
    }
    let settings = to.home.join(".claude/settings.json");
    if load(&settings)["remoteControlAtStartup"] == true {
        lacks.push(Lack::OnlySomeRemote(settings.to_string_lossy().into_owned()));
    }
    let bin = to.home.join(".local/bin");
    if !set("PATH").unwrap_or_default().split(':').any(|folder| Path::new(folder) == bin) {
        lacks.push(Lack::OnPath);
    }
    lacks
}
