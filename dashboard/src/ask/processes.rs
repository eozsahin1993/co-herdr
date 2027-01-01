//! The processes on this computer: which one has started which.

use super::{herdr, run, set};
use crate::time::now;
use std::collections::BTreeSet;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::time::Duration;
use std::{fs, io, thread};

/// That of the agent that has this program run. Claude Code names it. For any other, it's the one right below its pane's shell.
pub fn agent() -> Option<i64> {
    claude().or_else(|| below(herdr::front(&herdr::pane()?)?["shell_pid"].as_i64()?, std::process::id().into()))
}

/// The Claude Code that has this program run.
pub fn claude() -> Option<i64> {
    set("CLAUDE_PID")?.parse().ok().filter(|process| *process > 0)
}

/// Of that process and those that it was started by, the one that the shell has started.
fn below(shell: i64, process: i64) -> Option<i64> {
    let all = parents()?;
    let above = |of: &i64| all.iter().find(|(process, _)| process == of).map(|(_, parent)| *parent).filter(|above| *above > 1);
    // As many steps as there are processes: the list isn't made in one moment, so it could lead round in a circle.
    std::iter::successors(Some(process), above).take(all.len()).find(|one| above(one) == Some(shell))
}

/// What each process on this computer was started with, a line for each. None if that can't be told.
pub fn commands() -> Option<String> {
    run("ps", &["-axww", "-o", "command="]).ok().filter(|all| !all.trim().is_empty())
}

/// Each process and its parent. Linux has them in files, and a small one has no ps.
pub fn parents() -> Option<Vec<(i64, i64)>> {
    let files = proc();
    if fs::read(files.join("self/status")).is_err() {
        let list = run("ps", &["-axo", "pid=,ppid="]).ok()?;
        return Some(list.lines().filter_map(|line| pair(line.split_whitespace())).collect());
    }
    let is_process = |name: &str| name.starts_with(|c: char| c.is_ascii_digit());
    let its = |entry: fs::DirEntry| {
        // One can end while this reads.
        let status = entry
            .file_name()
            .to_str()
            .filter(|name| is_process(name))
            .and_then(|_| fs::read(entry.path().join("status")).ok())?;
        let status = String::from_utf8_lossy(&status);
        let value = |name: &str| status.lines().find_map(|line| line.strip_prefix(name)).map(str::trim);
        pair([value("Pid:")?, value("PPid:")?].into_iter())
    };
    Some(fs::read_dir(files).ok()?.flatten().filter_map(its).collect())
}

/// What this user's processes have as their folder or have open, each by its real path, as the system writes it. If that can't be
/// told, it's the name of the one that lets nobody look at it, or nothing. Linux has it in files, and a small one has no lsof.
pub fn open_files() -> Result<Vec<String>, String> {
    let files = proc();
    if fs::read(files.join("self/status")).is_ok() {
        return open_in(&files);
    }
    // SAFETY: it only asks for a number, and never fails.
    let me = unsafe { libc::getuid() }.to_string();
    let list = run("lsof", &["-nP", "-w", "-u", &me, "-Fpn"]).map_err(|_| String::new())?;
    // It knows this process too, or it doesn't see what there is.
    let sees = list.lines().any(|line| line.strip_prefix('p') == Some(&std::process::id().to_string()));
    sees.then(|| list.lines().filter_map(|line| line.strip_prefix('n')).map(str::to_owned).collect()).ok_or_else(String::new)
}

/// Where something is mounted, on Linux: another folder of the same disk looks like a plain one there. None if that can't be told.
pub fn mounts() -> Option<Vec<String>> {
    let its = proc().join("self");
    if fs::read(its.join("status")).is_err() {
        return Some(vec![]);
    }
    // "36 35 98:0 /from /to rw - ext4 /dev/sda1 rw", and a space in a name is written as \040.
    let all = fs::read(its.join("mountinfo")).ok()?;
    Some(String::from_utf8_lossy(&all).lines().filter_map(|line| line.split(' ').nth(4)).map(str::to_owned).collect())
}

/// Those that let nobody look at them, not even their own user, as they keep the keys or the login, or may do more than the user: systemd's
/// of each user can wake the computer up, and KDE's desktop goes before others. No agent starts them, and none of them works in a folder.
const KEEPERS: [&str; 8] =
    ["systemd", "kwin_wayland", "(sd-pam)", "sshd", "sshd-session", "ssh-agent", "gpg-agent", "gnome-keyring-d"];

/// One that is ending can't be looked at either, for a moment before it says so. Then all are looked at anew, as it can have started
/// another one meanwhile.
fn open_in(files: &Path) -> Result<Vec<String>, String> {
    let again = || {
        thread::sleep(Duration::from_millis(20));
        open_now(files)
    };
    (0..25).fold(open_now(files), |open, _| open.or_else(|_| again()))
}

fn open_now(files: &Path) -> Result<Vec<String>, String> {
    let me = fs::metadata(files.join("self/status")).map_err(|_| String::new())?.uid();
    let mut all = vec![];
    for process in fs::read_dir(files).map_err(|_| String::new())?.flatten() {
        let folder = process.path();
        let is_process = process.file_name().to_string_lossy().bytes().all(|c| c.is_ascii_digit());
        if !is_process || fs::metadata(&folder).map_or(true, |about| about.uid() != me) {
            continue;
        }
        match open_by(&folder).map_err(|_| hides(&folder)) {
            Ok(its) => all.extend(its),
            Err(None) => {}
            Err(Some(name)) => return Err(name),
        }
    }
    Ok(all)
}

fn open_by(process: &Path) -> io::Result<Vec<String>> {
    let mut links = vec![process.join("cwd"), process.join("root"), process.join("exe")];
    links.extend(fs::read_dir(process.join("fd"))?.flatten().map(|file| file.path()));
    let mut all = vec![];
    for link in links {
        match fs::read_link(link) {
            Ok(leads) => all.push(leads.to_string_lossy().into_owned()),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {} // it's closed by now
            Err(error) => return Err(error),
        }
    }
    // And what it has in its memory: the path is at the end of each line.
    let maps = fs::read(process.join("maps"))?;
    all.extend(String::from_utf8_lossy(&maps).lines().filter_map(|line| Some(line[line.find('/')?..].to_owned())));
    Ok(all)
}

/// The name of one that can't be looked at. None if it has nothing open that counts: it has ended, or it's one of those.
fn hides(process: &Path) -> Option<String> {
    let stat = fs::read(process.join("stat")).ok()?;
    // "7 (its name) S ...", and the name can have brackets of its own.
    let stat = String::from_utf8_lossy(&stat);
    let Some((name, state)) = stat.split_once('(').and_then(|(_, rest)| rest.rsplit_once(')')) else {
        return Some(String::new());
    };
    let has_none = state.trim_start().starts_with(['Z', 'X']) || KEEPERS.contains(&name);
    (!has_none).then(|| name.chars().filter(|c| !c.is_control()).collect())
}

fn pair<'a>(mut words: impl Iterator<Item = &'a str>) -> Option<(i64, i64)> {
    Some((words.next()?.parse().ok()?, words.next()?.parse().ok()?))
}

/// The shell's tests have one of their own.
fn proc() -> PathBuf {
    #[cfg(test)]
    if let Some(home) = crate::world::home() {
        return home.join("proc");
    }
    std::env::var_os("HEEL_PROC").filter(|folder| !folder.is_empty()).map_or_else(|| "/proc".into(), PathBuf::from)
}

/// What each of them was started with, in the order of letters. None if that can't be told, also of only one of them.
pub fn words_of(processes: &BTreeSet<i64>) -> Option<Vec<String>> {
    if processes.is_empty() {
        return Some(vec![]);
    }
    let which: Vec<String> = processes.iter().map(i64::to_string).collect();
    let list = run("ps", &["-ww", "-o", "args=", "-p", &which.join(",")]).ok()?;
    let mut all: Vec<String> = list.lines().map(|line| line.trim_end().to_owned()).collect();
    all.sort();
    (all.len() == processes.len()).then_some(all)
}

/// The process group of this program: it's in front in the pane where someone has typed the command that this is.
pub fn group() -> i64 {
    #[cfg(test)]
    if let Some(group) = crate::world::group() {
        return group;
    }
    // SAFETY: it only asks for a number, and never fails.
    unsafe { libc::getpgrp() }.into()
}

/// Whether that process has started within the last minute. None if that can't be told.
pub fn is_new(process: i64) -> Option<bool> {
    Some(age(process)? < 60)
}

/// Whether the one started within a minute after the other one. None if that can't be told.
pub fn came_with(one: i64, other: i64) -> Option<bool> {
    Some(age(other)?.saturating_sub(age(one)?) < 60)
}

/// When that process began. None if that can't be told.
pub fn began(process: i64) -> Option<f64> {
    Some(now() - age(process)? as f64)
}

/// Those processes, all that they have started, what those have started, and so on. Only themselves if that can't be told.
pub fn with_all_below(mut its: BTreeSet<i64>) -> BTreeSet<i64> {
    let all = parents().unwrap_or_default();
    loop {
        let is_new = |(one, parent): &&(i64, i64)| its.contains(parent) && !its.contains(one);
        let new: Vec<i64> = all.iter().filter(is_new).map(|(one, _)| *one).collect();
        if new.is_empty() {
            return its;
        }
        its.extend(new);
    }
}

/// For how many seconds that process has run.
fn age(process: i64) -> Option<u64> {
    seconds(&run("ps", &["-o", "etime=", "-p", &process.to_string()]).ok()?)
}

/// By what ps says, such as 00:42, 05:12 or 2-00:05:12.
fn seconds(age: &str) -> Option<u64> {
    let (days, time) = age.trim().rsplit_once('-').unwrap_or(("0", age.trim()));
    let time = time.split(':').try_fold(0, |sum: u64, part| Some(sum * 60 + part.parse::<u64>().ok()?))?;
    Some(days.parse::<u64>().ok()? * 86400 + time)
}

/// Whether that process is there, and one that this program may end.
pub fn is_there(process: i64) -> bool {
    tell(process, 0)
}

/// Asks that process to end, as closing its terminal does. False if it's gone, or can't be told.
pub fn end(process: i64) -> bool {
    tell(process, libc::SIGTERM)
}

fn tell(process: i64, signal: libc::c_int) -> bool {
    // 0 and all below it are whole groups, and 1 has started all others.
    let Some(process) = libc::pid_t::try_from(process).ok().filter(|process| *process > 1) else { return false };
    #[cfg(test)]
    if let Some(heard) = crate::world::hears(process, signal) {
        return heard;
    }
    // SAFETY: a signal to one process. 0 only asks whether it's there.
    unsafe { libc::kill(process, signal) == 0 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::{Command, Stdio};

    /// With the real ps.
    #[test]
    fn what_each_was_started_with_is_known_as_long_as_all_are_there() {
        let mut all = ["61", "60", "61"].map(|seconds| Command::new("sleep").arg(seconds).spawn().unwrap());
        let which: BTreeSet<i64> = all.iter().map(|one| one.id().into()).collect();
        let words = words_of(&which);
        all.iter_mut().for_each(|one| one.kill().unwrap());
        all[0].wait().unwrap();
        let then = words_of(&which);
        all.iter_mut().for_each(|one| assert!(one.wait().is_ok()));
        assert_eq!(words, Some(["sleep 60", "sleep 61", "sleep 61"].map(str::to_owned).to_vec()));
        assert_eq!((then, words_of(&BTreeSet::new())), (None, Some(vec![])));
    }

    /// With the real lsof, or the files of a Linux.
    #[test]
    fn what_a_process_has_as_its_folder_or_has_open_is_known() {
        let folder = crate::system::new_folder(&std::env::temp_dir().canonicalize().unwrap(), "heel-open-").unwrap();
        for one in ["at", "has", "none"] {
            fs::create_dir(folder.join(one)).unwrap();
        }
        let sleeps = |at: &Path, file: Stdio| Command::new("sleep").arg("60").current_dir(at).stdin(file).spawn().unwrap();
        fs::write(folder.join("has/file"), "").unwrap();
        let file = fs::File::open(folder.join("has/file")).unwrap();
        let mut both = [sleeps(&folder.join("at"), Stdio::null()), sleeps(Path::new("/"), file.into())];
        let open = || {
            // On a full machine one can take long to end.
            let all = (0..20).find_map(|_| open_files().ok()).unwrap_or_else(|| open_files().unwrap());
            ["at", "has/file", "none"].map(|one| all.iter().any(|open| Path::new(open) == folder.join(one)))
        };
        let meanwhile = open();
        both.iter_mut().for_each(|one| one.kill().and_then(|()| one.wait()).map(drop).unwrap());
        let then = open();
        fs::remove_dir_all(&folder).unwrap();
        assert_eq!((meanwhile, then), ([true, true, false], [false; 3]));
    }

    /// With files as Linux has them.
    #[test]
    fn on_linux_one_that_cant_be_looked_at_leaves_it_open() {
        use std::os::unix::fs::{symlink, PermissionsExt};
        let files = crate::system::new_folder(&std::env::temp_dir().canonicalize().unwrap(), "heel-proc-").unwrap();
        let process = |id: &str, name: &str, state: char| {
            let its = files.join(id);
            fs::create_dir_all(its.join("fd")).unwrap();
            fs::write(its.join("stat"), format!("{id} ({name}) {state} 1 1")).unwrap();
            fs::write(its.join("maps"), "7f00-7f01 r-xp 00000000 00:01 7    /lib/a b.so\n7f02-7f03 rw-p 00000000 00:00 0 \n")
                .unwrap();
            for (link, to) in [("cwd", "/at"), ("root", "/"), ("exe", "/bin/sh"), ("fd/0", "/has/file"), ("fd/1", "pipe:[7]")] {
                symlink(to, its.join(link)).unwrap();
            }
            its
        };
        process("7", "sh", 'S');
        fs::create_dir_all(files.join("self")).unwrap();
        fs::write(files.join("self/status"), "").unwrap();
        fs::create_dir_all(files.join("sys")).unwrap();
        let mut all = open_in(&files).unwrap();
        all.sort();
        let one = ["/", "/at", "/bin/sh", "/has/file", "/lib/a b.so", "pipe:[7]"];
        assert_eq!(all, one);
        // One lets nobody look at it.
        let other = process("8", "odd) Z (", 'S');
        let may = |mode| fs::set_permissions(other.join("fd"), fs::Permissions::from_mode(mode)).unwrap();
        may(0);
        let mut found = vec![open_in(&files).map(|all| all.len())];
        for stat in
            ["8 (systemd) S 1 1", "8 (kwin_wayland) S 1 1", "8 (ssh-agent) S 1 1", "8 (sshd-session) S 1 1", "8 (sh) Z 1 1", "8"]
        {
            fs::write(other.join("stat"), stat).unwrap();
            found.push(open_in(&files).map(|all| all.len()));
        }
        // Or only for now, as it's ending.
        let (stat, new) = (other.join("stat"), files.join("9"));
        fs::write(&stat, "8 (sh) R 1 1").unwrap();
        let ends = thread::spawn(move || {
            thread::sleep(Duration::from_millis(50));
            // It had started another one.
            fs::create_dir_all(new.join("fd")).unwrap();
            fs::write(new.join("maps"), "").unwrap();
            symlink("/new", new.join("cwd")).unwrap();
            thread::sleep(Duration::from_millis(50));
            fs::write(stat, "8 (sh) Z 1 1").unwrap();
        });
        found.push(open_in(&files).map(|all| all.len()));
        ends.join().unwrap();
        may(0o755);
        fs::remove_dir_all(&files).unwrap();
        let none = || Ok(one.len());
        let hides = |name: &str| Err(name.to_owned());
        assert_eq!(found, [hides("odd) Z ("), none(), none(), none(), none(), none(), hides(""), Ok(one.len() + 1)]);
    }

    /// With the real ps.
    #[test]
    fn a_process_that_has_just_started_is_new() {
        let mut one = Command::new("sleep").arg("60").spawn().unwrap();
        assert_eq!(is_new(one.id().into()), Some(true));
        one.kill().unwrap();
        one.wait().unwrap();
        assert_eq!(is_new(one.id().into()), None);
        for (age, its) in [
            ("   00:00\n", Some(0)),
            ("00:59", Some(59)),
            ("01:00", Some(60)),
            ("90:00", Some(5400)),
            ("02:00:01", Some(7201)),
            ("3-00:01:01", Some(259_261)),
            ("", None),
            ("ELAPSED", None),
        ] {
            assert_eq!(seconds(age), its, "{age}");
        }
    }

    /// With the real ps.
    #[test]
    fn what_came_with_another_one_is_known() {
        let mut one = Command::new("sleep").arg("60").spawn().unwrap();
        let (new, me) = (i64::from(one.id()), i64::from(std::process::id()));
        assert_eq!(came_with(new, new), Some(true));
        one.kill().unwrap();
        one.wait().unwrap();
        assert_eq!((came_with(new, me), came_with(me, new)), (None, None));
    }
}
