//! What `heel update` says.

use super::logic::{Builds, Wrong};

const RELEASES: &str = "https://github.com/eozsahin1993/herdr-heel/releases";

pub fn wrong(what: &Wrong) -> String {
    let what = match what {
        Wrong::Word(word) => format!("update doesn't know {word}"),
        Wrong::More(word) => format!("update takes one flag, not also {word}"),
    };
    format!("heel: {what}. See: heel help update")
}

// --- Why nothing was changed ---

pub fn no_clone(clone: &str) -> String {
    format!("{clone} isn't a git clone, so it can't be updated: install Heel again, with git clone")
}

pub fn follows_nothing(clone: &str, branch: Option<&str>) -> String {
    let on = branch.unwrap_or("a commit that is no release");
    format!(
        "{clone} is on {on}, so nothing was changed. To follow the releases: heel update --release. To follow main: heel update --main"
    )
}

pub fn is_taken(clone: &str) -> String {
    format!(
        "another heel update, or heel uninstall, is at work on {clone}, so nothing was changed. Once it's done, run this again"
    )
}

pub fn has_changes(clone: &str) -> String {
    format!("{clone} has changes of your own, so nothing was changed. Commit them or undo them first: git -C {clone} status")
}

pub fn on_no_branch(clone: &str) -> String {
    format!(
        "{clone} has commits that are on no branch, so nothing was changed. Give them one first: git -C {clone} branch <name>"
    )
}

pub const CANT_ASK: &str = "couldn't ask GitHub for the latest release: are you online?";
pub const NO_RELEASE: &str = "there is no release yet, so nothing was changed";

pub const NO_PROGRAM: &str = "the new version can't read your settings without its program, so nothing was changed: see above";

/// One that isn't published yet. `how`: how GitHub gets on with it, if that is known.
pub fn no_program(how: Option<Builds>) -> String {
    let then = match how {
        Some(Builds::Failed) => "GitHub couldn't build it, so that takes another change of main",
        Some(Builds::None) => "GitHub isn't building it",
        _ => "Try again in some minutes",
    };
    format!("{NO_PROGRAM}. {then}")
}

pub fn cant_update_main(clone: &str) -> String {
    format!("couldn't update main in {clone}: see above")
}

pub fn has_own_main(clone: &str) -> String {
    format!(
        "main in {clone} has commits that GitHub's main hasn't, so nothing was changed. To see them: git -C {clone} log origin/main..main"
    )
}

/// With `--main`, from a release. Without the word it would stay with those.
pub fn is_main_further(clone: &str, how: Option<Builds>) -> String {
    let then = match how {
        Some(Builds::Failed) => {
            "GitHub couldn't build it, so that takes another change of main. Run heel update --main again after that"
        }
        Some(Builds::None) => "GitHub isn't building it",
        _ => "Run heel update --main again in a few minutes",
    };
    format!("main in {clone} is at a version whose program isn't there yet, so nothing was changed. {then}")
}

pub fn cant_switch(clone: &str, to: &str) -> String {
    format!("couldn't switch {clone} to {to}: see above")
}

pub fn cant_switch_to_main(clone: &str) -> String {
    format!("couldn't switch {clone} to main: see above")
}

// --- How it went ---

/// What to add if there is a newer commit of main that has no program yet.
pub fn coming(how: Option<Builds>) -> &'static str {
    match how {
        Some(Builds::Runs) => "A newer one is still being built: run heel update again in a few minutes to get it",
        Some(Builds::Failed) => {
            "There is a newer one, but GitHub couldn't build its program. heel update gets the next one that has one"
        }
        Some(Builds::None) => {
            "There is a newer one, but it has no program, and GitHub isn't building one. heel update gets the next one that has one"
        }
        None => "There is a newer one, but its program isn't there yet: run heel update again in a few minutes",
    }
}

/// `before` and `now`: what `heel --version` says. `tag`: the release that it's at, if it follows those.
pub fn done(before: &str, now: &str, coming: Option<&str>, tag: Option<&str>) -> String {
    let also = coming.map_or_else(String::new, |coming| format!(". {coming}"));
    if now == before {
        return if coming.is_some() { format!("still at {before}{also}") } else { format!("up to date: {before}") };
    }
    let news = tag.map_or_else(String::new, |tag| format!("\nwhat's new: {RELEASES}/tag/{tag}"));
    format!("updated to {now}, from: {before}{also}{news}")
}

pub const NOT_LINKED: &str = "linking it in didn't work: see above. Once that's sorted out, run heel update again";
