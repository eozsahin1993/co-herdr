//! What the parts of the program share: a topic, its agents, its pull request and what CI says of that. Each is written down once,
//! here. Nothing in here asks anything, not even the time: ../ask/ makes these of what it was told, and whoever decides or draws
//! something goes by them.

pub mod agent;
pub mod ci;
pub mod kept;
#[cfg_attr(not(test), allow(dead_code, reason = "for start-lead.sh and bin/resume.sh, once they have moved"))]
pub mod prompt;
pub mod pull;
pub mod queue;
pub mod topic;
pub mod turn;
