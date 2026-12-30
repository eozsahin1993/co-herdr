//! The topics that wait for a place, as they are in a file, one per repository. ask/queue.rs reads and changes it: for lead/, which puts
//! them there, and for queue/. A session that still runs an older Heel does so in shell, by the same rules.

use super::kept::object;

object! {
    /// A topic in the queue. What isn't said is "", or not there.
    pub struct Entry {
        pub branch: Option<String>,
        /// Since when it waits, in seconds since 1970.
        pub at: Option<f64>,
        /// All that its lead is told first.
        pub brief: Option<String>,
        /// How it's to be started: from which branch, with which command first, and on which model and effort.
        pub base: Option<String>,
        pub setup: Option<String>,
        pub model: Option<String>,
        pub effort: Option<String>,
        /// The process that starts it now, with when that began. One that is gone counts for nothing.
        pub by: Option<String>,
        /// Whether its lead was given the brief.
        pub sent: bool,
        /// It's no topic but a worker of that name, which is being started: so that two at once don't both take the last place. It's here
        /// only while `by` runs.
        pub worker: Option<String>,
    }
}

impl Entry {
    pub fn is(&self, branch: &str) -> bool {
        self.branch.as_deref() == Some(branch)
    }

    /// What its lead is called, and its worktree.
    pub fn name(&self) -> String {
        if let Some(worker) = &self.worker {
            return worker.clone();
        }
        self.branch.as_deref().unwrap_or_default().replace('/', "-")
    }

    pub fn brief(&self) -> Option<&str> {
        self.brief.as_deref().filter(|brief| !brief.is_empty())
    }
}
