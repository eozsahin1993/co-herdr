//! What git says of a clone, and which release GitHub has.

use super::logic::{newest, of_address, At, Since};
use crate::ask::{self, git};

const LATEST: &str = "https://github.com/eozsahin1993/herdr-heel/releases/latest";

/// What a clone is at. None if it's no git clone.
pub fn look(clone: &str) -> Option<At> {
    let clone = git::At(clone);
    if !clone.is_clone() {
        return None;
    }
    let tag = newest(&clone.tags().unwrap_or_default()).map(str::to_owned);
    let since = || {
        let last = clone.last_tag("v[0-9]*.[0-9]*.[0-9]*", "*-*").map(|tag| {
            let count = clone.count(&tag, "HEAD");
            (tag, count)
        });
        Since { last, commit: clone.short_head().unwrap_or_default(), branch: clone.on() }
    };
    let at = tag.ok_or_else(since);
    Some(At { at, is_changed: clone.has_changes().unwrap_or(false) })
}

/// The tag of the latest release, or None if there is none. It fails if GitHub can't be asked. Not from the tags: one whose checks
/// failed has no release. GitHub leaves out prereleases here, so the programs of single commits (panes-<key>) never count.
pub fn latest_release() -> ask::Result<Option<String>> {
    let how = ["-fsSIL", "--retry", "2", "--connect-timeout", "10", "--max-time", "30", "-o", "/dev/null"];
    let address = ask::run_to_its_end("curl", &[&how[..], &["-w", "%{url_effective}", LATEST]].concat())?;
    Ok(of_address(&address).map(str::to_owned))
}
