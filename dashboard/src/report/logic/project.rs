//! What is known of the project itself: whether it's on GitHub and has CI, its pull requests, and how far a branch is.
//! ../data/project.rs asks for it.

use crate::shared::pull::Pull;

#[derive(Clone)]
pub struct Project {
    /// Whether it's on GitHub. One whose GitHub can't be read just now is.
    pub github: bool,
    pub ci: bool,
    pub pulls: Vec<Pull>,
    pub merged: Vec<Pull>,
    /// The branches that work is merged into: the default one, on the remote and here.
    pub default: Vec<String>,
    /// Whether a pull request was ever seen with checks.
    pub checked: bool,
    /// Whether the ones merged before were looked at for checks.
    pub looked_back: bool,
}

/// Until the first look: the most steps there can be.
impl Default for Project {
    fn default() -> Self {
        Project { github: true, ci: true, pulls: vec![], merged: vec![], default: vec![], checked: false, looked_back: false }
    }
}

/// How far a branch is, as far as git knows.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Work {
    /// Nothing is committed on it.
    #[default]
    Fresh,
    Open,
    Merged,
}
