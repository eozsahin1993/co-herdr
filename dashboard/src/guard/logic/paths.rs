//! Where a coordinator may write.

use super::bytes::after;
use super::{Env, Text, UNKNOWN};

pub struct Places {
    pub home: Text,
    /// Temporary folders, and the one for plans, each with a / at its end.
    free: Vec<Text>,
}

impl Places {
    pub fn new(env: &Env) -> Self {
        let home = env.get(&b"HOME"[..]).cloned().unwrap_or_default();
        let mut free: Vec<Text> =
            ["/tmp", "/private/tmp", "/var/tmp", "/private/var/tmp", "/var/folders", "/private/var/folders", "/dev"]
                .map(|folder| folder.into())
                .into();
        for name in ["TMPDIR", "CLAUDE_CODE_TMPDIR"] {
            free.extend(
                env.get(name.as_bytes()).filter(|folder| folder.len() > 1 && folder[0] == b'/').map(|folder| tidy(folder)),
            );
        }
        free.push([&home[..], b"/.claude/plans"].concat());
        free.iter_mut().for_each(|folder| folder.push(b'/'));
        Places { home, free }
    }

    /// Whether a coordinator may write at that full path: also in its memory, ~/.claude/projects/<project>/memory.
    pub fn has(&self, path: &[u8]) -> bool {
        let path = [path, b"/"].concat();
        let projects = [&self.home[..], b"/.claude/projects/"].concat();
        let in_project = path.strip_prefix(&projects[..]).filter(|rest| !rest.starts_with(b"/"));
        self.free.iter().any(|folder| path.starts_with(folder))
            || in_project.is_some_and(|rest| after(rest, |c| c != b'/').starts_with(b"/memory/"))
    }
}

/// Without . and .. and double slashes.
fn tidy(path: &[u8]) -> Text {
    let mut parts: Vec<&[u8]> = Vec::new();
    for part in path.split(|&c| c == b'/') {
        match part {
            b"" | b"." => {}
            b".." => drop(parts.pop()),
            part => parts.push(part),
        }
    }
    parts.iter().flat_map(|part| [b"/", *part].concat()).collect()
}

/// From the root. None for one that begins with something unknown, or that is in an unknown folder.
pub fn full(path: &[u8], folder: &[u8]) -> Option<Text> {
    let is_unknown = |path: &[u8]| path.first() == Some(&UNKNOWN);
    if path.starts_with(b"/") {
        return Some(tidy(path));
    }
    (!is_unknown(path) && !is_unknown(folder)).then(|| tidy(&[folder, b"/", path].concat()))
}
