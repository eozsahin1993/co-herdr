//! The folders for temporary files that Claude Code gives each of its sessions, and no other one:
//!
//! - <tmp>/claude-<user>/s/<number>/scratchpad has what it writes itself. Only the conversation's own record says which number it is.
//! - <tmp>/claude-<user>/<its project>/<its conversation> has what its background commands print.
//!
//! The places and the few fields read here are Claude Code's own and may change: then nothing is found, and nothing goes.

use super::claude_talks::{self as talks, Talk};
use crate::ask::{set, Result};
use crate::installed::may_use;
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

/// Those of that conversation that are there, each by its real path. Nothing if it began elsewhere than in that folder.
pub fn of(talk: &str, began_in: &Path) -> Vec<PathBuf> {
    let its = Talk::of(talk);
    let is_from_there = |talk: &Talk| talk.folder().is_some_and(|folder| Path::new(&folder).starts_with(began_in));
    if its.as_ref().is_some_and(|talk| !is_from_there(talk)) {
        return vec![];
    }
    // A line that is broken says nothing, and the others are as good as before.
    let named = its.iter().flat_map(Talk::scratchpads).flatten().collect();
    there(talk, named)
}

/// Whether a line of that conversation names its scratchpad and can't be read, and no other one names it.
pub fn unread(talk: &str) -> bool {
    let named: Vec<_> = Talk::of(talk).iter().flat_map(Talk::scratchpads).collect();
    !named.is_empty() && named.iter().all(Result::is_err)
}

/// Those of all sessions that run now. Fails if that can't be told of one of them.
pub fn in_use() -> Result<Vec<PathBuf>> {
    let mut all = vec![];
    for talk in talks::all_open()? {
        let named = Talk::of(&talk).iter().flat_map(Talk::scratchpads).collect::<Result<_>>()?;
        all.extend(there(&talk, named));
    }
    Ok(all)
}

/// The conversations that began in that folder, or in one below it.
pub fn talks_in(folder: &Path) -> Vec<String> {
    let its = talks::in_folder(&folder.to_string_lossy()).into_iter().map(Talk);
    let its = its.filter(|talk| talk.folder().is_some_and(|began| Path::new(&began).starts_with(folder)));
    its.map(|talk| talk.id()).collect()
}

/// Of the scratchpads that a conversation names, those that are there, and the other folder that it has, by its id.
fn there(talk: &str, named: Vec<PathBuf>) -> Vec<PathBuf> {
    let mut roots = vec![default_root()];
    let mut all: Vec<PathBuf> = vec![];
    for scratchpad in named {
        if !is_scratchpad(&scratchpad) {
            continue;
        }
        roots.extend(scratchpad.ancestors().nth(3).map(Path::to_owned));
        all.extend(real(&scratchpad, 4));
    }
    if is_id(talk) {
        let projects = roots.iter().filter_map(|root| fs::read_dir(root).ok()).flatten().flatten();
        all.extend(
            projects.filter(|project| project.file_name() != "s").filter_map(|project| real(&project.path().join(talk), 3)),
        );
    }
    all.sort();
    all.dedup();
    all
}

/// What all of this user's are in, if nothing else is set.
fn default_root() -> PathBuf {
    let tmp = set("CLAUDE_CODE_TMPDIR").filter(|tmp| !tmp.is_empty()).map(PathBuf::from);
    #[cfg(test)]
    let tmp = tmp.or_else(|| Some(crate::world::home()?.join("tmp")));
    tmp.unwrap_or_else(|| "/tmp".into()).join(of_user())
}

fn of_user() -> String {
    // SAFETY: it only asks for a number, and never fails.
    format!("claude-{}", unsafe { libc::getuid() })
}

/// Whether it's called as Claude Code calls them: anything else that stands there is never taken for one.
fn is_scratchpad(path: &Path) -> bool {
    let mut names = path.components().rev().map(|name| name.as_os_str().to_string_lossy());
    let mut next = || names.next().unwrap_or_default();
    // A shorter one could be given out again, and be another session's by now.
    let is_number = |name: &str| name.len() == 12 && name.bytes().all(|c| c.is_ascii_digit());
    path.is_absolute() && next() == "scratchpad" && is_number(&next()) && next() == "s" && next() == of_user()
}

/// As Claude Code makes them: 123e4567-e89b-12d3-a456-426614174000.
fn is_id(talk: &str) -> bool {
    let parts: Vec<usize> = talk.split('-').map(str::len).collect();
    parts == [8, 4, 4, 4, 12] && talk.bytes().all(|c| c == b'-' || c.is_ascii_hexdigit())
}

/// Where that folder really is, if it's there and the user's own, and its last `names` are the same there: no link among these is followed.
fn real(folder: &Path, names: usize) -> Option<PathBuf> {
    let real = fs::canonicalize(folder).ok()?;
    let about = fs::symlink_metadata(&real).ok()?;
    let last = |path: &Path| path.components().rev().take(names).map(|name| name.as_os_str().to_owned()).collect::<Vec<_>>();
    // SAFETY: it only asks for a number, and never fails.
    let is_own = about.is_dir() && about.uid() == unsafe { libc::getuid() };
    (is_own && last(&real) == last(folder) && may_use(&real).is_ok()).then_some(real)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::World;
    use serde_json::{json, Value};
    use std::os::unix::fs::symlink;

    const ONE: &str = "00000000-0000-4000-8000-00000000000a";
    const OTHER: &str = "00000000-0000-4000-8000-00000000000b";
    const NONE: [PathBuf; 0] = [];

    /// A conversation that began in that folder, with these entries.
    fn talk(w: &World, id: &str, began_in: &str, entries: &[Value]) {
        let lines = [&[json!({"type": "user", "cwd": began_in})], entries].concat();
        w.write(&format!(".claude/projects/-app/{id}.jsonl"), &lines.iter().map(|line| format!("{line}\n")).collect::<String>());
    }

    fn names(scratchpad: &Path) -> Value {
        json!({"type": "attachment", "attachment": {"type": "environment", "snapshot": {"scratchpadDirectory": scratchpad}}})
    }

    fn folder(path: PathBuf) -> PathBuf {
        fs::create_dir_all(&path).unwrap();
        path
    }

    fn its(talk: &str) -> Vec<PathBuf> {
        of(talk, Path::new("/code/app"))
    }

    #[test]
    fn a_conversation_has_the_scratchpad_that_it_names_and_what_has_its_id() {
        let w = World::new();
        let root = w.folder().join("tmp").join(of_user());
        let (scratchpad, prints) = (folder(root.join("s/000000000012/scratchpad")), folder(root.join("-code-app").join(ONE)));
        folder(root.join("s/000000000013/scratchpad"));
        folder(root.join("-code-app").join(OTHER));
        talk(&w, ONE, "/code/app", &[names(&scratchpad), names(&scratchpad)]);
        assert_eq!(its(ONE), [prints.clone(), scratchpad.clone()]);
        // The other one names none, and what somebody only said doesn't count.
        let said = json!({"type": "user", "message": {"content": names(&scratchpad).to_string()}});
        let other = json!({"type": "user", "attachment": names(&scratchpad)["attachment"]});
        talk(&w, OTHER, "/code/app", &[said, other]);
        assert_eq!(its(OTHER), [root.join("-code-app").join(OTHER)]);
        // Claude Code deletes old conversations. What has the id of one is still its own.
        fs::remove_file(w.folder().join(format!(".claude/projects/-app/{ONE}.jsonl"))).unwrap();
        assert_eq!(its(ONE), [prints]);
        // Another Heel, or another program, can have been meant.
        for none in ["", "s", "-code-app", "..", "00000000"] {
            assert_eq!(its(none), NONE, "{none}");
        }
    }

    #[test]
    fn another_place_for_temporary_files_is_known_by_the_scratchpad() {
        let w = World::new();
        let root = w.folder().join("elsewhere").join(of_user());
        let (scratchpad, prints) = (folder(root.join("s/000000000012/scratchpad")), folder(root.join("-code-app").join(ONE)));
        talk(&w, ONE, "/code/app", &[names(&scratchpad)]);
        assert_eq!(its(ONE), [prints.clone(), scratchpad.clone()]);
        talk(&w, ONE, "/code/app", &[]);
        assert_eq!(its(ONE), NONE);
        w.state().sets.insert("CLAUDE_CODE_TMPDIR", w.folder().join("elsewhere").to_string_lossy().into_owned());
        assert_eq!(its(ONE), [prints]);
    }

    /// Whatever its record says, and wherever a link leads.
    #[test]
    fn only_a_folder_that_is_called_like_one_counts() {
        let w = World::new();
        let root = w.folder().join("tmp").join(of_user());
        let real = folder(root.join("s/000000000012/scratchpad"));
        let others = [
            folder(w.folder().join("Documents")),
            folder(root.join("s/00000000012x/scratchpad")),
            folder(root.join("s/12/scratchpad")),
            folder(root.join("s/0000000000012/scratchpad")),
            folder(root.join("t/000000000012/scratchpad")),
            folder(w.folder().join("tmp/claude-1/s/000000000012/scratchpad")),
            folder(real.join("m")),
            root.join("s/000000000012"),
            root.join("s"),
            root.join("s/000000000099/scratchpad"),
            root.join("s/000000000012/scratchpad/../../../../../Documents"),
            PathBuf::from("s/000000000012/scratchpad"),
            PathBuf::from("/"),
            PathBuf::new(),
        ];
        for other in others {
            talk(&w, ONE, "/code/app", &[names(&other)]);
            assert_eq!(its(ONE), NONE, "{}", other.display());
        }
        // A file, and links to what is there.
        folder(root.join("s/000000000014"));
        folder(root.join("s/000000000015"));
        fs::write(root.join("s/000000000014/scratchpad"), "").unwrap();
        symlink(w.folder().join("Documents"), root.join("s/000000000015/scratchpad")).unwrap();
        symlink(root.join("s/000000000012"), root.join("s/000000000016")).unwrap();
        for number in [14, 15, 16] {
            talk(&w, ONE, "/code/app", &[names(&root.join(format!("s/0000000000{number}/scratchpad")))]);
            assert_eq!(its(ONE), NONE, "{number}");
        }
        folder(w.folder().join("Documents").join(ONE));
        symlink(w.folder().join("Documents"), root.join("-code-app")).unwrap();
        assert_eq!(its(ONE), NONE);
        // Only the folder for all temporary files may be a link, as on a Mac.
        symlink(w.folder().join("tmp"), w.folder().join("private")).unwrap();
        talk(&w, ONE, "/code/app", &[names(&w.folder().join("private").join(of_user()).join("s/000000000012/scratchpad"))]);
        assert_eq!(its(ONE), [real]);
    }

    #[test]
    fn a_conversation_that_began_elsewhere_has_none_here() {
        let w = World::new();
        let root = w.folder().join("tmp").join(of_user());
        let (scratchpad, prints) = (folder(root.join("s/000000000012/scratchpad")), folder(root.join("-code-app").join(ONE)));
        for elsewhere in ["/code/app-2", "/code", "/"] {
            talk(&w, ONE, elsewhere, &[names(&scratchpad)]);
            assert_eq!(its(ONE), NONE, "{elsewhere}");
        }
        talk(&w, ONE, "/code/app/docs", &[names(&scratchpad)]);
        assert_eq!(its(ONE), [prints, scratchpad]);
    }

    #[test]
    fn the_conversations_of_a_folder_are_those_that_began_there() {
        let w = World::new();
        for (kept, id, began) in
            [("-code-app", ONE, "/code/app"), ("-code-app-docs", OTHER, "/code/app/docs"), ("-code-app-2", "x", "/code/app-2")]
        {
            w.write(&format!(".claude/projects/{kept}/{id}.jsonl"), &json!({"type": "user", "cwd": began}).to_string());
        }
        let mut all = talks_in(Path::new("/code/app"));
        all.sort();
        assert_eq!(all, [ONE, OTHER]);
    }

    /// With the process of this test, which surely runs, and one that surely doesn't.
    #[test]
    fn a_session_that_runs_keeps_its_own() {
        let w = World::new();
        let root = w.folder().join("tmp").join(of_user());
        let scratchpad = folder(root.join("s/000000000012/scratchpad"));
        talk(&w, ONE, "/elsewhere", &[names(&scratchpad)]);
        assert_eq!(in_use().unwrap(), NONE);
        w.runs(700, 1, "claude");
        let session = |process: i64, talk: Value| {
            w.write(&format!(".claude/sessions/{process}.json"), &json!({"pid": process, "sessionId": talk}).to_string());
        };
        session(700, json!(ONE));
        session(701, json!(OTHER));
        assert_eq!(in_use().unwrap(), std::slice::from_ref(&scratchpad));
        // What it has can be half written at this moment, or nobody can tell which conversation it is.
        let file = w.folder().join(format!(".claude/projects/-app/{ONE}.jsonl"));
        let whole = fs::read_to_string(&file).unwrap();
        fs::write(&file, whole.clone() + r#"{"type":"attachment","attachment":{"snapshot":{"scratchpadDirectory":"/pr"#).unwrap();
        assert!(in_use().is_err());
        assert_eq!(of(ONE, Path::new("/elsewhere")), [scratchpad]);
        fs::write(&file, whole).unwrap();
        session(700, json!(null));
        assert!(in_use().is_err());
        w.state().processes.clear();
        assert_eq!(in_use().unwrap(), NONE);
    }
}
