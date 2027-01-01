//! Releases of Heel. Pushing a version's tag, such as v0.1.0, runs this in CI (.github/workflows/release.yml). Only `publish` changes
//! anything. What it's called with is in `USAGE`.
//!
//! The notes are made from the titles of the pull requests merged since the last release: feat: is under Added, fix: under Fixed, and
//! anything else under Other. What a version is about in short comes first, if release/<tag>.md says it in that commit.

mod notes;
mod version;

use crate::program::sum_of;
use crate::run::{asked, command, commit_of, git, key_of, pause, quietly, root, short, Done, Folder, Stop};
use notes::{Merged, Notes};
use std::os::unix::fs::PermissionsExt as _;
use std::process::Stdio;
use std::{env, fs};
use version::Version;

const USAGE: &str = "\
tools/run.sh release check <tag>             may this tag become a release? Says why not
tools/run.sh release notes <tag> [<commit>]  its notes, to see them before the tag is there: for
                                             that commit, or HEAD
tools/run.sh release start                   on a Mac with Apple silicon: do both Mac programs start?
tools/run.sh release publish <tag>           create the release on GitHub";

const REPO: &str = "eozsahin1993/herdr-heel";

fn stop<T>(why: impl Into<String>) -> Done<T> {
    Err(Stop::new(format!("release: {}", why.into()), 1))
}

pub fn run(words: &[&str]) -> Done {
    if env::var_os("GH_REPO").is_none_or(|repo| repo.is_empty()) {
        env::set_var("GH_REPO", REPO); // for gh, in whatever folder it's called
    }
    match *words {
        ["check", tag] => check(tag).map(drop),
        ["notes", tag] => shows_notes(tag, "HEAD"),
        ["notes", tag, commit] => shows_notes(tag, commit),
        ["start"] => start(),
        ["publish", tag] => publish(tag),
        _ => Err(Stop::new(USAGE, 2)),
    }
}

fn version_of(tag: &str) -> Done<Version> {
    Version::of(tag).map_or_else(|| stop(format!("{tag} isn't a version: it must be like v0.1.0")), Ok)
}

/// The highest version released so far. Not from the tags: one whose checks failed was never released, so what it had is still new.
fn last_release() -> Done<Option<Version>> {
    let words = "release list --exclude-drafts --exclude-pre-releases --limit 1000 --json tagName --jq .[].tagName";
    match asked(&mut command("gh", words.split(' '))) {
        Some(tags) => Ok(tags.lines().filter_map(Version::of).max()),
        None => stop("couldn't ask GitHub for the releases"),
    }
}

/// Whether that tag may become a release, and its commit. Needs the whole history, and origin/main.
fn check(tag: &str) -> Done<String> {
    let version = version_of(tag)?;
    let Some(commit) = commit_of(&format!("refs/tags/{tag}")) else { return stop(format!("there is no tag {tag} here")) };
    let at = short(&commit);
    // main itself, commit by commit: one inside a merged branch never was what main had.
    let main = asked(&mut git(&["rev-list", "--first-parent", "origin/main"])).unwrap_or_default();
    if !main.lines().any(|one| one == commit) {
        return stop(format!("{tag} is at {at}, which isn't on main: tag a commit of main"));
    }
    // What herdr's marketplace shows, and herdr itself.
    let manifest = quietly(&mut git(&["show", &format!("{commit}:herdr-plugin.toml")])).unwrap_or_default(); // one from before there was a plugin has none
    let shown = manifest.lines().find_map(|line| line.strip_prefix("version = \"")?.strip_suffix('"')).unwrap_or("nothing");
    if shown != version.to_string() {
        return stop(format!("herdr-plugin.toml says version {shown} at {at}: change it to {version} on main first"));
    }
    let last = last_release()?;
    match &last {
        Some(last) if *last == version => return stop(format!("{tag} is released already")),
        Some(last) if *last > version => return stop(format!("{tag} must be higher than the last release, {}", last.tag())),
        _ => {}
    }
    println!("{tag} is at {at} on main, after {}", last.map_or_else(|| "no release yet".to_owned(), |last| last.tag()));
    Ok(commit)
}

fn shows_notes(tag: &str, at: &str) -> Done {
    version_of(tag)?;
    match commit_of(at) {
        Some(commit) => println!("{}", notes_of(tag, &commit)?),
        None => return stop(format!("there is no commit {at} here")),
    }
    Ok(())
}

fn notes_of(tag: &str, commit: &str) -> Done<String> {
    let last = last_release()?.map(|last| last.tag());
    let since = match &last {
        None => commit.to_owned(),
        Some(last) if commit_of(&format!("refs/tags/{last}")).is_some() => format!("refs/tags/{last}..{commit}"),
        Some(last) => return stop(format!("the tag of the last release, {last}, isn't here: git fetch --tags")),
    };
    let ask = |words: &[&str]| asked(&mut git(words)).ok_or_else(Stop::said);
    let main = ask(&["rev-list", "--first-parent", &since])?;
    let main: Vec<&str> = main.lines().collect();
    let commits = ask(&["log", "-z", "--format=%H%x1f%P%x1f%s%x1f%b", &since])?;
    let merged: Vec<Merged> = commits.split('\0').filter_map(|commit| Merged::of(commit, &main)).collect();
    if merged.is_empty() {
        return stop(format!("nothing was merged since {}", last.unwrap_or_default()));
    }
    let about = quietly(&mut git(&["show", &format!("{commit}:release/{tag}.md")]));
    let (last, about) = (last.as_deref(), about.as_deref());
    Ok(Notes { tag, last, about, merged: &merged, program: &key_of(&root())?, repo: &format!("https://github.com/{REPO}") }
        .to_string())
}

/// Its program is published when a change of its sources comes to main, by panes.yml, which may still be at it. Without it, the version
/// couldn't be installed.
fn waits_for_program() -> Done<String> {
    let release = format!("panes-{}", key_of(&root())?);
    let mut tries: u32 = env::var("HEEL_PANES_TRIES").ok().and_then(|tries| tries.parse().ok()).unwrap_or(40);
    while quietly(&mut command("gh", ["release", "view", &release])).is_none() {
        tries = tries.saturating_sub(1);
        if tries == 0 {
            return stop(format!(
                "Heel's program of this version, {release}, isn't published: see the workflow panes. Once it is, run this one again"
            ));
        }
        println!("waiting for {release}");
        pause(30);
    }
    Ok(release)
}

/// Linux builds the Mac programs, and can't start them. Apple silicon starts both kinds.
fn start() -> Done {
    if asked(&mut command("uname", ["-sm"])).as_deref() != Some("Darwin arm64") {
        return stop("start needs a Mac with Apple silicon");
    }
    let release = waits_for_program()?;
    let folder = Folder::new()?;
    let mut download = command("gh", ["release", "download", &release, "--dir"]);
    download.arg(folder.path()).args(["--pattern", "heel-macos-*", "--pattern", "SHA256SUMS"]);
    asked(&mut download).ok_or_else(Stop::said)?;
    let sums = fs::read_to_string(folder.path().join("SHA256SUMS"))?;
    for name in ["heel-macos-arm64", "heel-macos-x86_64"] {
        let program = folder.path().join(name);
        let wanted = sums.lines().find_map(|line| line.strip_suffix(name)?.strip_suffix("  "));
        if wanted.is_none() || sum_of(&program).as_deref() != wanted {
            return stop(format!("{name} of {release} isn't the one that was built"));
        }
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755))?;
        if !command(&program.to_string_lossy(), ["theme"]).stdout(Stdio::null()).status().is_ok_and(|status| status.success()) {
            return stop(format!("{name} of {release} doesn't start"));
        }
        println!("{name} starts");
    }
    Ok(())
}

fn publish(tag: &str) -> Done {
    let commit = check(tag)?;
    if commit_of("HEAD").as_ref() != Some(&commit) {
        return stop(format!("{tag} isn't what is checked out here"));
    }
    waits_for_program()?;
    let text = notes_of(tag, &commit)?;
    // The checks ran on this commit: a tag moved since then would release another.
    let repo = env::var("GH_REPO").unwrap_or_default();
    if asked(&mut command("gh", ["api", &format!("repos/{repo}/commits/{tag}"), "--jq", ".sha"])).as_ref() != Some(&commit) {
        return stop(format!("{tag} was moved meanwhile"));
    }
    let title = format!("Heel {}", tag.trim_start_matches('v'));
    let new = ["release", "create", tag, "--verify-tag", "--latest", "--title", &title, "--notes", &text];
    let done = asked(&mut command("gh", new)).ok_or_else(Stop::said)?;
    println!("{done}");
    Ok(())
}
