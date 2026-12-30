//! What comes of telling an agent something, and who that is from.

/// Whether it has that now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Told {
    Read,
    /// It works, and gets to it by itself.
    Queued,
    /// It's blocked. Its hook gives it that later.
    Kept,
    /// It has no hook, so nobody can say more.
    Typed,
}

#[derive(Debug, PartialEq)]
pub enum No {
    Gone,
    /// It couldn't be written down or typed, for that reason. Nobody gives it that later.
    Failed(String),
    /// It's in its pane, and its hook hasn't seen it.
    Unread,
}

/// That text with who it's from before it, as its hook goes by that: a lead, or else the coordinator.
pub fn from(is_a_lead: bool, text: &str) -> String {
    let who = if is_a_lead { "From your lead:" } else { "From the coordinator:" };
    let text = text.trim();
    if text.starts_with(who) {
        text.to_owned()
    } else {
        format!("{who} {text}")
    }
}
