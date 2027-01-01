//! What is a version, and what a clone is at.

/// What a clone has checked out.
#[derive(Debug, PartialEq)]
pub struct At {
    /// Exactly that version, or something else.
    pub at: Result<String, Since>,
    /// With changes of the user's own.
    pub is_changed: bool,
}

/// Where that is.
#[derive(Debug, PartialEq)]
pub struct Since {
    /// The last version before it, and how many commits came since.
    pub last: Option<(String, usize)>,
    /// The first characters of its commit.
    pub commit: String,
    pub branch: Option<String>,
}

/// Whether that tag is a version: v0.1.0, but not v0.1.0-rc.1, v01.0.0 or panes-0123456789ab.
pub fn is_version(tag: &str) -> bool {
    let is_number =
        |part: &str| !part.is_empty() && part.bytes().all(|c| c.is_ascii_digit()) && (part == "0" || !part.starts_with('0'));
    tag.strip_prefix('v').is_some_and(|tag| tag.split('.').count() == 3 && tag.split('.').all(is_number))
}

/// Of the tags of a commit, the highest one first, the version.
pub fn newest(tags: &[String]) -> Option<&str> {
    tags.iter().map(String::as_str).find(|tag| is_version(tag))
}

/// The version that the address of the latest release goes on to. Without a release that's the list of them.
pub fn of_address(address: &str) -> Option<&str> {
    let (_, tag) = address.rsplit_once("/tag/")?;
    is_version(tag).then_some(tag)
}
