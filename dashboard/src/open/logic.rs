//! What `heel open` was called with, what the project has already, and what is still in the way of a first start.

use crate::resume::logic::is_name;
use crate::shared::coordinator::is_called_so;
use crate::shared::topic::Space;
use serde_json::Value;

/// Where a project is: the folder of its main checkout, without a link in its path.
#[derive(Clone, Debug, PartialEq)]
pub struct Project {
    pub folder: String,
    /// The git folder that all its worktrees share. None without a repository.
    pub common: Option<String>,
}

impl Project {
    /// Given that git folder, the project is the folder that it's in.
    pub fn folder_of(common: &str) -> &str {
        match common.trim_end_matches('/').rsplit_once('/') {
            Some(("", _)) | None => "/",
            Some((folder, _)) => folder,
        }
    }

    pub fn name(&self) -> &str {
        self.folder.rsplit('/').next().unwrap_or_default()
    }

    /// Whether that workspace can be the one of its coordinator. One without a worktree can also be of another project: only its panes
    /// say that. But the main checkout of a repo named like my-coord is none.
    pub fn may_have(&self, space: &Space) -> bool {
        is_called_so(space)
            && match (&self.common, space.linked) {
                (Some(common), true) => space.repo.as_ref() == Some(common),
                (None, true) => false,
                (Some(_), false) => space.label != self.name(),
                (None, false) => true,
            }
    }
}

/// Who opens it.
#[derive(Debug, PartialEq)]
pub enum By {
    /// The key in herdr, which runs this in the background. With the folder of the pane that the user is in, if herdr says one.
    Key(Option<String>),
    /// The window that the key opens then.
    Window,
    /// The user, who typed it.
    Typed,
}

#[derive(Debug, PartialEq)]
pub enum Wrong<'a> {
    Unknown(&'a str),
    Second(&'a str),
}

/// The folder that was named, if one was.
pub fn call<'a>(words: &[&'a str]) -> Result<Option<&'a str>, Wrong<'a>> {
    match words {
        [_, second, ..] => Err(Wrong::Second(second)),
        [flag] if flag.starts_with('-') => Err(Wrong::Unknown(flag)),
        [folder] => Ok(Some(folder).copied().filter(|folder| !folder.is_empty())),
        [] => Ok(None),
    }
}

/// The folder that the user is in, by what herdr tells a plugin whose key was pressed.
pub fn folder_in(context: &str) -> Option<String> {
    let context: Value = serde_json::from_str(context).ok()?;
    ["focused_pane_cwd", "workspace_cwd"].iter().find_map(|name| context[name].as_str()).map(str::to_owned)
}

/// A coordinator that is open in herdr.
#[derive(Clone, Debug, PartialEq)]
pub struct Open {
    /// Its workspace, and what that is called.
    pub space: String,
    pub label: String,
    /// Its name in herdr.
    pub who: String,
}

/// Whether a coordinator can be called that in herdr.
pub fn is_coordinators(who: &str) -> bool {
    who.ends_with("-coord") && is_name(who)
}

/// Each worktree with a branch in git's list of them, and that branch.
pub fn worktrees(list: &str) -> Vec<(&str, &str)> {
    let mut folder = "";
    let mut all = vec![];
    for line in list.lines() {
        if let Some(path) = line.strip_prefix("worktree ") {
            folder = path;
        } else if let Some(branch) = line.strip_prefix("branch refs/heads/") {
            all.push((folder, branch));
        }
    }
    all
}

/// Why no coordinator can start in a project.
#[derive(Debug, PartialEq)]
pub enum Cant {
    /// It's the home folder, or that of the whole disk.
    NoProject,
    NotInstalled(&'static str),
    NoCommit,
}

/// Whether that answer is a yes, where only Enter means `without`.
pub fn is_yes(answer: Option<&str>, without: bool) -> bool {
    match answer.map(|answer| answer.trim().to_lowercase()).as_deref() {
        None => false,
        Some("") => without,
        Some(answer) => ["y", "yes"].contains(&answer),
    }
}
