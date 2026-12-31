//! A version as its tag says it: v0.1.0, and nothing before, after or left out.

use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version([u32; 3]);

impl Version {
    pub fn of(tag: &str) -> Option<Self> {
        let numbers: Option<Vec<u32>> = tag.strip_prefix('v')?.split('.').map(number).collect();
        Some(Version(numbers?.try_into().ok()?))
    }

    pub fn tag(&self) -> String {
        format!("v{self}")
    }
}

/// One without a 0 in front.
fn number(text: &str) -> Option<u32> {
    let number: u32 = text.parse().ok()?;
    (number.to_string() == text).then_some(number)
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let [major, minor, patch] = self.0;
        write!(f, "{major}.{minor}.{patch}")
    }
}
