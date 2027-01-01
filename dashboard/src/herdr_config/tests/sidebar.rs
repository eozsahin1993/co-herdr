use super::super::logic::sidebar::{lines, STATUS, STUCK};
use super::super::{Done, Stop};
use super::*;
use std::os::unix::fs::symlink;

const OURS: &str = "onboarding = false\n";
const NEED: &str = r##"  [{ token = "$need", fg = "#f7768e", rules = [{ contains = "review", fg = "#e0af68" }] }],"##;
const NAMES: &str = r#"  ["state_icon", { token = "workspace", bold = true }, "$project"],"#;
const MACHINE: &str = r#"  ["state_icon", { token = "workspace", bold = true }, { token = "machine", dim = true, rules = [{ equals = "Local", hide = true }] }],"#;

fn sidebar(words: &[&str]) -> String {
    super::super::sidebar(words).unwrap_or_else(|stop| panic!("{words:?}: {stop:?}"))
}

fn ends(words: &[&str]) -> (String, i32) {
    end(super::super::sidebar(words))
}

fn wrong(text: &str, status: i32) -> Done {
    Err(Stop::Wrong(text.to_owned(), status))
}

const ABOUT: &str = "# Heel: names only, and under a lead what it waits on you for, that it's ready or stuck, or how long it has worked, while the report runs.";
const OLD_ABOUT: &str =
    "# Heel: names only, and under a lead what it waits on you for or how long it has worked, while the report runs.";

/// The lines as they were before $stuck.
fn before_stuck() -> String {
    let old = format!("{OURS}\n{}\n", lines()).replace(&format!("{STUCK}\n"), "").replace(ABOUT, OLD_ABOUT);
    assert!(!old.contains("stuck") && old.contains(OLD_ABOUT));
    old
}

/// The same from when they had the machine behind the name in a narrower sidebar, with a setting of the user's among them.
fn before_project() -> String {
    let old = before_stuck().replace(NAMES, MACHINE).replace("sidebar_width = 32", "sidebar_width = 28\nsidebar_max_width = 60");
    assert!(!old.contains("$project") && old.contains("\"machine\"") && old.contains("width = 28"));
    old
}

/// The same from when they had colors of their own.
fn fixed_colors() -> String {
    let old = before_project().replace(STATUS, NEED);
    assert!(!old.contains("state_text") && old.contains("\"$need\""));
    old
}

/// The same from before $working.
fn before_working() -> String {
    let old = fixed_colors().replace("  [\"$working\"],\n", "").replace("row_gap = 1\n", "");
    let old = old.replace(" or how long it has worked,", ",");
    assert!(!old.contains("working") && !old.contains("worked"));
    old
}

/// The lines that are only in one of them: `< ` those of the old, `> ` those of the new, each after the other.
fn difference(old: &str, new: &str) -> Vec<String> {
    let only = |sign, all: &str, other: &str| -> Vec<String> {
        let mut other: Vec<&str> = other.lines().collect();
        let mut is_new = |line: &&str| match other.iter().position(|one| one == line) {
            Some(at) => {
                other.remove(at);
                false
            }
            None => true,
        };
        all.lines().filter(|line| is_new(line)).map(|line| format!("{sign} {line}")).collect()
    };
    [only('<', old, new), only('>', new, old)].concat()
}

/// Those, as `difference` has them.
fn changed(gone: &[&str], come: &[&str]) -> Vec<String> {
    gone.iter().map(|line| format!("< {line}")).chain(come.iter().map(|line| format!("> {line}"))).collect()
}

fn count(text: &str, line: &str) -> usize {
    text.lines().filter(|one| *one == line).count()
}

/// The line after the first that begins with that.
fn after<'a>(text: &'a str, begins: &str) -> &'a str {
    text.lines().skip_while(|line| !line.starts_with(begins)).nth(1).unwrap_or_default()
}

#[test]
fn without_write_it_only_shows_the_change() {
    let (_w, config) = world(OURS);
    let path = config.display();
    assert_eq!(
        sidebar(&[]),
        format!(
            "sidebar: this would go at the end of {path}:\n\n{}\n\n\
             Nothing is changed yet. To add it, run in a terminal: heel sidebar --write",
            lines()
        )
    );
    has(&lines(), &["[ui.sidebar.spaces]", "sidebar_width = 32"]);
    untouched(&config, OURS);
}

#[test]
fn write_adds_it_after_the_users_lines_and_keeps_a_backup() {
    let own = "onboarding = false\n\n[ui.sound]\nenabled = false"; // no newline at the end
    let (w, config) = world(own);
    let path = config.display();
    may(&config, 0o600);
    assert_eq!(
        sidebar(&["--write"]),
        format!(
            "sidebar: kept the old config as {path}.before-heel\n\
             sidebar: added the lines to {path}. To see them, run in a terminal: herdr server reload-config"
        )
    );
    assert_eq!(read(backup(&config)), own);
    // Who may read it may read the old one, and nobody else.
    assert_eq!(fs::metadata(backup(&config)).unwrap().permissions().mode() & 0o777, 0o600);
    let new = read(&config);
    assert_eq!(new, format!("{own}\n\n{}\n", lines()));
    assert_eq!(lines().lines().next(), Some(ABOUT));
    has(&new, &["{ token = \"state_text\""]);
    // A fixed color doesn't follow herdr's theme: only one that herdr has no other way for.
    assert_eq!(new.lines().filter(|line| line.contains("fg =")).collect::<Vec<_>>(), [STUCK]);
    assert_eq!(w.files().text("checked"), Some(new.clone()), "herdr checked something else");
    assert_eq!(sidebar(&["--write"]), format!("sidebar: {path} has these lines already: nothing to do"));
    assert_eq!(read(&config), new);
}

#[test]
fn lines_with_fixed_colors_are_updated() {
    let old = fixed_colors();
    let (w, config) = world(&old);
    let said = sidebar(&[]);
    has(&said, &["has the lines of an earlier Heel. This would change in it:\n\n< ", "\n> ", "state_text"]);
    assert!(said.ends_with("\n\nNothing is changed yet. To change it, run in a terminal: heel sidebar --write"), "{said}");
    untouched(&config, &old);
    assert_eq!(
        sidebar(&["--write"]),
        format!(
            "sidebar: kept the old config as {0}.before-heel\n\
             sidebar: updated the lines in {0}.\n\
             sidebar: They now have the colors of herdr's theme, and follow it.\n\
             sidebar: In the agents list, the project is now behind the name of each lead, and the machine is gone.\n\
             sidebar: In the agents list, a lead that is stuck now says so, in red.\n\
             sidebar: To see them, press Ctrl-C in each open report and run heel layout there, then run: herdr server reload-config",
            config.display()
        )
    );
    lacks(&w.files().text("calls").unwrap_or_default(), "reload-config"); // a report that still runs needs the old row
    assert_eq!(read(backup(&config)), old);
    let new = read(&config);
    assert_eq!(w.files().text("checked"), Some(new.clone()), "herdr checked something else");
    let (gone, come) = ([OLD_ABOUT, MACHINE, NEED, "sidebar_width = 28"], [ABOUT, NAMES, STATUS, STUCK, "sidebar_width = 32"]);
    assert_eq!(difference(&old, &new), changed(&gone, &come));
    has(&sidebar(&["--write"]), &["nothing to do"]);
    // Colors that were changed by hand since, as for another theme, are still in a line of ours.
    is_now(&config, &old.replace("#f7768e", "#F00"));
    sidebar(&["--write"]);
    assert_eq!(count(&read(&config), STATUS), 1);
}

#[test]
fn lines_from_before_the_working_leads_are_updated() {
    let old = before_working();
    let (_w, config) = world(&old);
    sidebar(&["--write"]);
    assert_eq!(read(backup(&config)), old);
    let new = read(&config);
    // Only the comment, the names, the row with $need, and the width.
    assert_eq!(difference(&old, &new).iter().filter(|line| line.starts_with('<')).count(), 4);
    assert_eq!(count(&new, STATUS), 1);
    assert_eq!((after(&new, STATUS), after(&new, STUCK)), (STUCK, "  [\"$working\"],"));
    assert_eq!(after(&new, "[ui.sidebar.agents]"), "row_gap = 1");
    assert_eq!(count(&new, "sidebar_max_width = 60"), 1);
    has(&sidebar(&["--write"]), &["nothing to do"]);
    // A space of the user's own stays. Also after rows that start at the first column, but not one of another table.
    let need = NEED.trim_start();
    for (own, gaps) in [
        (old.replace("[ui.sidebar.agents]", "[ui.sidebar.agents]\nrow_gap = 2"), vec!["row_gap = 2"]),
        (format!("[ui.sidebar.agents]\nrows = [\n[\"workspace\"],\n{need}\n]\nrow_gap = 2\n"), vec!["row_gap = 2"]),
        (
            format!("[ui.sidebar.agents]\nrows = [\n{need}\n]\n[ui.sidebar.spaces]\nrow_gap = 2\n"),
            vec!["row_gap = 1", "row_gap = 2"],
        ),
    ] {
        is_now(&config, &own);
        sidebar(&["--write"]);
        let new = read(&config);
        assert_eq!(new.lines().filter(|line| line.contains("row_gap")).collect::<Vec<_>>(), gaps, "{own}");
        assert_eq!(count(&new, STATUS), 1, "{own}");
    }
}

#[test]
fn the_project_takes_the_place_of_the_machine_once() {
    let old = before_project();
    let (_w, config) = world(&old);
    has(&sidebar(&["--update", "--dry-run"]), &["This would change in it"]);
    untouched(&config, &old);
    let said = sidebar(&["--update"]);
    has(&said, &["updated the lines in", "the project is now behind the name"]);
    lacks(&said, "colors of herdr");
    assert_eq!(read(backup(&config)), old);
    let (gone, come) = ([OLD_ABOUT, MACHINE, "sidebar_width = 28"], [ABOUT, NAMES, STUCK, "sidebar_width = 32"]);
    assert_eq!(difference(&old, &read(&config)), changed(&gone, &come));
    assert_eq!(sidebar(&["--update"]), "");
    has(&sidebar(&["--write"]), &["nothing to do"]);
    assert_eq!(beside(&config), ["config.toml", "config.toml.before-heel"]);
    // Another width of the user's own stays.
    is_now(&config, &old.replace("sidebar_width = 28", "sidebar_width = 40"));
    has(&sidebar(&["--update"]), &["updated the lines in"]);
    assert_eq!(count(&read(&config), "sidebar_width = 40"), 1);
    lacks(&read(&config), "sidebar_width = 32");
    // Lines that end as on Windows are ours too, and keep their ends.
    is_now(&config, &old.replace('\n', "\r\n"));
    has(&sidebar(&["--update"]), &["updated the lines in"]);
    let new = read(&config);
    assert_eq!((count(&new, NAMES), count(&new, "sidebar_width = 32")), (1, 1));
    assert_eq!(new.matches("\r\n").count(), new.matches('\n').count());
    has(&sidebar(&["--write"]), &["nothing to do"]);
}

#[test]
fn the_row_for_a_stuck_lead_comes_once() {
    let old = before_stuck();
    let (w, config) = world(&old);
    let calls = || w.files().text("calls").unwrap_or_default();
    let path = config.display();
    has(&sidebar(&["--update", "--dry-run"]), &["This would change in it", STUCK]);
    untouched(&config, &old);
    lacks(&calls(), "reload-config");
    assert_eq!(
        sidebar(&["--update"]),
        format!(
            "sidebar: kept the old config as {path}.before-heel\n\
             sidebar: updated the lines in {path}.\n\
             sidebar: In the agents list, a lead that is stuck now says so, in red.\n\
             sidebar: To see them, press Ctrl-C in each open report and run heel layout there"
        )
    );
    // At once, as the next report sends what is in the config: a stuck lead would be listed without a word.
    has(&calls(), &["herdr server reload-config\n"]);
    let new = read(&config);
    assert_eq!(new, format!("{OURS}\n{}\n", lines()));
    assert_eq!(difference(&old, &new), changed(&[OLD_ABOUT], &[ABOUT, STUCK]));
    assert_eq!(sidebar(&["--update"]), "");
    has(&sidebar(&["--write"]), &["nothing to do"]);
    // Rows of the user's own stay, and so do the ends of lines as on Windows.
    let own =
        old.replace(NAMES, "  [\"workspace\"],").replace("  [\"$working\"],", "  [\"tab\", \"$working\"],").replace('\n', "\r\n");
    is_now(&config, &own);
    sidebar(&["--update"]);
    assert_eq!(difference(&own, &read(&config)), changed(&[OLD_ABOUT], &[ABOUT, STUCK]));
    assert_eq!(read(&config).matches("\r\n").count(), own.matches('\n').count() + 1);
    // In a color of the user's own it's there too.
    let own = new.replace("#e64553", "#f00");
    is_now(&config, &own);
    assert_eq!(sidebar(&["--update"]), "");
    has(&sidebar(&["--write"]), &["nothing to do"]);
    untouched(&config, &own);
}

/// herdr ends well too if it took only a part. One that doesn't run reads its config when it starts.
#[test]
fn an_update_says_if_herdr_hasnt_read_the_lines() {
    let old = before_stuck();
    let (w, config) = world(&old);
    let but = "\nsidebar: But herdr hasn't taken all of them yet. In each of its sessions, run: herdr server reload-config";
    for (one, by_name, is_told) in [
        ("applied", "applied", false),
        ("down", "down", false),
        ("down", "applied", false),
        ("partial", "applied", true),
        ("applied", "partial", true),
        ("applied", "failed", true),
        ("old", "old", true),
        ("down", "old", true),
    ] {
        w.files().put("reload", one);
        w.files().put("reload-session", by_name);
        is_now(&config, &old);
        let said = sidebar(&["--update"]);
        assert_eq!(said.ends_with(but), is_told, "{one}, {by_name}: {said}");
        assert_eq!(said.contains("reload-config"), is_told, "{one}, {by_name}: {said}");
        assert_eq!(read(&config), format!("{OURS}\n{}\n", lines()));
    }
    // Which ones run isn't known.
    w.files().put("reload", "applied");
    w.files().put("no-sessions", "");
    is_now(&config, &old);
    assert!(sidebar(&["--update"]).ends_with(but));
}

/// Nor where the row that it goes below isn't ours any more, or it can't be known whether it was there.
#[test]
fn it_doesnt_come_back_for_one_who_took_it_out() {
    let (_w, config) = world("");
    let new = format!("{OURS}\n{}\n", lines());
    for own in [
        new.replace(&format!("{STUCK}\n"), ""),
        new.replace(STUCK, &format!("  # {}", STUCK.trim_start())),
        before_stuck().replace(STATUS, "  [\"state_text\"],"),
        before_stuck().replace(OLD_ABOUT, "# mine"),
        new.replace(&format!("{STUCK}\n"), "").replace(ABOUT, "# Heel: names only, mine"),
    ] {
        is_now(&config, &own);
        assert_eq!(sidebar(&["--update"]), "", "{own}");
        assert_eq!(
            sidebar(&["--write"]),
            format!(
                "sidebar: {} has these lines, but the row with $stuck isn't there, so it stays as it is.\n\
                 For the leads that are stuck, put this below the row with state_text by hand:\n\n{STUCK}\n\n\
                 Then run: herdr server reload-config",
                config.display()
            )
        );
        untouched(&config, &own);
    }
    let own = before_stuck().replace(OLD_ABOUT, "# mine").replace(NAMES, "  [\"workspace\"],");
    is_now(&config, &own);
    let said = sidebar(&["--write"]);
    has(&said, &["the row with the names was changed, and the one with $stuck isn't there", STUCK, NAMES]);
    untouched(&config, &own);
}

/// So does ours with the machine put back behind the project.
#[test]
fn a_row_with_the_names_that_the_user_changed_stays() {
    let (_w, config) = world("");
    let with_both = r#"  ["state_icon", { token = "workspace", bold = true }, "$project", { token = "machine", rules = [{ equals = "Local", hide = true }] }],"#;
    for own in [r#"["state_icon", "workspace", "machine"],"#, with_both, &format!("  # {MACHINE}")] {
        let text = format!("{OURS}\n{}\n", lines()).replace(NAMES, own);
        is_now(&config, &text);
        assert_eq!(sidebar(&["--update"]), "", "{own}");
        let said = sidebar(&["--write"]);
        untouched(&config, &text);
        if own == with_both {
            has(&said, &["nothing to do"]);
        } else {
            has(&said, &["the row with the names was changed, so it stays as it is", "\"$project\"],", "sidebar_width = 32"]);
            lacks(&said, "nothing to do");
        }
    }
}

#[test]
fn changed_lines_are_left_alone() {
    let (_w, config) = world("");
    for own in [
        "[ui.sidebar.agents]\nrows = [[\"workspace\", \"$need\"]]".to_owned(),
        format!("[ui.sidebar.agents]\nrows = [\n{}\n]", NEED.replace("e\", rules", "e\", bold = true, rules")),
        format!("[ui.sidebar.agents]\nrows = [\n{NEED}\n  [\"$need\"],\n]"),
    ] {
        is_now(&config, &own);
        let said = sidebar(&["--write"]);
        has(&said, &["has the lines of an earlier Heel, but changed, so it stays as it is", "by hand", STATUS, "[\"$working\"]"]);
        untouched(&config, &own);
    }
}

#[test]
fn an_update_only_puts_lines_of_ours_right() {
    let (_w, config) = world("");
    for own in ["", "onboarding = false", "[ui]\nsidebar_width = 30", "[ui.sidebar.agents]\nrows = [[\"state_text\"]]"] {
        is_now(&config, own);
        assert_eq!(sidebar(&["--update"]), "", "{own}");
        assert_eq!(sidebar(&["--update", "--dry-run"]), "", "{own}");
        untouched(&config, own);
    }
    fs::remove_dir_all(config.parent().unwrap()).unwrap();
    assert_eq!(sidebar(&["--update"]), "");
    assert!(!config.parent().unwrap().exists(), "it made a config");
    is_now(&config, &fixed_colors());
    has(&sidebar(&["--update"]), &["updated the lines in"]);
    assert_eq!(count(&read(&config), STATUS), 1);
    assert_eq!(read(backup(&config)), fixed_colors());
    assert_eq!(sidebar(&["--update"]), "");
}

#[test]
fn wrong_calls_are_refused() {
    let (w, config) = world(&fixed_colors());
    for (words, wrong_word) in [
        (&["--update", "more"][..], "more"),
        (&["--update", "--dry-run", "x"], "--dry-run"),
        (&["--write", "--remove"], "--remove"),
        (&["now"], "now"),
        (&["now", "--write"], "now"),
        (&[""], ""),
    ] {
        let why = format!("heel: sidebar doesn't know {wrong_word}. See: heel help sidebar");
        assert_eq!(super::super::sidebar(words), wrong(&why, 2), "{words:?}");
    }
    untouched(&config, &fixed_colors());
    // An installer that comes by without herdr says nothing of it.
    w.state().missing.push("herdr");
    assert_eq!(super::super::sidebar(&["--write"]), wrong("sidebar: herdr isn't installed", 1));
    assert_eq!(sidebar(&["--update"]), "");
    untouched(&config, &fixed_colors());
}

#[test]
fn a_read_only_config_is_said_so_and_gets_no_backup() {
    if is_root() {
        return;
    }
    let old = before_working();
    let (w, config) = world(&old);
    let folder = config.parent().unwrap();
    let path = config.display();
    may(&config, 0o444);
    let said = sidebar(&["--update"]);
    assert!(
        said.starts_with(&format!("sidebar: {path} is read-only, so nothing is changed.\nFor the colors of herdr's")),
        "{said}"
    );
    has(&said, &[STATUS, "[\"$working\"]"]);
    assert_eq!(ends(&["--write"]), (said, 1));
    untouched(&config, &old);
    // Through a link, and where only the backup can't be made.
    let dotfile = w.folder().join("dotfile");
    fs::rename(&config, &dotfile).unwrap();
    symlink(&dotfile, &config).unwrap();
    has(&sidebar(&["--update"]), &["is read-only"]);
    untouched(&config, &old);
    fs::remove_file(&config).unwrap();
    is_now(&config, &old);
    may(folder, 0o555);
    has(&sidebar(&["--update"]), &[&format!("sidebar: the folder of {path} is read-only")]);
    may(folder, 0o755);
    untouched(&config, &old);
    // Without lines of ours there is nothing to say, and to add them there is.
    is_now(&config, OURS);
    may(&config, 0o444);
    assert_eq!(sidebar(&["--update"]), "");
    let (said, status) = ends(&["--write"]);
    has(&said, &["is read-only", "sidebar_width = 32"]);
    assert_eq!(status, 1);
    untouched(&config, OURS);
}

#[test]
fn one_that_cant_be_read_is_left_alone() {
    let (_w, config) = world("");
    fs::remove_file(&config).unwrap();
    fs::create_dir(&config).unwrap();
    let why = format!("sidebar: can't read {}", config.display());
    for words in [&[][..], &["--write"], &["--update"]] {
        assert_eq!(super::super::sidebar(words), wrong(&why, 1), "{words:?}");
    }
    assert_eq!(beside(&config), ["config.toml"]);
}

#[test]
fn an_earlier_backup_is_kept() {
    let (w, config) = world(OURS);
    fs::write(backup(&config), "mine\n").unwrap();
    let said = sidebar(&["--write"]);
    assert_eq!(read(backup(&config)), "mine\n");
    let new = beside(&config).pop().unwrap();
    has(&said, &[&format!("kept the old config as {}\n", config.with_file_name(&new).display())]);
    assert_eq!(read(config.with_file_name(&new)), OURS);
    // Also within the same second, and one that is a link to nowhere.
    let time = new.strip_prefix("config.toml.before-heel.").unwrap().to_owned();
    fs::write(&config, OURS.repeat(2)).unwrap();
    symlink(w.folder().join("nowhere"), config.with_file_name(format!("config.toml.before-heel.{time}-2"))).unwrap();
    sidebar(&["--write"]);
    assert_eq!(read(config.with_file_name(&new)), OURS);
    assert_eq!(read(config.with_file_name(format!("config.toml.before-heel.{time}-3"))), OURS.repeat(2));
    assert!(!w.folder().join("nowhere").exists());
}

#[test]
fn a_config_that_is_a_link_stays_one() {
    let (w, config) = world("");
    let dotfile = w.folder().join("dotfile");
    fs::write(&dotfile, OURS).unwrap();
    fs::remove_file(&config).unwrap();
    symlink(&dotfile, &config).unwrap();
    sidebar(&["--write"]);
    assert!(config.is_symlink(), "the link is gone");
    has(&read(&dotfile), &["sidebar_width"]);
    assert!(!backup(&config).is_symlink());
    assert_eq!(read(backup(&config)), OURS);
}

#[test]
fn without_a_config_it_makes_one() {
    let w = World::new();
    let folder = w.folder().join(".config");
    sidebar(&[]);
    assert!(!folder.exists(), "it wrote without --write");
    let said = sidebar(&["--write"]);
    lacks(&said, "kept");
    assert_eq!(read(folder.join("herdr/config.toml")), lines() + "\n");
    // It's where herdr has it.
    let other = w.folder().join("other.toml").to_string_lossy().into_owned();
    w.state().sets.insert("XDG_CONFIG_HOME", w.folder().join("xdg").to_string_lossy().into_owned());
    has(&sidebar(&["--write"]), &["/xdg/herdr/config.toml"]);
    w.state().sets.insert("HERDR_CONFIG_PATH", other.clone());
    has(&sidebar(&["--write"]), &[&other]);
    assert_eq!(read(other), lines() + "\n");
}

#[test]
fn ui_settings_of_the_users_own_are_left_alone() {
    let (_w, config) = world("");
    for own in [
        "[ui]\nsidebar_width = 30",
        "[ ui . sidebar . spaces ] # mine\nrow_gap = 1",
        "[\"ui\"]",
        "ui.sidebar_width = 30",
        "ui = { sidebar_width = 30 }",
        "[ui.sidebar.agents]\nrow_gap = 1",
        "[theme.custom]\nred = \"#f00\"",
        "[theme]\ncustom.red = \"#f00\"",
    ] {
        is_now(&config, own);
        let said = sidebar(&["--write"]);
        has(
            &said,
            &["settings of its own, so it stays as it is.\nTo have this look, put this in", "by hand", "sidebar_width = 32"],
        );
        untouched(&config, own);
    }
    is_now(&config, "[ui.sidebar.agents]\nrows = [[\"$stage\"]]");
    has(
        &sidebar(&[]),
        &["\nsidebar: the lines with $stage are from an earlier Heel: these go in their place\nTo have this look"],
    );
}

#[test]
fn commented_out_settings_do_not_count() {
    let (_w, _config) = world("# [ui]\n# rows = [[\"$need\"]]\n[ui.toast]\ndelivery = \"off\"\n");
    has(&sidebar(&["--write"]), &["added the lines"]);
}

#[test]
fn a_config_herdr_does_not_accept_is_not_written() {
    let (w, config) = world(OURS);
    w.says("config-problem", "unknown sidebar token\nand more\n");
    let path = config.display();
    for words in [&[][..], &["--write"]] {
        let (said, status) = ends(words);
        let why = "so it stays as it is. It says:\nunknown sidebar token\nand more\n\nTo have this look, put this in";
        assert!(said.starts_with(&format!("sidebar: herdr doesn't accept {path} with the new lines, {why}")), "{said}");
        assert_eq!(status, 1);
    }
    untouched(&config, OURS);
    is_now(&config, &fixed_colors());
    let (said, status) = ends(&["--update"]);
    has(&said, &["unknown sidebar token", "in the place of the row with $need by hand"]);
    assert_eq!(status, 1);
    untouched(&config, &fixed_colors());
}

#[test]
fn remove_takes_out_only_our_lines() {
    let before = "onboarding = false\n\n[ui.sound]\nenabled = false\n";
    let (_w, config) = world(before);
    let path = config.display();
    assert_eq!(sidebar(&["--remove"]), format!("sidebar: Heel's lines aren't in {path}"));
    untouched(&config, before);
    sidebar(&["--write"]);
    fs::write(&config, read(&config) + "# mine\n").unwrap();
    assert_eq!(sidebar(&["--remove"]), "");
    assert_eq!(read(&config), format!("{before}# mine\n"));
}

#[test]
fn changed_ones_are_not_taken_out() {
    let (_w, config) = world("");
    // Also where the user added a setting below them: it would end up in the table above. And without a newline at the end.
    let range = "so they stay. Take it out by hand: the lines from \"# Heel: names only\" to \"panel_bg\". Then run: herdr server reload-config";
    let list = "so they stay. Take these lines out by hand, but for those that are your own, then each table and bracket that is empty:\n  # Heel: names";
    let bar = lines().lines().find(|line| line.starts_with("tab_bar_right")).unwrap().to_owned() + "\n";
    let key = "[[keys.command]]\nkey = \"f5\"\ncommand = \"lazygit\"\n";
    for (own, is_range, theirs) in [
        (format!("{}\n", lines().replace(&bar, "")), true, ""),
        (format!("{OURS}\n{}\n\n[mine]\nred = 1\n", lines().replace("width = 32", "width = 28")), true, ""),
        (before_stuck(), true, ""),
        (fixed_colors().replace("sidebar_max_width = 60\n", ""), true, ""),
        // Something of the user's own in there, which no copy may have. In a line of Heel's, that one is named as it is.
        (format!("{}\n", lines().replace("timeout_seconds = 4 }]", "timeout_seconds = 4 }, { command = \"date\" }]")), false, ""),
        (format!("{}\n", lines().replace("[\"$working\"]", "[\"$working\", \"$mine\"]")), false, ""),
        (format!("{}\n", lines().replace("width = 32", "width = 30")), false, "width = 30"),
        (format!("{}\n", lines().replace(&bar, &format!("{bar}confirm_close = false\n"))), false, "confirm_close"),
        (format!("{}\n", lines().replace("# No bar behind", &format!("{key}\n# No bar behind"))), false, "lazygit"),
        (format!("{}\n", lines().replace("[ui]\n", "# mine\n[ui]\n")), false, "# mine"),
        (fixed_colors().trim_end().to_owned(), false, "sidebar_max_width"),
        (format!("{}\nred = \"#f00\"\n", lines()), false, "red ="),
        (format!("{}\n# mine\n\n  red = \"#f00\"", lines()), false, "red ="),
    ] {
        is_now(&config, &own);
        let (said, status) = ends(&["--remove"]);
        has(&said, &["were changed since, ", if is_range { range } else { list }]);
        assert!(theirs.is_empty() || !said.contains(theirs), "{said}");
        assert_eq!(said.contains("\n  panel_bg = \"reset\"\nThen run: "), !is_range, "{said}");
        assert_eq!(status, 1);
        untouched(&config, &own);
    }
    // Another table there is fine.
    is_now(&config, &format!("{OURS}\n{}\n\n# mine\n[keys]\n", lines()));
    assert_eq!(sidebar(&["--remove"]), "");
    assert_eq!(read(&config), format!("{OURS}\n# mine\n[keys]\n"));
    if !is_root() {
        let own = lines() + "\n";
        is_now(&config, &own);
        may(&config, 0o444);
        let why = format!("sidebar: {} is read-only, so Heel's lines are still in it", config.display());
        assert_eq!(super::super::sidebar(&["--remove"]), wrong(&why, 1));
        untouched(&config, &own);
    }
}

/// herdr's config may have more than text.
#[test]
fn bytes_that_are_no_text_stay_as_they_are() {
    let (_w, config) = world("");
    fs::write(&config, b"# caf\xe9\nonboarding = false\n").unwrap();
    sidebar(&["--write"]);
    assert!(fs::read(&config).unwrap().starts_with(b"# caf\xe9\nonboarding = false\n\n# Heel"));
    sidebar(&["--remove"]);
    assert_eq!(fs::read(&config).unwrap(), b"# caf\xe9\nonboarding = false\n");
}
