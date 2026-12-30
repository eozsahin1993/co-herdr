//! What may be done about an agent that the user has an answer for.

#[derive(Debug, PartialEq)]
pub enum Does {
    /// It asks something, so that is closed first: herdr refuses a prompt to one that is blocked.
    Closes,
    /// Its turn is over, so it can just be told.
    Tells,
    /// It has gone on.
    Nothing,
}

/// By its state in herdr.
pub fn does(state: &str) -> Does {
    match state {
        "blocked" => Does::Closes,
        "idle" | "done" => Does::Tells,
        _ => Does::Nothing,
    }
}

/// Why it doesn't get the answer.
#[derive(Debug, PartialEq)]
pub enum No {
    Gone,
    /// Closing that would deny it.
    Approval,
    /// Its state in herdr.
    WentOn(String),
    /// By now it shows something else.
    Another,
    StaysOpen,
    /// herdr couldn't close it, and says why.
    Failed(String),
    /// It's closed, or there was nothing to close, and the answer still didn't get there.
    Untold {
        why: crate::tell_agent::logic::No,
        was_closed: bool,
    },
}
