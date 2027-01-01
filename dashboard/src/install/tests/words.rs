//! What it's called with, which version the clone goes to, and what the machine lacks.

use super::super::logic::{is_gone, is_gone_theme, may_be_used, settings_file, At, Call};
use super::super::Last;
use super::*;

#[test]
fn it_knows_two_flags() {
    assert_eq!(logic::call(&[]), Some(Call::default()));
    assert_eq!(logic::call(&["--main", "--dry-run"]), Some(Call { dry: true, stays_on_main: true }));
    for words in [&["--release"][..], &["--main", "x"], &[""], &["-h"]] {
        assert_eq!(logic::call(words), None, "{words:?}");
    }
}

/// What a clone is at after that.
fn tags(w: &World) -> String {
    w.files().text("clone-tags").unwrap_or_default()
}

#[test]
fn the_first_install_goes_to_the_latest_release() {
    let w = fresh();
    w.says("latest", "v0.5.0");
    let said = would(&w, &[]);
    assert!(said.starts_with("would check out v0.5.0, the latest release (--main: stay on main)\n"), "{said}");
    let (ended, said) = heel(&w, &[]);
    assert_eq!(ended, Ok(Last::GoesOn));
    assert_eq!(said, "version  v0.5.0, the latest release (to stay on main instead: heel update --main)");
    assert_eq!(tags(&w), "v0.5.0\n");
    // An install.sh from before doesn't know the note, and nothing else is there yet.
    assert!(!at(&w, "clone/dashboard/bin/unused").exists() && !at(&w, ".local/bin/heel").exists());
}

/// Its `heel uninstall` would take that for a file of the user's, and keep the clone.
#[test]
fn the_program_of_the_version_before_goes_with_it() {
    for (its, stays) in [("heel-panes-0123456789ab\n", false), ("heel-0123456789ab\n", true), ("heel-ba9876543210\n", false)] {
        let w = fresh();
        w.says("latest", "v0.5.0");
        w.says("clone-program", its);
        for name in ["heel-0123456789ab", "heel-panes-0123456789ab", "heel-mine", "other"] {
            w.write(&format!("clone/dashboard/bin/{name}"), "");
        }
        assert_eq!(heel(&w, &[]).0, Ok(Last::GoesOn));
        assert_eq!(at(&w, "clone/dashboard/bin/heel-0123456789ab").exists(), stays, "{its}");
        assert!(["heel-panes-0123456789ab", "heel-mine", "other"].iter().all(|name| at(
            &w,
            &format!("clone/dashboard/bin/{name}")
        )
        .exists()));
    }
}

/// What is so then, the words, and the first line that it says.
type Case<'a> = (&'a dyn Fn(&World), &'a [&'a str], &'a str);

#[test]
fn it_stays_on_main_where_it_should() {
    let stays = |sets: &dyn Fn(&World), words: &[&str]| {
        let w = fresh();
        w.says("latest", "v0.5.0");
        sets(&w);
        let said = says(&w, words);
        assert_eq!(tags(&w), "", "{said}");
        assert!(at(&w, ".local/bin/heel").exists() && !at(&w, "clone/dashboard/bin/unused").exists(), "{said}");
        said.lines().next().unwrap_or_default().to_owned()
    };
    let own = "note     this clone has work of your own, so it stays on main";
    let linked = "linked   ~/.local/bin/heel -> ~/clone/bin/heel";
    let cases: [Case; 8] = [
        (&|_| {}, &["--main"], linked),
        (&|w| w.says("clone-changes", " M bin/heel\n"), &[], own),
        (&|w| w.says("clone-ahead", "2\n"), &[], own),
        (&|w| w.says("clone-on", "feat/x\n"), &[], linked),
        (&|w| w.with("clone-is-copy"), &[], linked),
        (
            &|w| w.without("latest"),
            &[],
            "note     there is no release yet, so this clone stays on main. Later: heel update --release",
        ),
        (
            &|w| w.with("offline"),
            &[],
            "note     couldn't ask GitHub for the latest release, so this clone stays on main. Later: heel update --release",
        ),
        // Someone has installed from it before, perhaps with another home folder.
        (
            &|w| fs::remove_file(at(w, "clone/dashboard/bin/unused")).unwrap(),
            &[],
            "note     this clone was installed from before, so it stays on main. For the releases: heel update --release",
        ),
    ];
    for (sets, words, said) in cases {
        assert_eq!(stays(sets, words), said);
    }
}

/// install.sh gives that folder its name once its note is in it. Two at the same moment can put one into the other.
#[test]
fn what_a_stopped_install_sh_left_is_taken_away() {
    let w = fresh();
    for left in ["bin.new", "bin/bin.new"] {
        w.write(&format!("clone/dashboard/{left}/unused"), "");
    }
    says(&w, &["--main"]);
    assert!(at(&w, "clone/dashboard/bin").exists());
    assert!(!at(&w, "clone/dashboard/bin.new").exists() && !at(&w, "clone/dashboard/bin/bin.new").exists());
}

#[test]
fn an_install_that_is_there_stays_where_it_is() {
    let w = installed();
    w.says("latest", "v0.5.0");
    w.write("clone/dashboard/bin/unused", "");
    assert_eq!(news(&says(&w, &[])), [""; 0]);
    assert_eq!(tags(&w), "");
}

/// One from before 0.4.0, by its command or only by the role.
fn from_before(by_command: bool) -> World {
    let w = fresh();
    if by_command {
        link(&w, "~/clone/bin/coh", ".local/bin/coh");
    } else {
        link(&w, "~/clone/roles/coordinator.md", ".claude/co-herdr/coordinator.md");
    }
    w
}

#[test]
fn one_from_before_goes_to_0_4_0_first() {
    for by_command in [true, false] {
        let w = from_before(by_command);
        assert!(
            would(&w, &[]).starts_with("would check out v0.4.0 first: only that one can bring over an install from before it.")
        );
        let (ended, said) = heel(&w, &[]);
        assert_eq!(ended, Ok(Last::GoesOn));
        assert!(said.starts_with("version  v0.4.0 for now, as only that one can bring over"), "{said}");
        assert!(said.ends_with("then run: heel update --main"), "{said}");
        assert_eq!(tags(&w), "v0.4.0\n");
        assert!(!at(&w, ".local/bin/heel").exists());
    }
}

#[test]
fn one_from_before_that_cant_go_there_says_how() {
    let cases: [(&str, &str, &str); 4] = [
        ("clone-is-copy", "", "Get Heel with git clone, and run install.sh in that one"),
        ("clone-on-nothing", "", "Give them one first: git -C ~/clone branch <name>. Then run install.sh again"),
        ("clone-changes", " M x\n", "so run: git -C ~/clone checkout v0.4.0 && ~/clone/install.sh && heel update --main"),
        ("offline", "", "so run: git -C ~/clone checkout v0.4.0 && ~/clone/install.sh && heel update --main"),
    ];
    for (name, text, says) in cases {
        let w = from_before(true);
        w.says(name, text);
        let before = all(&w);
        let (ended, said) = heel(&w, &[]);
        assert_eq!(ended, Err(1));
        assert!(said.contains("missing  0.4.0: ") && said.ends_with(says), "{said}");
        assert_eq!(all(&w), before);
    }
}

/// Another program can be called that too.
#[test]
fn another_coh_is_no_install_from_before() {
    let w = fresh();
    w.write("other/bin/coh", "#!/bin/sh\n");
    link(&w, "~/other/bin/coh", ".local/bin/coh");
    says(&w, &["--main"]);
    // Nor is one that is left beside the command of now.
    fs::remove_file(at(&w, ".local/bin/coh")).unwrap();
    link(&w, "~/clone/bin/coh", ".local/bin/coh");
    assert_eq!(heel(&w, &[]).0, Ok(Last::Ends));
}

#[test]
fn it_says_what_the_machine_lacks() {
    let w = installed();
    let none = "optional gh stack isn't installed";
    assert!(says(&w, &[]).contains(none));
    w.state().missing = vec!["claude", "jq", "gh"];
    w.with("no-integration");
    w.write(".claude/settings.json", r#"{"remoteControlAtStartup": true}"#);
    w.state().sets.insert("PATH", "/usr/bin".to_owned());
    let said = says(&w, &[]);
    let expected = [
        "missing  claude: the coordinator and its skills need it",
        "missing  gh: the coordinator and its skills need it",
        "missing  jq: the coordinator and its skills need it",
        "note     herdr's integration for Claude Code isn't installed, so the report can't show what a lead asks you: run herdr \
         integration install claude in a terminal",
        "note     remoteControlAtStartup is true in ~/.claude/settings.json: leads and workers would get Remote Control too. Set it \
         to false",
        "note     ~/.local/bin isn't on your PATH",
    ];
    assert_eq!(news(&said), expected);
    assert!(!said.contains(none));
}

#[test]
fn only_our_own_links_are_gone() {
    let has = |name: &str| name == "heel";
    for (to, folder, was, is) in [
        ("/c/skills/watch", "skills", "", true),
        ("/c/skills/watch", "bin", "", false),
        ("/c2/skills/watch", "skills", "", false),
        ("/old/skills/watch", "skills", "/old", true),
        ("/old/skills/heel", "skills", "/old", false), // it's linked anew
        ("/skills/watch", "skills", "", false),
        ("skills/watch", "skills", "", false),
    ] {
        assert_eq!(is_gone(to, folder, "/c", was, has), is, "{to} {folder} {was}");
    }
}

#[test]
fn a_fixed_color_is_told_by_its_name_and_its_clone() {
    let is = |name: &str, to: &str, is_there: bool, has_role: bool| {
        is_gone_theme(name, &At { leads_to: Some(to.to_owned()), is_there }, |clone| {
            assert_eq!(clone, "/c");
            has_role
        })
    };
    assert!(is("heel-blue", "/c/themes/heel-blue.json", false, false));
    assert!(is("heel-blue-light", "/c/themes/heel-blue-light.json", true, true));
    assert!(is("heel-amber", "heel-theme.json", true, false));
    assert!(!is("heel-blue", "/c/themes/heel-blue.json", true, false));
    assert!(!is("heel-blue", "/c/themes/heel-teal.json", false, true));
    assert!(!is("heel-green", "/c/themes/heel-green.json", false, true));
    assert!(!is("heel-blue-light-light", "heel-theme.json", true, true));
    assert!(!is_gone_theme("heel-blue", &At { leads_to: None, is_there: true }, |_| true));
}

#[test]
fn a_theme_counts_as_used_by_its_whole_name() {
    let texts = |text: &str| [String::new(), text.to_owned()];
    assert!(may_be_used("heel-blue", None));
    assert!(may_be_used("heel-blue", Some(&texts(r#"{"theme":"custom:heel-blue"}"#))));
    assert!(may_be_used("heel-blue", Some(&texts("custom:x custom:heel-blue"))));
    assert!(!may_be_used("heel-blue", Some(&texts("custom:heel-blue-light heel-blue"))));
}

#[test]
fn a_lead_is_known_by_the_file_of_its_settings() {
    for (command, file) in [
        ("claude --settings /t/a.settings.json --name x", Some("/t/a.settings.json")),
        ("claude --settings /with a space/a.settings.json", Some("/with a space/a.settings.json")),
        ("sh -c claude --settings {} --settings /t/b.settings.json x", Some("/t/b.settings.json")),
        ("claude --settings /t/a.json", None),
        ("claude --settings t/a.settings.json", None),
        ("claude --settings", None),
    ] {
        assert_eq!(settings_file(command), file, "{command}");
    }
}

#[test]
fn a_path_that_no_link_could_have_is_said() {
    let w = fresh();
    let odd = crate::settings::logic::lines::text(b"/home/x/caf\xe9/heel");
    let ended = install(&odd, &places(&w), &Call::default(), &mut Said::new(false));
    assert!(matches!(ended, Err(Stop(why, 1)) if why.contains("isn't UTF-8")));
    assert!(!logic::is_odd("/home/x/café 🎉/heel") && !at(&w, ".local/bin/heel").exists());
}
