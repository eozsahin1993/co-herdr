//! Which version that is, in words.

use super::logic::{At, Since};

pub fn wrong(word: &str) -> String {
    format!("heel: --version doesn't know {word}. See: heel help --version")
}

pub fn unknown(clone: &str) -> String {
    format!("Heel, version unknown: {clone} isn't a git clone")
}

pub fn version(at: &At) -> String {
    let plain = |tag: &str| tag.strip_prefix('v').unwrap_or(tag).to_owned();
    let mut text = match &at.at {
        Ok(tag) => format!("Heel {}", plain(tag)),
        Err(Since { last, commit, branch }) => {
            let since = match last {
                Some((tag, 1)) => format!("Heel {} and 1 commit since", plain(tag)),
                Some((tag, count)) => format!("Heel {} and {count} commits since", plain(tag)),
                None => "Heel, no release yet".to_owned(),
            };
            let on = branch.as_ref().map_or_else(String::new, |branch| format!(" on {branch}"));
            format!("{since} ({commit}{on})")
        }
    };
    if at.is_changed {
        text += ", with changes of your own";
    }
    text
}
