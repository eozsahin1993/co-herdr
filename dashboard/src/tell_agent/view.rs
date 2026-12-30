//! What tell-agent.sh says.

use super::logic::{No, Told};

pub const USAGE: &str = "usage: tell-agent.sh <agent> '<text>', or - to read the text from stdin";

pub fn told(agent: &str, how: Told) -> String {
    match how {
        Told::Read => format!("{agent} has read it"),
        Told::Queued => {
            format!("{agent} is working, and reads it between two steps or right after this turn. wait-agent.sh and listen.sh say so if not")
        }
        Told::Kept => format!("{agent} is blocked, so it's kept: it gets it with the user's answer, or at the end of its turn. wait-agent.sh and listen.sh say so if not"),
        Told::Typed => format!("typed into the pane of {agent}. It has no hook that says whether it was read"),
    }
}

pub fn why_not(agent: &str, no: &No) -> String {
    match no {
        No::Gone => format!("no live agent named {agent}, so nothing was sent"),
        No::Failed(why) => format!("{why}. {agent} didn't get it"),
        No::Unread => {
            format!("it's typed into the pane of {agent}, but wasn't read so far: look with herdr agent read {agent} before you send it again")
        }
    }
}
