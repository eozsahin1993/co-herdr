use super::super::logic::key::lines;
use super::super::Stop;
use super::*;
use std::cell::RefCell;

const OURS: &str = "onboarding = false\n";
const PLUGIN: &str = "heel";

/// A world with that config, and a herdr that has the plugin.
fn with(config: &str) -> (World, PathBuf) {
    let (w, path) = world(config);
    w.says("plugins", "heel\n");
    (w, path)
}

fn key(words: &[&str]) -> String {
    let done = super::super::key(words, &mut |question| panic!("it asks {question}"));
    done.unwrap_or_else(|stop| panic!("{words:?}: {stop:?}"))
}

fn ends(words: &[&str]) -> (String, i32) {
    end(super::super::key(words, &mut |question| panic!("it asks {question}")))
}

/// What the installer asks, if anything, and what it says after that answer.
fn ask(answer: Option<&str>) -> (Option<String>, String) {
    let asked = RefCell::new(None);
    let said = super::super::key(&["--ask"], &mut |question| {
        *asked.borrow_mut() = Some(question.to_owned());
        answer.map(str::to_owned)
    });
    (asked.take(), said.unwrap())
}

#[test]
fn without_a_flag_it_only_shows_it() {
    let (w, config) = with(OURS);
    let path = config.display();
    let shown = format!(
        "ctrl+b, then shift+c would open the coordinator of the project you're in. This would go at the end of {path}:\n\n{}\n\n\
         Nothing is changed yet. To add it, run in a terminal: heel key --write",
        lines(PLUGIN)
    );
    has(&shown, &["command = \"heel.open\""]);
    assert_eq!(key(&[]), shown);
    untouched(&config, OURS);
    w.without("plugins");
    let said = key(&[]);
    let link = said.strip_prefix(&shown).unwrap();
    assert!(
        link.starts_with("\n\nherdr doesn't have the plugin yet that the key needs. To add it: herdr plugin link "),
        "{link}"
    );
}

#[test]
fn write_adds_it_once_and_remove_takes_it_out_again() {
    let own = "onboarding = false\n\n[keys]\nprefix = \"ctrl+a\""; // no newline at the end
    let (w, config) = with(own);
    let path = config.display();
    let there = format!("There is a key for it already, in {path}");
    assert_eq!(
        key(&["--write"]),
        format!("Added it to {path}, and kept the old one as {path}.before-heel. In herdr, press ctrl+a, then shift+c")
    );
    assert_eq!(read(&config), format!("{own}\n\n{}\n", lines(PLUGIN)));
    assert_eq!(w.files().text("checked"), Some(read(&config)), "herdr checked something else");
    let calls = w.files().text("calls").unwrap();
    has(&calls, &["herdr server reload-config\n", "herdr --session default server reload-config\n"]);
    lacks(&calls, "--session old");
    assert_eq!(key(&["--words"]), "ctrl+a, then shift+c");
    assert_eq!(key(&["--write"]), there);
    assert_eq!(key(&[]), there);
    fs::write(&config, read(&config) + "# mine\n").unwrap();
    fs::remove_file(backup(&config)).unwrap();
    assert_eq!(key(&["--remove"]), format!("Took the key out of {path}, and kept the old one as {path}.before-heel"));
    assert_eq!(read(&config), format!("{own}\n# mine\n"));
    assert_eq!(key(&["--remove"]), format!("There is no key for it in {path}"));
    assert_eq!(ends(&["--words"]), (String::new(), 1));
}

/// The key works, or stops, only once herdr has read that. One that doesn't run reads it when it starts.
#[test]
fn it_says_if_herdr_hasnt_read_that() {
    let (w, config) = with(OURS);
    let path = config.display();
    let but = "But herdr hasn't taken that yet. In each of its sessions, run: herdr server reload-config";
    for (one, by_name, is_told) in [
        ("applied", "applied", false),
        ("down", "down", false),
        ("partial", "applied", true),
        ("applied", "failed", true),
        ("down", "old", true),
    ] {
        w.files().put("reload", one);
        w.files().put("reload-session", by_name);
        is_now(&config, OURS);
        let press = if is_told { format!(". {but}\nThen press") } else { ". In herdr, press".to_owned() };
        let added = key(&["--write"]);
        assert!(added.ends_with(&format!("{press} ctrl+b, then shift+c")), "{one}, {by_name}: {added}");
        let removed = key(&["--remove"]);
        assert!(removed.starts_with(&format!("Took the key out of {path}, and kept")), "{removed}");
        assert_eq!(removed.ends_with(&format!(". {but}")), is_told, "{one}, {by_name}: {removed}");
        assert_eq!(removed.contains("reload-config"), is_told, "{one}, {by_name}: {removed}");
        // The installer says no more than that.
        assert_eq!(ask(Some("y\n")).1, if is_told { but } else { "" }, "{one}, {by_name}");
        assert_eq!(read(&config).matches("heel.open").count(), 1);
    }
}

#[test]
fn a_key_that_does_something_else_is_left_alone() {
    let (w, config) = with(OURS);
    let path = config.display();
    w.says("config-problem", "prefix+shift+c: kept keys.new_tab, disabled keys.command[0].key\n");
    let by_hand = format!(
        "so nothing was changed.\n\nTo have it, put this in {path} by hand, with a key of your choice:\n\n{}\n\n\
         Then run: herdr server reload-config",
        lines(PLUGIN)
    );
    let taken = format!("ctrl+b, then shift+c does something else in your herdr already, {by_hand}");
    assert_eq!(ends(&["--write"]), (taken.clone(), 1));
    assert_eq!(ends(&[]), (taken, 0));
    // The installer doesn't offer what can't work.
    assert_eq!(ask(Some("y\n")), (None, String::new()));
    w.says("config-problem", "line 1: no such setting\n");
    let refused = format!("herdr doesn't accept {path} with it. It says: line 1: no such setting, {by_hand}");
    assert_eq!(ends(&["--write"]), (refused, 1));
    untouched(&config, OURS);
}

/// A setting right below our lines would end up in the table above them.
#[test]
fn one_that_the_user_added_to_is_not_taken_out() {
    let ours = format!("{OURS}\n{}\n", lines(PLUGIN));
    let before = format!("{ours}\nwidth = \"50%\"\n");
    let (w, config) = with(&before);
    let path = config.display();
    let why = format!("heel: the key in {path} isn't as Heel wrote it, so it stays as it is. Take it out by hand");
    assert_eq!(super::super::key(&["--remove"], &mut |_| None), Err(Stop::Wrong(why, 1)));
    untouched(&config, &before);
    lacks(&w.files().text("calls").unwrap_or_default(), "reload-config");
    // Another table there is fine.
    is_now(&config, &format!("{ours}\n[ui]\nx = 1\n"));
    key(&["--remove"]);
    assert_eq!(read(&config), format!("{OURS}\n[ui]\nx = 1\n"));
}

#[test]
fn one_that_the_user_changed_is_not_taken_out() {
    let own = "[[keys.command]]\nkey = \"prefix+o\"\ntype = \"plugin_action\"\ncommand = \"heel.open\"\n";
    let (_w, config) = with(own);
    has(&key(&["--write"]), &["There is a key for it already"]);
    // Nor is ours, as long as that one stays.
    for text in [own.to_owned(), format!("{own}\n{}\n", lines(PLUGIN))] {
        is_now(&config, &text);
        let (said, status) = ends(&["--remove"]);
        has(&said, &["isn't as Heel wrote it"]);
        assert_eq!(status, 1);
        untouched(&config, &text);
    }
}

#[test]
fn one_in_a_comment_is_none() {
    let (_w, config) = with("");
    for (text, is_there) in [
        ("# command = \"heel.open\"\n", false),
        ("command = \"lazygit\" # was \"heel.open\"\n", false),
        ("command = [{ key = \"prefix+#\", command = 'heel.open' }] # mine\n", true),
    ] {
        is_now(&config, text);
        assert_eq!(key(&[]).contains("There is a key for it already"), is_there, "{text}");
    }
}

/// As they're written in the config, whatever is around them.
#[test]
fn the_users_own_key_is_the_one_it_names() {
    let other = "[[keys.command]]\nkey = \"prefix+x\"\ncommand = \"lazygit\"\n";
    let (_w, config) = with("");
    for (text, words) in [
        (format!("{other}[[keys.command]]\ncommand = 'heel.open' # mine\nkey = 'ctrl+alt+c'\r\n{other}"), "ctrl+alt+c"),
        (
            format!("[keys]\nprefix = \"ctrl+a\"\n{other}[[keys.command]]\nkey = \"prefix+o\"\ncommand = \"heel.open\"\n"),
            "ctrl+a, then o",
        ),
    ] {
        is_now(&config, &text);
        assert_eq!(key(&["--words"]), words);
    }
    // Where it can't tell, it names none.
    is_now(&config, "[[keys.command]]\nkey = [\"prefix+o\", \"f5\"]\ncommand = \"heel.open\"\n");
    assert_eq!(ends(&["--words"]), (String::new(), 1));
}

#[test]
fn the_installer_asks_once() {
    let (w, config) = with(OURS);
    let asks = "A key for it, in herdr? ctrl+b, then shift+c opens the coordinator of the project you're in.\n\
                That adds a few lines to ~/.config/herdr/config.toml. [Y/n] ";
    let no = (Some(asks.to_owned()), "No key. For one later: heel key --write".to_owned());
    assert_eq!(ask(Some("n\n")), no);
    untouched(&config, OURS);
    assert_eq!(ask(Some("y\n")), (None, String::new()));
    // Then it doesn't ask herdr either, about a key that nobody wants.
    w.without("checked");
    ask(Some("y\n"));
    assert_eq!(w.files().text("checked"), None);
    // What they ask for later counts again. Whoever is gone before an answer gets no key.
    for answer in [Some("maybe\n"), None] {
        key(&["--write"]);
        key(&["--remove"]);
        assert_eq!(ask(answer), no, "{answer:?}");
        assert_eq!(ask(Some("y\n")).0, None);
    }
    for answer in ["\n", "y\n", " Yes \n"] {
        let _ = fs::remove_file(w.folder().join("heel/state/no-key"));
        is_now(&config, OURS);
        assert_eq!(ask(Some(answer)), (Some(asks.to_owned()), String::new()), "{answer:?}");
        assert_eq!(read(&config).matches("heel.open").count(), 1);
        assert_eq!(ask(Some("y\n")).0, None); // it's there now
    }
}

#[test]
fn a_config_that_cant_be_written_is_said_so() {
    if is_root() {
        return;
    }
    let (_w, config) = with(OURS);
    may(&config, 0o444);
    let (said, status) = ends(&["--write"]);
    has(&said, &[&format!("{} is read-only, so nothing was changed.\n\nTo have it, put this in ", config.display())]);
    assert_eq!(status, 1);
    assert_eq!(ask(Some("y\n")), (None, String::new()));
    untouched(&config, OURS);
    let ours = format!("{}\n", lines(PLUGIN));
    is_now(&config, &ours);
    may(&config, 0o444);
    let why = format!("heel: {} is read-only, so it stays as it is. Take it out by hand", config.display());
    assert_eq!(ends(&["--remove"]), (why, 1));
    untouched(&config, &ours);
}

#[test]
fn wrong_calls_are_refused() {
    let (w, config) = with(OURS);
    let two = ("heel: key takes one flag, not also --remove. See: heel help key".to_owned(), 2);
    assert_eq!(ends(&["--nonsense"]), ("heel: key doesn't know --nonsense. See: heel help key".to_owned(), 2));
    assert_eq!(ends(&["--write", "--remove"]), two);
    untouched(&config, OURS);
    w.state().missing.push("herdr");
    assert_eq!(ends(&["--write"]), ("heel: herdr isn't installed".to_owned(), 1));
    assert_eq!(ends(&["--write", "--remove"]), two);
}

/// `heel uninstall` takes out just what `heel key --remove` does, and stops at the same.
#[test]
fn an_uninstall_takes_out_the_same() {
    let ours = lines(PLUGIN);
    let own = "[[keys.command]]\nkey = \"prefix+o\"\ncommand = \"heel.open\"\n";
    let configs = [
        ("".to_owned(), None),
        (OURS.to_owned(), None),
        (format!("{ours}\n"), Some("".to_owned())),
        (format!("{OURS}\n{ours}\n\n# mine\n"), Some(format!("{OURS}\n# mine\n"))),
        (format!("{ours}\n\nwidth = \"50%\"\n"), None),
        (format!("{ours}\n\n[ui]\nx = 1\n"), Some("\n[ui]\nx = 1\n".to_owned())),
        (own.to_owned(), None),
        ("[keys]\ncommand = [{ key = \"f5\", type = \"plugin_action\", command = \"heel.open\" }]\n".to_owned(), None),
        (format!("{ours}\n{own}"), None),
    ];
    for (before, after) in configs {
        let (_w, config) = with(&before);
        let theirs = super::super::ours();
        assert_eq!(theirs.has_key, before.contains("heel.open"), "{before}");
        assert_eq!(theirs.plugin(), PLUGIN);
        let removed = if theirs.has_key { theirs.removes_key() } else { Ok(()) };
        assert_eq!(removed.is_ok(), after.is_some() || !theirs.has_key, "{before}: {removed:?}");
        assert_eq!(read(&config), after.unwrap_or(before.clone()), "{before}");
        let (_w, other) = with(&before);
        let _ = super::super::key(&["--remove"], &mut |question| panic!("it asks {question}"));
        assert_eq!(read(&other), read(&config), "{before}");
    }
}
