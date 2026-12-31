//! What it does in the home folder, and with what is there already.

use super::super::data;
use super::super::Last;
use super::*;

#[test]
fn an_empty_home_gets_all_of_it() {
    let w = fresh();
    let said = would(&w, &["--main"]);
    for line in [
        "would make ~/heel, for your settings, and ~/.local/state/heel, for what scripts remember",
        "would link ~/.local/bin/heel -> ~/clone/bin/heel",
        "would link ~/heel/coordinator.md -> ~/clone/roles/coordinator.md",
        "would link ~/heel/dashboard -> ~/clone/dashboard",
        "would link ~/.claude/skills/heel -> ~/clone/skills/heel",
        "would link ~/.claude/skills/heel-watch -> ~/clone/skills/heel-watch",
        "ok       the program--dry-run",
        "ok       ~/.claude/skills/herdr/SKILL.md",
    ] {
        assert!(said.lines().any(|one| one == line), "{line}\n{said}");
    }
    let said = says(&w, &["--main"]);
    assert!(said.contains("linked   ~/.local/bin/heel -> ~/clone/bin/heel\n"), "{said}");
    assert!(said.ends_with("ok       Heel, no release yet (abc1234 on main)"), "{said}");
    for (name, to) in [
        (".local/bin/heel", "~/clone/bin/heel"),
        ("heel/coordinator.md", "~/clone/roles/coordinator.md"),
        ("heel/dashboard", "~/clone/dashboard"),
        (".claude/skills/heel", "~/clone/skills/heel"),
        (".claude/skills/heel-watch", "~/clone/skills/heel-watch"),
        ("heel/state", "~/.local/state/heel"),
        (".config/heel", "~/heel"),
    ] {
        assert_eq!(leads(&w, name), to, "{name}");
    }
    assert!(at(&w, "heel/state").is_dir() && !at(&w, "heel/projects").exists() && !at(&w, ".claude/skills/README.md").exists());
    // Once more, there is nothing to do.
    let before = all(&w);
    assert_eq!(news(&says(&w, &["--main"])), [""; 0]);
    assert_eq!(all(&w), before);
}

#[test]
fn what_is_in_the_way_is_kept() {
    let w = fresh();
    w.write(".local/bin/heel", "mine\n");
    w.write(".local/bin/heel.before-heel", "older\n");
    link(&w, "/no/where", ".claude/skills/heel-watch");
    w.write(".claude/skills/heel/SKILL.md", "my own\n");
    let said = would(&w, &["--main"]);
    assert!(
        said.contains("would keep ~/.local/bin/heel as ~/.local/bin/heel.before-heel\nwould link ~/.local/bin/heel"),
        "{said}"
    );
    let said = says(&w, &["--main"]);
    assert!(said.contains("kept     ~/.claude/skills/heel.before-heel\nlinked   ~/.claude/skills/heel ->"), "{said}");
    assert_eq!(read(&w, ".local/bin/heel.before-heel"), "older\n");
    let dated = format!(".local/bin/heel.before-heel.{}", crate::time::in_a_name(crate::world::BEGIN));
    assert_eq!(read(&w, &dated), "mine\n");
    assert_eq!(read(&w, ".claude/skills/heel.before-heel/SKILL.md"), "my own\n");
    assert_eq!(leads(&w, ".claude/skills/heel-watch.before-heel"), "/no/where");
    // Two within one second.
    for text in ["third\n", "fourth\n"] {
        fs::remove_file(at(&w, ".local/bin/heel")).unwrap();
        w.write(".local/bin/heel", text);
        says(&w, &["--main"]);
    }
    assert_eq!(read(&w, &format!("{dated}-2")), "third\n");
    assert_eq!(read(&w, &format!("{dated}-3")), "fourth\n");
}

#[test]
fn links_go_along_with_a_clone_that_was_moved() {
    let w = installed();
    let old = at(&w, "old");
    // All was linked to the folder that the clone was in before, and one skill is gone since.
    for name in [".local/bin/heel", "heel/coordinator.md", "heel/dashboard", ".claude/skills/heel", ".claude/skills/heel-watch"] {
        let to = fs::read_link(at(&w, name)).unwrap();
        fs::remove_file(at(&w, name)).unwrap();
        symlink(old.join(to.strip_prefix(at(&w, "clone")).unwrap()), at(&w, name)).unwrap();
    }
    link(&w, "~/old/skills/coordinator", ".claude/skills/coordinator");
    link(&w, "~/other/skills/theirs", ".claude/skills/theirs");
    let said = would(&w, &[]);
    assert!(
        said.contains("would link ~/.local/bin/heel -> ~/clone/bin/heel, instead of ~/old/bin/heel, which is gone\n"),
        "{said}"
    );
    let said = says(&w, &[]);
    assert!(!said.contains("kept  "), "{said}");
    assert!(said.contains("removed  ~/.claude/skills/coordinator, as it's gone from Heel\n"), "{said}");
    assert_eq!(leads(&w, ".claude/skills/heel-watch"), "~/clone/skills/heel-watch");
    assert_eq!(leads(&w, ".claude/skills/theirs"), "~/other/skills/theirs");
}

#[test]
fn a_link_by_another_path_is_the_same() {
    let w = installed();
    link(&w, "~/clone", "by-a-link");
    fs::remove_file(at(&w, ".local/bin/heel")).unwrap();
    link(&w, "~/by-a-link/bin/heel", ".local/bin/heel");
    assert_eq!(news(&says(&w, &[])), [""; 0]);
    assert_eq!(leads(&w, ".local/bin/heel"), "~/by-a-link/bin/heel");
}

#[test]
fn what_is_gone_from_heel_goes_but_nothing_of_the_users() {
    let w = installed();
    link(&w, "~/clone/skills/watch", ".claude/skills/watch");
    link(&w, "~/clone/bin/coordinator", ".local/bin/coordinator");
    link(&w, "~/clone/themes/heel-gone.json", ".claude/themes/heel-gone.json");
    w.write(".claude/skills/watch.before-heel/SKILL.md", "mine\n");
    link(&w, "/elsewhere/skills/x", ".claude/skills/x");
    link(&w, "~/clone/bin/heel", ".local/bin/h");
    let said = would(&w, &[]);
    assert!(said.contains("would remove ~/.claude/skills/watch, as it's gone from Heel\n"), "{said}");
    let said = says(&w, &[]);
    for name in [".claude/skills/watch", ".local/bin/coordinator", ".claude/themes/heel-gone.json"] {
        assert!(said.contains(&format!("removed  ~/{name}, as it's gone from Heel\n")), "{said}");
        assert_eq!(leads(&w, name), "nowhere");
    }
    assert!(said.contains("note     ~/.claude/skills/watch.before-heel is yours"), "{said}");
    assert_eq!(said.matches("a session that has been open since before").count(), 1);
    assert_eq!(
        (leads(&w, ".claude/skills/x"), leads(&w, ".local/bin/h")),
        ("/elsewhere/skills/x".into(), "~/clone/bin/heel".into())
    );
}

#[test]
fn a_folder_that_is_a_link_to_nowhere_stops_it() {
    let w = fresh();
    link(&w, "~/dotfiles/heel", "heel");
    let before = all(&w);
    let (ended, said) = heel(&w, &["--main"]);
    assert_eq!(ended, Err(1));
    assert!(said.contains("missing  ~/heel is a link to ~/dotfiles/heel, and that isn't there."), "{said}");
    assert_eq!(all(&w).len(), before.len() - 1); // only the note that nobody has installed
}

#[test]
fn state_from_another_machine_is_made_new_here() {
    let w = fresh();
    link(&w, "/another/machine/state/heel", "heel/state");
    says(&w, &["--main"]);
    assert_eq!(leads(&w, "heel/state"), "~/.local/state/heel");
    // With the same folder for both, it would lead into itself.
    let w = fresh();
    let to = Places { state: at(&w, "heel"), ..places(&w) };
    let call = logic::call(&["--main"]).unwrap();
    assert!(install(&path(&w, "clone"), &to, &call, &mut Said::new(false)).is_ok());
    assert!(at(&w, "heel/state").is_dir() && fs::read_link(at(&w, "heel/state")).is_err());
}

#[test]
fn settings_of_long_ago_move_over() {
    let w = fresh();
    w.write(".claude/coordinator/projects/app.md", "# app\n\n- Merge: me\n");
    w.write(".claude/coordinator/projects/web.md", "old\n");
    w.write("heel/projects/web.md", "# web\n\n- Merge: me\n");
    let said = would(&w, &["--main"]);
    assert!(said.contains("would move ~/.claude/coordinator/projects/app.md to ~/heel/projects/app.md\n"), "{said}");
    let said = says(&w, &["--main"]);
    assert!(said.contains("moved    ~/.claude/coordinator/projects/app.md to ~/heel/projects/app.md\n"), "{said}");
    assert!(said.contains("note     both ~/.claude/coordinator/projects/web.md and ~/heel/projects/web.md exist"), "{said}");
    assert_eq!(read(&w, "heel/projects/app.md"), "# app\n\n- Merge: me\n");
    assert_eq!(read(&w, ".claude/coordinator/projects/web.md"), "old\n");
    assert!(!at(&w, ".claude/coordinator/projects/app.md").exists());
}

#[test]
fn a_projects_folder_inside_of_projects_is_pointed_out() {
    let w = installed();
    w.write("dotfiles/projects/app.md", "# app\n");
    link(&w, "~/dotfiles/projects", "heel/projects/projects");
    assert!(says(&w, &[]).contains("note     your link ~/heel/projects/projects is inside of projects/"));
}

#[test]
fn a_fixed_color_goes_once_nothing_uses_it() {
    let w = installed();
    for color in ["blue", "teal", "amber-light"] {
        link(&w, &format!("~/clone/themes/heel-{color}.json"), &format!(".claude/themes/heel-{color}.json"));
    }
    // A file of the user's, and a link of theirs to one.
    w.write(".claude/themes/heel-purple.json", "mine\n");
    link(&w, "~/.claude/themes/heel-purple.json", ".claude/themes/heel-amber.json");
    // One is in the user's own settings, one in those of a lead that herdr starts again. Another theme has a longer name.
    w.write(".claude/settings.json", r#"{"theme": "custom:heel-teal"}"#);
    let settings = path(&w, "fix-x.settings.json");
    w.write("fix-x.settings.json", r#"{"theme": "custom:heel-blue", "x": "custom:heel-amber-light-too"}"#);
    let gone = path(&w, "gone.settings.json");
    // Its name was cut within an emoji, which is still JSON that can be read.
    let session = serde_json::json!({"name": "NAME", "panes": [{"argv": ["--settings", settings, gone]}]}).to_string();
    w.write(".config/herdr/session.json", &session.replace("NAME", "fix \\ud83d"));
    let said = would(&w, &[]);
    assert!(
        said.contains("would link ~/.claude/themes/heel-blue.json -> heel-theme.json, as a session still uses it\n"),
        "{said}"
    );
    assert!(said.contains("would remove Heel's themes in ~/.claude/themes that nothing uses any more\n"), "{said}");
    let said = says(&w, &[]);
    assert!(said.contains("removed  Heel's themes in ~/.claude/themes that nothing uses any more\n"), "{said}");
    for (color, to) in [
        ("blue", "heel-theme.json"),
        ("teal", "heel-theme.json"),
        ("amber-light", "nowhere"),
        ("amber", "~/.claude/themes/heel-purple.json"),
    ] {
        assert_eq!(leads(&w, &format!(".claude/themes/heel-{color}.json")), to, "{color}");
    }
    assert!(read(&w, ".claude/themes/heel-blue.json").contains("Heel, as herdr's theme"));
    assert_eq!(read(&w, ".claude/themes/heel-purple.json"), "mine\n");
}

#[test]
fn a_fixed_color_stays_while_nobody_can_tell_what_uses_it() {
    let settings = "claude --settings /no/where/fix-x.settings.json --name x\n";
    for (commands, session) in [("", "{}"), ("/sbin/init\n", "no JSON"), (settings, "{}")] {
        let w = installed();
        link(&w, "~/clone/themes/heel-blue.json", ".claude/themes/heel-blue.json");
        w.says("commands", commands);
        w.write(".config/herdr/sessions/work/session.json", session);
        assert!(!says(&w, &[]).contains("removed  "));
        assert_eq!(leads(&w, ".claude/themes/heel-blue.json"), "heel-theme.json", "{commands}{session}");
    }
}

#[test]
fn herdrs_skill_comes_from_herdr() {
    let w = installed();
    let skill = ".claude/skills/herdr/SKILL.md";
    let without = |w: &World| fs::write(at(w, skill), "").unwrap();
    without(&w);
    assert!(would(&w, &[]).contains("would install herdr's skill at ~/.claude/skills/herdr/SKILL.md, from herdr --skill"));
    assert!(says(&w, &[]).contains("installed herdr's skill at ~/.claude/skills/herdr/SKILL.md"));
    assert_eq!(read(&w, skill), "skill\n");
    without(&w);
    w.with("herdr-down"); // and as with one that doesn't know that flag
    assert!(says(&w, &[]).contains("missing  herdr's skill: this herdr can't print it, so it may be too old."));
    assert_eq!(read(&w, skill), "");
    assert_eq!(fs::read_dir(at(&w, ".claude/skills/herdr")).unwrap().count(), 1);
    w.state().missing = vec!["herdr"];
    let said = says(&w, &[]);
    assert!(said.contains("missing  herdr, so its skill too: install herdr (https://herdr.dev/tui/)"), "{said}");
}

#[test]
fn settings_that_cant_be_changed_dont_stop_it() {
    let w = installed();
    w.write("heel/projects/app.md", "# app\n\n- Message color: blue\n");
    fs::create_dir_all(at(&w, "heel/settings.md")).unwrap(); // no file, so it can't be read
    let said = says(&w, &[]);
    assert!(said.contains("settings.sh: "), "{said}");
    assert!(said.contains("note     your settings stay as they are for now, and work all the same"), "{said}");
    assert!(said.contains("ok       Heel, "), "{said}");
}

#[test]
fn a_place_that_cant_be_made_stops_it() {
    let w = fresh();
    w.write(".local", "a file\n");
    let (ended, said) = heel(&w, &["--main"]);
    assert_eq!(ended, Err(1));
    assert!(said.contains("install.sh: ~/.local"), "{said}");
    assert_ne!(ended, Ok(Last::Ends));
}

#[test]
fn a_dry_run_ends_where_it_cant_say_what_would_be() {
    let w = installed();
    fs::create_dir_all(at(&w, "heel/settings.md")).unwrap();
    let (ended, said) = heel(&w, &["--dry-run"]);
    assert_eq!(ended, Err(1), "{said}");
    assert!(said.contains("settings.md") && !said.contains("\nok       Heel"), "{said}");
    assert!(says(&w, &[]).contains("note     your settings stay as they are for now"));
}

#[test]
fn a_file_goes_onto_another_disk_as_it_is() {
    let w = World::new();
    w.write("old.md", "- Merge: me\n");
    link(&w, "dotfiles/app.md", "link.md");
    for name in ["old.md", "link.md"] {
        data::copies(&at(&w, name), &at(&w, &format!("new-{name}"))).unwrap();
    }
    assert_eq!((read(&w, "new-old.md").as_str(), leads(&w, "new-link.md").as_str()), ("- Merge: me\n", "dotfiles/app.md"));
    assert!(data::copies(&at(&w, "old.md"), &at(&w, "no/folder.md")).is_err());
}

#[test]
fn a_project_can_have_a_name_in_no_encoding_at_all() {
    use std::os::unix::ffi::OsStrExt;
    let file = Path::new(std::ffi::OsStr::from_bytes(b"/x/caf\xe9.md"));
    assert_eq!(crate::settings::logic::lines::bytes(&data::project_of(file)), b"caf\xe9");
    assert_eq!(data::project_of(Path::new("/x/my web.site.md")), "my web.site");
}
