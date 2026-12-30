//! The topics that wait for a place, as the heel-kickoff skill's queue.sh keeps them in a file.

/// A topic in the queue, as its file has it.
pub struct Entry {
    pub branch: Option<String>,
    /// Whether it was sent its brief.
    pub sent: bool,
    /// Since when it waits.
    pub at: Option<f64>,
}
