//! The topics that wait for a place: the file that has them, and the one way to change it. What is in it is in shared/queue.rs.

use super::lock::locked;
use super::{git, Failed, Result, Why};
use crate::shared::kept::One;
use crate::shared::queue::Entry;
use crate::system::{load, save};
use serde_json::Value;
use std::path::PathBuf;
use std::{fs, io};

/// All that are in it, in its order, for who only shows them: none if they can't be read. Without any such file, nothing is asked.
pub fn entries() -> Vec<Entry> {
    let is_queue = |name: &str| name.starts_with("queue.") && name.ends_with(".json");
    let files = fs::read_dir(crate::state()).into_iter().flatten().flatten();
    if !files.into_iter().any(|file| is_queue(&file.file_name().to_string_lossy())) {
        return vec![];
    }
    file().and_then(|file| listed(&load(&file))).unwrap_or_default()
}

fn listed(all: &Value) -> Option<Vec<Entry>> {
    Some(all.as_array()?.iter().filter_map(Entry::read).collect())
}

/// This repository's, there or not, or None if it never had one. What it's called it says itself: another one can have a folder of the
/// same name, and a folder can be renamed.
pub fn file() -> Option<PathBuf> {
    let id = git::run(&["config", "--local", "--get", "coord.queue"]).ok()?;
    let id = id.trim_end_matches('\n');
    let is_one = !id.is_empty() && id.bytes().all(|c| c.is_ascii_digit() || c.is_ascii_lowercase());
    is_one.then(|| crate::state().join(format!("queue.{id}.json")))
}

/// The same as `entries`, for who goes by them: it fails if they can't be read.
pub fn read() -> Result<Vec<Entry>> {
    file().map_or_else(|| Ok(vec![]), |file| read_in(&file))
}

fn read_in(file: &PathBuf) -> Result<Vec<Entry>> {
    let failed = |why: String| Failed::new(format!("can't read the queued topics in {}", file.display()), Why::Broken(why));
    let text = match fs::read(file) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(vec![]),
        text => text.map_err(|error| failed(error.to_string()))?,
    };
    if text.is_empty() {
        return Ok(vec![]);
    }
    serde_json::from_slice(&text).ok().and_then(|all| listed(&all)).ok_or_else(|| failed("it's no list of topics".to_owned()))
}

/// One change at a time, and never half a file. Without any topic left, the file goes. Nothing is done where there never was one.
pub fn change(change: impl FnOnce(&mut Vec<Entry>)) -> Result<()> {
    let Some(file) = file() else { return Ok(()) };
    let name = file.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    locked(&name, || {
        let before = read_in(&file)?;
        let mut all = before.clone();
        change(&mut all);
        let done = match all.as_slice() {
            same if same == before => return Ok(()),
            [] => fs::remove_file(&file),
            all => save(&file, &all.iter().map(One::written).collect()),
        };
        done.map_err(|error| Failed::new(file.to_string_lossy(), Why::Broken(error.to_string())))
    })?
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::{shell, World, BEGIN};
    use serde_json::json;
    use std::thread;

    /// The functions of queue.sh, as start-lead.sh has them.
    fn in_shell(script: &str) -> (bool, String) {
        let queue = concat!(env!("CARGO_MANIFEST_DIR"), "/../skills/heel-kickoff/queue.sh");
        // git isn't there in a made-up world, and this is all that it's asked.
        let git = "git() { [[ $* != *coord.queue ]] || echo abc; }; die() { echo \"$*\"; exit 1; }";
        shell(&format!("{git}; source '{queue}'; data=$1; {script}"), &[crate::data()], "")
    }

    fn text() -> String {
        fs::read_to_string(file().unwrap()).unwrap()
    }

    /// As start-lead.sh writes them, with what a newer one may add.
    fn some() -> Value {
        json!([
            {"branch": "fix/x", "brief": "it's \"50%\"\n> $HOME \\n off\n", "base": "", "setup": "touch ready", "model": "opus",
             "effort": "high", "by": "12 then", "at": BEGIN as i64},
            {"branch": "fix/y", "brief": "", "base": "main", "setup": "", "model": "", "effort": "", "by": "", "at": BEGIN as i64, "sent": true},
            {"branch": "docs/ä", "at": 1.5, "new": {"a": [1]}, "brief": null},
        ])
    }

    #[test]
    fn both_write_the_same() {
        let w = World::new();
        for (here, there) in [
            ("first", r#"map(select(.branch == "docs/ä")) + map(select(.branch != "docs/ä"))"#),
            ("drop", r#"map(select(.branch != "fix/x"))"#),
            ("sent", r#"map(if .branch == "fix/x" then .sent = true else . end)"#),
        ] {
            w.queue(&some());
            change(|all| match here {
                "first" => all.sort_by_key(|entry| !entry.is("docs/ä")),
                "drop" => all.retain(|entry| !entry.is("fix/x")),
                _ => all[0].sent = true,
            })
            .unwrap();
            let one = text();
            w.queue(&some());
            assert_eq!(in_shell(&format!("on_queue change_queue '{there}'")), (true, String::new()));
            assert_eq!(one, text(), "{here}");
        }
    }

    #[test]
    fn both_read_the_same() {
        let w = World::new();
        w.queue(&some());
        let all: Value = read().unwrap().iter().map(One::written).collect();
        assert_eq!(in_shell("read_queue"), (true, all.to_string()));
        assert_eq!(read().unwrap().iter().map(|entry| entry.brief().is_some()).collect::<Vec<_>>(), [true, false, false]);
        assert_eq!(read().unwrap()[2].name(), "docs-ä");
    }

    #[test]
    fn without_a_change_nothing_is_written_and_without_a_topic_the_file_goes() {
        use std::os::unix::fs::MetadataExt;
        let w = World::new();
        change(|_| panic!("there is none")).unwrap();
        w.queue(&some());
        let file = file().unwrap();
        let which = fs::metadata(&file).unwrap().ino();
        change(|_| ()).unwrap();
        assert_eq!(fs::metadata(&file).unwrap().ino(), which);
        change(|all| all[1].sent = false).unwrap();
        // The brief is the user's words, for nobody else on this computer.
        assert_eq!(fs::metadata(&file).unwrap().mode() & 0o777, 0o600);
        change(Vec::clear).unwrap();
        assert!(!file.exists() && read().unwrap().is_empty());
        assert_eq!(fs::read_dir(crate::state()).unwrap().count(), 0, "something was left there");
    }

    #[test]
    fn a_broken_file_is_said_and_not_written_over() {
        let w = World::new();
        w.queue(&json!([]));
        let file = file().unwrap();
        for broken in [r#"[{"branch":"#, "{}", "5", "\n", "[] []"] {
            fs::write(&file, broken).unwrap();
            let why = format!("can't read the queued topics in {}: it's no list of topics", file.display());
            assert_eq!(read().unwrap_err().to_string(), why, "{broken}");
            assert_eq!(change(|_| panic!("it can't be read")).unwrap_err().to_string(), why);
            assert_eq!(text(), broken);
            assert!(entries().is_empty());
        }
        fs::write(&file, "").unwrap();
        assert!(read().unwrap().is_empty());
    }

    /// The name is part of a path.
    #[test]
    fn only_a_plain_name_is_one() {
        let w = World::new();
        for (name, is_one) in
            [("17731", true), ("a1", true), ("", false), ("../a", false), ("A", false), ("a b", false), ("a\nb", false)]
        {
            w.state().repos.get_mut("app").unwrap().queue = Some(name.to_owned());
            assert_eq!(file().is_some(), is_one, "{name}");
        }
    }

    /// Several sessions, of which some have the older Heel in shell.
    #[test]
    fn both_can_write_at_once() {
        let w = World::new();
        w.queue(&json!([]));
        let (folder, file) = (w.folder().clone(), file().unwrap());
        let there = |n: usize| {
            let queue = concat!(env!("CARGO_MANIFEST_DIR"), "/../skills/heel-kickoff/queue.sh");
            let script = format!(
                r#"set -euo pipefail; git() {{ echo abc; }}; die() {{ echo "$*"; exit 1; }}; data=$1; source '{queue}'
                for i in 1 2 3 4 5; do on_queue change_queue --arg name "s{n}/$i" '. + [{{branch: $name}}]'; done"#
            );
            let mut bash = std::process::Command::new("bash");
            bash.args(["-c", &script, "x"]).arg(folder.join("heel")).spawn().unwrap()
        };
        let mut shells: Vec<_> = (0..2).map(there).collect();
        for n in 0..20 {
            change(|all| all.push(Entry { branch: Some(format!("r/{n}")), ..Entry::default() })).unwrap();
            thread::sleep(std::time::Duration::from_millis(20));
        }
        assert!(shells.iter_mut().all(|shell| shell.wait().unwrap().success()));
        let all: Vec<String> = read().unwrap().iter().map(Entry::name).collect();
        assert_eq!(all.len(), 30, "{all:?}");
        for who in ["s0", "s1", "r"] {
            assert!(all
                .iter()
                .filter(|name| name.starts_with(&format!("{who}-")))
                .is_sorted_by_key(|name| { name.rsplit('-').next().unwrap().parse::<usize>().unwrap() }));
        }
        assert_eq!(fs::read_dir(file.parent().unwrap()).unwrap().count(), 1, "something was left there");
    }
}
