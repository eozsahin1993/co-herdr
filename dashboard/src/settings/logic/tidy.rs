//! What a project's file from before has besides settings, and where that belongs: until January 2027 all of a project's was in
//! projects/<project>.md. ../data/files.rs moves it.

use super::lines::{In, Lines, Sorted, To};

/// What `tidy` would do with a project's file.
pub struct Untidy {
    pub after: Sorted,
    /// How many of its settings the file for all projects has too.
    pub same: usize,
}

impl Untidy {
    /// None if it has only settings, and none that the one for all projects says the same of.
    pub fn of(project: &str, own: &Lines, shared: &Lines) -> Option<Self> {
        if own.is_empty() || project.is_empty() {
            return None;
        }
        let after = own.sorted(project, shared);
        let same = own.count().saturating_sub(Lines::of(&after.own).count());
        let is_tidy = after.rules.is_empty() && after.list.is_empty() && same == 0;
        (!is_tidy).then_some(Untidy { after, same })
    }
}

/// The notes with what is moved there in them.
pub fn with_moved(project: &str, notes: &Lines, moved: &Sorted) -> Lines {
    let mut notes = notes.started(In::Notes, project);
    for (block, to) in [(&moved.rules, To::Rules), (&moved.list, To::List)] {
        if !block.is_empty() {
            notes = Lines::of(&notes.with(block, to, true));
        }
    }
    notes
}
