//! Settings files that are links, that others write at the same moment, or that can't be written.

use super::{is_root, items, mode, App, Wrong, IS_LATER};
use std::fs;
use std::os::unix::fs::{symlink, MetadataExt};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::thread::{sleep, spawn};
use std::time::Duration;

/// A folder beside the one of Heel, as of a user who keeps such files together.
fn dotfiles(app: &App) -> PathBuf {
    let folder = app.world.folder().join("dotfiles");
    fs::create_dir_all(&folder).unwrap();
    folder
}

#[track_caller]
fn is_link(path: impl AsRef<Path>) {
    assert!(path.as_ref().is_symlink(), "{} is no link any more", path.as_ref().display());
}

/// From here on, on that machine. All of them have the same files, by links.
fn on_machine(app: &mut App, name: &str) {
    let (data, same) = (app.world.folder().join(name), dotfiles(app));
    app.place.data = data.to_string_lossy().into_owned();
    if !data.exists() {
        fs::create_dir_all(&data).unwrap();
        fs::create_dir_all(same.join("projects")).unwrap();
        symlink(same.join("settings.md"), app.shared()).unwrap();
        symlink(same.join("projects"), data.join("projects")).unwrap();
    }
}

#[test]
fn machines_that_share_the_files_agree() {
    let mut app = App::new();
    on_machine(&mut app, "a");
    app.passes("carry");
    app.passes("--shared | set | Worker model | haiku");
    app.passes("set | Worker model | sonnet");
    on_machine(&mut app, "b");
    assert_eq!(app.passes("carry"), "");
    app.is("Lead model", "");
    app.is("Worker model", "sonnet");
    app.passes("--shared | set | Lead model | opus");
    on_machine(&mut app, "a");
    app.is("Lead model", "opus");
    app.passes("--shared | remove | Lead model");
    on_machine(&mut app, "c");
    assert_eq!(app.passes("carry"), "");
    app.is("Lead model", "");
    is_link(app.shared());
    is_link(Path::new(&app.place.data).join("projects"));
}

/// As when it was killed after it wrote the notes: the old file is still there, whole, and so is its lock.
#[test]
fn one_that_was_cut_short_is_finished_without_doubles() {
    let mut app = App::new();
    let old = app.old_file();
    app.passes("tidy");
    let notes = app.read(&app.notes());
    app.write(&app.file(), old);
    let lock = format!("{}/state/settings.lock", app.place.data);
    symlink("999999", &lock).unwrap();
    app.passes("tidy");
    assert_eq!(app.read(&app.notes()), notes);
    let copies = fs::read_dir(format!("{}/backup/projects", app.place.data)).unwrap();
    assert_eq!(copies.map(|copy| copy.unwrap().file_name()).collect::<Vec<_>>(), ["app.md"]);
    assert!(!Path::new(&lock).is_symlink(), "the lock is still there");
}

/// The number of a process that is over.
pub fn gone() -> u32 {
    let mut process = std::process::Command::new("true").spawn().unwrap();
    process.wait().unwrap();
    process.id()
}

/// Notes that can't be written stay as they are, and nothing stays beside them.
#[test]
fn nothing_stays_beside_notes_that_cant_be_written() {
    if is_root() {
        return; // who may write everywhere
    }
    let mut app = App::new();
    app.write(&app.file(), "- Merge: me\n- a rule\n");
    app.write(&app.notes(), "# app\n\n- a rule from before\n");
    mode(&app.notes(), 0o400);
    let all = app.all();
    app.refuses("tidy");
    app.has(&format!("couldn't write beside {}, so it stays as it is", app.notes()));
    let backup = PathBuf::from(format!("{}/backup", app.place.data));
    let now: Vec<_> = app.all().into_iter().filter(|(name, _)| !name.starts_with(&backup)).collect();
    assert_eq!(now, all);
}

/// What a kill -9 leaves beside the file, its notes or its copy, at whatever moment of the write, goes an hour later, if that isn't the only
/// one with those words. Also where there is nothing to tidy up any more, and beside the file that a link leads to.
#[test]
fn what_one_that_was_killed_left_goes_later() {
    let before = "# app\n\n- Merge: me\n- a rule\n";
    let tidied = || {
        let mut app = App::new();
        app.write(&app.file(), before);
        app.passes("tidy");
        app
    };
    let (after, noted) = (tidied().read(&tidied().file()), tidied().read(&tidied().notes()));
    let process = gone();
    for (is_done, is_linked) in [(false, false), (true, false), (false, true)] {
        let mut app = if is_done { tidied() } else { App::new() };
        if !is_done {
            app.write(&app.file(), before);
        }
        let file = if is_linked { dotfiles(&app).join("app.md").to_str().unwrap().to_owned() } else { app.file() };
        if is_linked {
            fs::create_dir_all(Path::new(&file).parent().unwrap()).unwrap();
            fs::rename(app.file(), &file).unwrap();
            symlink(&file, app.file()).unwrap();
        }
        let copy = format!("{}/backup/projects/app.md", app.place.data);
        app.write(&app.shared(), "- Review: thorough\n");
        let theirs = "# app\n\n- Merge: me\n- a rule\n- rule of the first\n";
        let left = |of: &str, more: &str| format!("{of}.new-{process}{more}");
        let go = [
            (left(&file, ""), before),
            (left(&file, ".2"), after.as_str()),
            (left(&file, ".3"), ""),
            (left(&app.notes(), ""), noted.as_str()),
            (left(&copy, ""), before),
            (left(&app.shared(), ""), "- Review: thorough\n"),
        ];
        let stay = [
            (left(&file, ".4"), theirs),
            (left(&app.notes(), ".2"), theirs),
            (left(&copy, ".2"), theirs),
            (format!("{file}.new-{}", std::process::id()), before), // it's still at it
            (format!("{file}.new-"), before),
            (format!("{file}.new-{process}.mine"), before),
            (format!("{file}.new-mine"), before),
            (format!("{file}~"), before),
        ];
        go.iter().chain(&stay).for_each(|(name, text)| app.write(name, text));
        symlink(&file, left(&file, ".5")).unwrap();
        let all = app.all();
        IS_LATER.set(true);
        app.passes("tidy | --dry-run");
        assert_eq!(app.all(), all, "{is_done} {is_linked}");
        IS_LATER.set(false);
        // Another computer with the same files may still be at it.
        app.passes("tidy");
        go.iter().for_each(|(name, text)| assert_eq!(app.read(name), *text, "{is_done} {is_linked}: {name}"));
        IS_LATER.set(true);
        app.passes("tidy");
        for (name, _) in &go {
            assert!(!Path::new(name).exists(), "{is_done} {is_linked}: {name}");
        }
        for (name, text) in &stay {
            assert_eq!(app.read(name), *text, "{is_done} {is_linked}: {name}");
        }
        is_link(left(&file, ".5"));
        let now = [&file, &app.notes(), &copy].map(|name| app.read(name));
        assert_eq!(now, [after.as_str(), noted.as_str(), before], "{is_done} {is_linked}");
    }
}

/// One that writes to the old file again and again for as long as it's being tidied up. That may give up, and is done the next time. But
/// not while the new file takes its place: who has opened the old one right before, and writes after the last look at it, writes into a file
/// that is gone. Nothing helps against that, and on a busy computer it would happen here. What is written before that look is seen: see
/// a_move_tries_again_when_someone_writes_in_the_notes.
#[test]
fn nothing_is_lost_while_an_older_coordinator_writes() {
    static TURN: Mutex<()> = Mutex::new(());
    let mut app = App::new();
    app.old_file();
    let (file, over) = (app.file(), Arc::new(AtomicBool::new(false)));
    let it_is = over.clone();
    let writes = spawn(move || {
        let mut number = 0;
        while !it_is.load(Relaxed) {
            number += 1;
            let turn = TURN.lock().unwrap();
            let mut all = fs::OpenOptions::new().append(true).create(true).open(&file).unwrap();
            std::io::Write::write_all(&mut all, format!("- idea {number}\n").as_bytes()).unwrap();
            drop((all, turn));
            sleep(Duration::from_millis(3));
        }
        number
    });
    let calls: Vec<_> = (0..5)
        .map(|_| {
            let (file, mut turn) = (app.file(), None);
            app.tidy_with(move |name, first| {
                if name.contains(".new-") {
                    return; // the old one is about to come back
                }
                drop(turn.take());
                if name == file && !first {
                    turn = Some(TURN.lock().unwrap());
                }
            })
        })
        .collect();
    over.store(true, Relaxed);
    let written = writes.join().unwrap();
    let gave_up = |wrong: &Wrong| matches!(wrong, Wrong::Said(why) if why.ends_with("so it wasn't tidied up"));
    assert!(calls.iter().flatten().all(gave_up), "{calls:?}");
    app.passes("tidy");
    let notes = app.noted();
    for number in 1..=written {
        let idea = format!("- idea {number}");
        assert_eq!(notes.lines().filter(|line| *line == idea).count(), 1, "{idea} of {written}");
    }
}

#[test]
fn linked_files_stay_links() {
    let mut app = App::new();
    app.old_file();
    let (own, shared) = (dotfiles(&app).join("app.md"), dotfiles(&app).join("settings.md"));
    fs::rename(app.file(), &own).unwrap();
    symlink("../../dotfiles/app.md", app.file()).unwrap();
    app.write(&shared.to_string_lossy(), "");
    symlink(&shared, app.shared()).unwrap();
    mode(&shared.to_string_lossy(), 0o600);
    app.passes("--shared | set | Review | skim");
    app.passes("--shared | add | English only");
    app.passes("tidy");
    is_link(app.file());
    is_link(app.shared());
    assert!(!own.is_symlink());
    assert_eq!(items(&app.read(&shared.to_string_lossy())), "- Review: skim\n- English only");
    assert_eq!(items(&app.read(&own.to_string_lossy())), "- Merge: me\n- PRs: stacked\n- Compact at: 200k");
    assert_eq!(fs::metadata(&shared).unwrap().mode() & 0o777, 0o600);
    assert!(!Path::new(&app.place.data).join("backup/projects/app.md").is_symlink(), "the copy is a link");
    let mut left: Vec<_> = fs::read_dir(dotfiles(&app)).unwrap().map(|file| file.unwrap().file_name()).collect();
    left.sort();
    assert_eq!(left, ["app.md", "settings.md"]);
}

#[test]
fn a_linked_folder_stays_a_link() {
    let mut app = App::new();
    app.old_file();
    let (projects, moved) = (Path::new(&app.place.data).join("projects"), dotfiles(&app).join("projects"));
    fs::rename(&projects, &moved).unwrap();
    symlink(&moved, &projects).unwrap();
    app.passes("tidy");
    app.passes("set | Workers | 2");
    is_link(&projects);
    assert!(app.read(&moved.join("notes/app.md").to_string_lossy()).contains("npm ci"));
    // Or all of it.
    let (data, all) = (app.place.data.clone(), dotfiles(&app).join("all"));
    fs::rename(&data, &all).unwrap();
    symlink(&all, &data).unwrap();
    app.passes("--shared | set | PRs | stacked");
    is_link(&data);
    assert!(all.join("settings.md").is_file());
}

#[test]
fn a_link_to_a_file_that_isnt_there_yet_makes_it() {
    let mut app = App::new();
    let to = app.world.folder().join("not/yet/settings.md");
    fs::create_dir_all(&app.place.data).unwrap();
    symlink(&to, app.shared()).unwrap();
    app.passes("--shared | set | Review | none");
    is_link(app.shared());
    assert!(to.is_file());
    app.is("Review", "none");
}

/// What a call says last, behind the warnings.
fn last(app: &App, lines: usize) -> String {
    let all: Vec<&str> = app.out.lines().collect();
    all[all.len().saturating_sub(lines)..].join("\n")
}

#[test]
fn a_file_that_is_read_only_can_still_be_read() {
    if is_root() {
        return;
    }
    let mut app = App::new();
    app.old_file();
    let folder = dotfiles(&app).to_string_lossy().into_owned();
    let own = format!("{folder}/app.md");
    fs::rename(app.file(), &own).unwrap();
    symlink(&own, app.file()).unwrap();
    mode(&folder, 0o500);
    for _ in 0..2 {
        app.passes("show");
        for text in ["couldn't be tidied up", "- the last rule", "- Compact at: 200k"] {
            app.has(text);
        }
        assert_eq!(app.out.matches("npm ci").count(), 1);
        app.passes("next");
        assert_eq!(last(&app, 2), "1. Merge: should leads do it?\n2. After merge: in a terminal, run it (#4)");
    }
    // Its rules stay there alone, so a change of them counts at once.
    assert!(!Path::new(&app.notes()).exists(), "it wrote notes");
    let changed = app.read(&own).replace("npm ci", "make setup").replace("the last rule", "another rule");
    fs::write(&own, changed).unwrap();
    app.passes("show");
    app.has("make setup");
    app.has("another rule");
    app.lacks("npm ci");
    app.lacks("the last rule");
    // And nothing at all can be written.
    let all = ["", "/projects", "/state"].map(|name| format!("{}{name}", app.place.data));
    for folder in &all {
        fs::create_dir_all(folder).unwrap();
    }
    all.iter().rev().for_each(|folder| mode(folder, 0o500));
    app.passes("show");
    all.iter().for_each(|folder| mode(folder, 0o700));
    mode(&folder, 0o700);
    app.has("- another rule");
    app.has("1. Merge: should");
    app.has("| Merge | me |");
}

#[test]
fn one_that_cant_be_written_stays_and_still_counts() {
    if is_root() {
        return;
    }
    let mut app = App::new();
    let old = app.old_file();
    let all = ["", "/projects"].map(|name| format!("{}{name}", app.place.data));
    fs::create_dir_all(format!("{}/state", app.place.data)).unwrap();
    all.iter().rev().for_each(|folder| mode(folder, 0o500));
    app.refuses("tidy");
    all.iter().for_each(|folder| mode(folder, 0o700));
    assert_eq!(app.read(&app.file()), old);
    app.is("Review", "skim");
    app.is("Merge", "me");
}

#[test]
fn what_cant_be_written_is_said() {
    if is_root() {
        return;
    }
    let mut app = App::new();
    app.passes("set | Review | skim");
    let projects = format!("{}/projects", app.place.data);
    mode(&projects, 0o500);
    app.refuses("pick | Review | none");
    assert_eq!(last(&app, 1), format!("settings.sh: couldn't write beside {}, so it stays as it is", app.file()));
    mode(&projects, 0o700);
    // Nothing is there yet, and nothing can be made.
    app.place.data = app.world.folder().join("closed").to_string_lossy().into_owned();
    fs::create_dir(&app.place.data).unwrap();
    mode(&app.place.data, 0o500);
    app.refuses("pick | Review | none");
    assert_eq!(app.out, format!("settings.sh: can't write in {}, so nothing was changed", app.place.data));
    mode(&app.place.data, 0o700);
}

// --- What `heel settings` prints, where it's no terminal ---

#[track_caller]
fn fits(app: &App) {
    let long = app.out.lines().find(|line| line.chars().count() > 80);
    assert_eq!(long, None, "it's over 80 columns");
}

#[test]
fn a_table_for_people_says_where_each_is_from() {
    let mut app = App::new();
    for call in [
        "--shared | set | Review | skim",
        "--shared | set | Workers | 3",
        "--shared | set | Coordinator model | opus xhigh",
        "--shared | set | Worker effort | high",
        "--shared | add | Pull requests in English, · with enough words in the rule to need a second line of it",
        "set | Review | thorough",
        "set | Merge | me",
        "set | Worker model | a-model-with-a-name-that-is-longer-than-the-column-is-wide",
        "add | Setup: npm ci",
    ] {
        app.passes(call);
    }
    app.passes("show | --terminal");
    fits(&app);
    app.has("Settings of app\n\nSetting            Value                                    From\n");
    app.has(&format!("Review             thorough: a full code review             this project\n{:60}(others: skim)", ""));
    for line in [
        "Merge              the coordinator: it merges by itself     this project",
        "Busy at once       3: leads and workers together            all projects",
        "PRs                single: one per task                     default",
        "Coordinator model  opus, effort xhigh                       all projects",
        "Lead model         not set: Claude Code's own default       default",
        "Compact at         not set: your own /autocompact decides   default",
        "Rules for all projects\n\n- Pull requests",
        "\n  ",
        "Rules for this project\n\n- Setup: npm ci",
    ] {
        app.has(line);
    }
    for mark in ["|", "**", "# "] {
        app.lacks(mark);
    }
    assert_eq!(last(&app, 1), "To change them: heel settings in a terminal, or say in Claude what to change.");
}

#[test]
fn of_a_project_without_its_own_it_says_what_counts() {
    let mut app = App::new();
    app.passes("show | --terminal");
    fits(&app);
    app.has("Settings of app");
    app.has("Merge              you: you merge ");
    app.lacks("this project");
    app.lacks("Rules");
    assert!(!Path::new(&app.place.data).exists(), "looking made files");
}

#[test]
fn it_says_where_the_settings_are() {
    let mut app = App::new();
    let (shared, own) = (app.shared(), app.file());
    assert_eq!(app.passes("path"), own);
    assert_eq!(app.passes("files"), format!("{shared}\n{own}"));
    app.passes_in("other", &["set", "Merge", "me"]);
    assert!(!Path::new(&app.file()).exists(), "it wrote app's settings");
    assert_eq!(app.passes_in("other", &["get", "Merge"]), "me");
}
