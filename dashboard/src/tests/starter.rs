//! bin/starter.sh, which the old paths of the scripts are links to. It's run for real, in a clone made up for it, whose program is a
//! small script that says what it was given.

use std::fs;
use std::io::Write as _;
use std::os::unix::fs::{symlink, PermissionsExt as _};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

/// All that open sessions, skills and roles may still call, and the program does. None of them may go.
const OLD_PATHS: &[&str] = &[
    "dashboard/open.sh",
    "dashboard/show.sh",
    "dashboard/sidebar.sh",
    "skills/heel-cleanup/sweep-loop.sh",
    "skills/heel-cleanup/sweep.sh",
    "skills/heel-kickoff/order.sh",
    "skills/heel-kickoff/queue.sh",
    "skills/heel-kickoff/start-lead.sh",
    "skills/heel-kickoff/start-worker.sh",
    "skills/heel-review/review.sh",
    "skills/heel-review/reviewing.sh",
    "skills/heel-watch/answer.sh",
    "skills/heel-watch/handover.sh",
    "skills/heel-watch/listen.sh",
    "skills/heel-watch/may-merge.sh",
    "skills/heel-watch/quiet.sh",
    "skills/heel-watch/tell-agent.sh",
    "skills/heel-watch/topic.sh",
    "skills/heel-watch/wait-agent.sh",
    "skills/heel-watch/waiting.sh",
    "skills/heel-watch/watch-ci.sh",
    "skills/heel/cleanup.sh",
    "skills/heel/start.sh",
];

/// Those whose command isn't called as they are.
const OTHERS: &[(&str, &str)] = &[("open.sh", "layout"), ("start.sh", "start-coordinator"), ("sweep-loop.sh", "sweep-loop.sh")];

/// Whether all of that usage, and no more, is a part of its own in what is written at the top of a command's mod.rs. Its examples are
/// two columns further in there.
pub fn is_at_the_top(usage: &str, module: &str) -> bool {
    let top = module.lines().map_while(|line| line.strip_prefix("//!")).map(|line| line.strip_prefix(' ').unwrap_or(line));
    let top: Vec<String> =
        top.map(|line| line.strip_prefix("    ").map_or(line.to_owned(), |line| format!("  {line}"))).collect();
    format!("{}\n\n", top.join("\n")).contains(&format!("\n\n{usage}\n\n"))
}

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").canonicalize().unwrap()
}

/// What the program is there: it says what it was given, one line for each word, and ends with 7.
const SAYS: &str = "#!/bin/sh\n[ \"$1\" != theme ] || exit 0\nprintf '<%s>\\n' \"$@\"\ncat\nexit 7\n";

/// A clone with the starter, two old paths, one of them nearer to it, and what a program is named after and fetched by. It goes with
/// the test.
struct Clone(PathBuf);

impl Clone {
    fn new() -> Clone {
        static COUNT: AtomicUsize = AtomicUsize::new(0);
        let name = format!("heel-starter-{}-{}", std::process::id(), COUNT.fetch_add(1, Relaxed));
        let clone = Clone(std::env::temp_dir().canonicalize().unwrap().join(name));
        for folder in ["bin", "agents", "skills/heel-watch", "dashboard/src", "published"] {
            fs::create_dir_all(clone.0.join(folder)).unwrap();
        }
        let shell = ["binary.sh", "fetch.sh", "settings-program.sh", "sources.sh"].map(|name| format!("dashboard/{name}"));
        for file in shell.iter().map(String::as_str).chain(["bin/starter.sh"]) {
            fs::copy(repo().join(file), clone.0.join(file)).unwrap();
        }
        for source in ["agents/a.rs", "dashboard/src/main.rs", "dashboard/Cargo.toml", "dashboard/Cargo.lock"] {
            fs::write(clone.0.join(source), source).unwrap();
        }
        fs::create_dir_all(clone.0.join("dashboard/src/settings")).unwrap();
        fs::write(clone.0.join("dashboard/src/settings/mod.rs"), "").unwrap();
        symlink("../../bin/starter.sh", clone.0.join("skills/heel-watch/topic.sh")).unwrap();
        symlink("../bin/starter.sh", clone.0.join("dashboard/show.sh")).unwrap();
        clone
    }

    /// Runs that in a folder of the clone, with those words, and gives it `given` to read.
    fn runs(&self, folder: &str, command: &[&str], given: &str) -> Output {
        let (command, words) = command.split_first().unwrap();
        let mut run = Command::new(command);
        run.args(words).current_dir(self.0.join(folder)).env("HOME", &self.0).env("HEEL_FETCH_PAUSE", "0");
        run.env("HEEL_PANES_URL", format!("file://{}/published", self.0.display())).env_remove("CDPATH");
        let mut run = run.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
        let _ = run.stdin.take().unwrap().write_all(given.as_bytes()); // one that fails first reads nothing
        run.wait_with_output().unwrap()
    }

    /// The program is there to be fetched, for whatever machine this is.
    fn publishes(&self) {
        let key = self.runs("dashboard", &["bash", "-c", "source ./binary.sh; printf %s \"$program_key\""], "");
        let folder = self.0.join(format!("published/panes-{}", String::from_utf8(key.stdout).unwrap()));
        fs::create_dir_all(&folder).unwrap();
        let sum = self.runs("", &["bash", "-c", "{ sha256sum || shasum -a 256; } 2>/dev/null"], SAYS);
        let sum = String::from_utf8(sum.stdout).unwrap();
        let sum = sum.split_whitespace().next().unwrap();
        let mut sums = String::new();
        for name in ["heel-macos-arm64", "heel-macos-x86_64", "heel-linux-arm64", "heel-linux-x86_64"] {
            fs::write(folder.join(name), SAYS).unwrap();
            sums += &format!("{sum}  {name}\n");
        }
        fs::write(folder.join("SHA256SUMS"), sums).unwrap();
    }
}

impl Drop for Clone {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn text(out: &[u8]) -> &str {
    std::str::from_utf8(out).unwrap()
}

#[test]
fn each_old_path_leads_to_the_command_of_its_name() {
    let (repo, main) = (repo(), include_str!("../main.rs"));
    let starter = repo.join("bin/starter.sh");
    assert!(starter.metadata().unwrap().permissions().mode() & 0o111 == 0o111, "it can't be run");
    let folders = fs::read_dir(repo.join("skills")).unwrap().map(|folder| folder.unwrap().path());
    let all = folders.chain(["bin", "dashboard"].map(|name| repo.join(name))).filter(|folder| folder.is_dir());
    let all = all.flat_map(|folder| fs::read_dir(folder).unwrap()).map(|file| file.unwrap().path());
    let mut links: Vec<PathBuf> = all.filter(|path| path.is_symlink() && path.extension() == Some("sh".as_ref())).collect();
    links.sort();
    for link in &links {
        assert_eq!(link.canonicalize().ok().as_ref(), Some(&starter), "{}", link.display());
        // Within the clone, wherever that is.
        assert!(fs::read_link(link).unwrap().is_relative(), "{}", link.display());
        let (name, file) = [link.file_stem(), link.file_name()].map(|name| name.unwrap().to_str().unwrap()).into();
        let command = OTHERS.iter().find(|(other, _)| *other == file).map_or(name, |(_, command)| command);
        assert!(main.contains(&format!("\n        [\"{command}\", ref ")), "the program has no command {command}");
    }
    for path in OLD_PATHS {
        assert!(links.contains(&repo.join(path)), "{path} is gone");
    }
}

#[test]
fn it_hands_on_all_that_it_was_given() {
    let clone = Clone::new();
    clone.publishes();
    // As ~/.claude/skills has it, which is a link to the skill's folder.
    symlink("../skills/heel-watch", clone.0.join("published/linked")).unwrap();
    let path = clone.0.join("skills/heel-watch/topic.sh");
    let in_path = format!("PATH={}:{}", path.parent().unwrap().display(), std::env::var("PATH").unwrap());
    for (folder, command) in [
        ("", &[path.to_str().unwrap()] as &[&str]), // the first one gets the program
        ("", &["skills/heel-watch/topic.sh"]),
        ("published", &["linked/topic.sh"]),
        ("skills/heel-watch", &["./topic.sh"]),
        ("skills/heel-watch", &["bash", "topic.sh"]),
        ("published/linked", &["bash", "../../skills/heel-watch/topic.sh"]),
        ("", &["env", &in_path, "topic.sh"]),
        ("", &["env", &in_path, "bash", "topic.sh"]),
    ] {
        let words = ["feat/x", "", "two  words", "*", "a\nb", "-n", "$HOME"];
        let end = clone.runs(folder, &[command, &words].concat(), "one\ntwo\n");
        let said = "<topic>\n<feat/x>\n<>\n<two  words>\n<*>\n<a\nb>\n<-n>\n<$HOME>\none\ntwo\n";
        assert_eq!((text(&end.stdout), end.status.code()), (said, Some(7)), "{command:?}: {}", text(&end.stderr));
    }
    assert_eq!(text(&clone.runs("", &["skills/heel-watch/topic.sh"], "").stdout), "<topic>\n");
    assert_eq!(text(&clone.runs("skills", &["../dashboard/show.sh", "a b"], "").stdout), "<show>\n<a b>\n");
    for (file, command) in OTHERS {
        symlink("../../bin/starter.sh", clone.0.join("skills/heel-watch").join(file)).unwrap();
        let said = clone.runs("", &[&format!("skills/heel-watch/{file}"), "a b"], "");
        assert_eq!(text(&said.stdout), format!("<{command}>\n<a b>\n"));
    }
}

/// As in a copy of the clone that was made with all links followed: then nothing says where the clone is.
#[test]
fn a_copy_of_it_says_what_is_wrong() {
    let clone = Clone::new();
    clone.publishes();
    fs::copy(clone.0.join("bin/starter.sh"), clone.0.join("skills/topic.sh")).unwrap();
    let end = clone.runs("skills", &["bash", "topic.sh", "feat/x"], "");
    let says = "topic.sh has to be a link to bin/starter.sh of Heel's clone, and it's a file of its own\n";
    assert_eq!((text(&end.stdout), text(&end.stderr), end.status.code()), ("", says, Some(1)));
}

/// As after an update, before the new one is there. Whoever goes by the answer is told so, and how to get it.
#[test]
fn without_the_program_it_fails_and_says_so() {
    let end = Clone::new().runs("", &["skills/heel-watch/topic.sh", "feat/x"], "");
    assert_eq!((text(&end.stdout), end.status.code()), ("", Some(1)));
    assert!(text(&end.stderr).contains("it isn't published yet for this version"), "{}", text(&end.stderr));
}
