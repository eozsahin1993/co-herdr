//! What listen.sh is to listen for and what it has told, so that the next one goes on from there, whoever starts it: heel-listen.json in the
//! repository's git folder. listen/data.rs reads and changes it. It has the number of its version too, 1.

use super::kept::object;

object! {
    pub struct Heard {
        /// The leads that it has seen, as long as their worktrees are there.
        pub leads: Vec<Of>,
        /// The branches whose CI it waits for, until it has told how that ended.
        pub branches: Vec<Asked>,
        /// What it told last, until the next one begins in the same session: from then on that was read.
        pub last: Option<Last>,
    }
}

object! {
    pub struct Of {
        pub name: Option<String>,
        pub tree: Option<String>,
        /// A mark for each thing that was told of it: see listen/logic.rs. The latest are at the end.
        pub told: Vec<String>,
    }
}

object! {
    /// When it was asked for too: asked for once more, as after the next merge, it isn't done with what is told of the one before.
    pub struct Asked {
        pub name: Option<String>,
        pub at: Option<f64>,
    }
}

object! {
    pub struct Last {
        /// The session that it told it to: its process, and when that began.
        pub to: Option<String>,
        pub at: Option<f64>,
        pub lines: Vec<String>,
    }
}

/// How many marks of a lead are kept. What they are about doesn't come again, but for the next one.
const MARKS: usize = 30;
/// herdr doesn't list it any more.
pub const GONE: &str = "gone";

impl Heard {
    pub fn is_asked(&mut self, branch: &str, now: f64) {
        self.branches.retain(|asked| asked.name.as_deref() != Some(branch));
        self.branches.push(Asked { name: Some(branch.to_owned()), at: Some(now), ..Asked::default() });
    }

    pub fn told(&self, name: &str) -> &[String] {
        self.leads.iter().find(|of| of.name.as_deref() == Some(name)).map_or(&[], |of| &of.told)
    }

    /// These are its leads now, each with its worktree, and whether herdr has it, and whoever has no worktree any more is forgotten.
    pub fn knows(&mut self, leads: &[(&str, &str, bool)]) {
        self.leads.retain(|of| leads.iter().any(|(name, ..)| of.name.as_deref() == Some(name)));
        for (name, tree, is_there) in leads {
            let at = self.leads.iter().position(|of| of.name.as_deref() == Some(name));
            let at = at.unwrap_or_else(|| {
                self.leads.push(Of { name: Some((*name).to_owned()), ..Of::default() });
                self.leads.len() - 1
            });
            let of = &mut self.leads[at];
            of.tree = Some((*tree).to_owned());
            // So that it's told again if it goes once more.
            of.told.retain(|mark| !is_there || mark != GONE);
        }
    }

    pub fn is_told(&mut self, name: &str, marks: &[String]) {
        for of in self.leads.iter_mut().filter(|of| of.name.as_deref() == Some(name)) {
            of.told.retain(|mark| !marks.contains(mark));
            of.told.extend_from_slice(marks);
            of.told.drain(..of.told.len().saturating_sub(MARKS));
        }
    }
}
