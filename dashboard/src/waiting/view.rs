//! What waiting.sh prints, for a coordinator to read, and for a script.

use super::logic::{Stands, Wait};

/// As at the top of waiting.sh.
pub const USAGE: &str = "  waiting.sh              what can go on; nothing if nothing can
  waiting.sh --all        the others too
  waiting.sh --facts      for the report: a line for each that waits, \"<branch> <other> <state>\", with tabs. Changes nothing
  waiting.sh --of <branch>   the state of one that a topic is to wait for";

/// That of the default branch, which is never merged.
pub const DEFAULT: &str = "default";

pub fn word(stands: &Stands) -> &'static str {
    match stands {
        Stands::Open => "open",
        Stands::Merged(_) => "merged",
        Stands::Closed => "closed",
        Stands::Gone => "gone",
        Stands::Unknown => "unknown",
        Stands::Over => "over",
    }
}

pub fn fact(wait: &Wait) -> String {
    format!("{}\t{}\t{}", wait.branch, wait.other, word(&wait.stands))
}

/// Nothing for one that is over. What there is nothing to do about is told only with `all`.
pub fn line(wait: &Wait, all: bool) -> Option<String> {
    let Wait { branch, other, .. } = wait;
    let no_longer = format!("if it needs to wait no longer: topic.sh {branch} go");
    let ask = |how: &str| {
        format!("it waits for {other}, whose {how} without a merge: ask the user what to do with it. And {no_longer}")
    };
    let (what, why) = match wait.stands {
        Stands::Over => return None,
        Stands::Merged(_) => {
            let go_on = "have its lead take in the latest default branch and go on";
            ("go", format!("it waited for {other}, which is merged now: {go_on}. Or {no_longer}"))
        }
        Stands::Closed => ("ask", ask("pull request was closed")),
        Stands::Gone => ("ask", ask("branch is gone")),
        Stands::Open | Stands::Unknown if all => ("still", format!("it waits until {other} is merged")),
        Stands::Open | Stands::Unknown => return None,
    };
    Some(format!("{what:<5} {branch:<32} {why}"))
}
