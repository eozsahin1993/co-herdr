//! Claude Code, for what has moved into the program. Its logs and its theme are in files of their own beside this one.

use super::claude_talks::{was_told, Talk};
use super::{Agent, Pull, Runs};
use crate::ask::{end_within, End, Group, Result, Why};
use std::collections::BTreeSet;
use std::time::{Duration, Instant};

/// How long it may take to say something about itself, with all that it's asked for that.
const PATIENCE: Duration = Duration::from_secs(60);
const MODELS: &[&str] = &["fable", "opus", "sonnet", "haiku"];
/// What the lines above and below its input box begin with.
const RULE: &str = "──────────";

pub struct Claude;

impl Agent for Claude {
    fn kind(&self) -> &'static str {
        "claude"
    }

    fn models(&self) -> &'static [&'static str] {
        MODELS
    }

    fn efforts(&self) -> &'static [&'static str] {
        &["low", "medium", "high", "xhigh", "max"]
    }

    /// Levels and models change with its versions. With an effort that it doesn't have it would start on its default, with a warning
    /// that nobody sees. One too old to say anything counts as fine.
    fn check(&self, group: Group, model: &str, effort: &str) -> Result<Runs> {
        if model.is_empty() && effort.is_empty() {
            return Ok(Runs::Yes(String::new()));
        }
        let mut options = Vec::new();
        for (option, value) in [("--model", model), ("--effort", effort)] {
            if !value.is_empty() {
                options.extend([option, value]);
            }
        }
        let told = says(PATIENCE, group, &options, "/effort status")?;
        Ok(becomes(model, effort, &format!("{}\n{}", String::from_utf8_lossy(&told.out), told.words)))
    }

    fn runs_as(&self, group: Group, model: &str) -> Result<Option<(String, String)>> {
        let until = Instant::now() + PATIENCE;
        let ask = |model: &str, command: &str| {
            let options = if model.is_empty() { vec![] } else { vec!["--model", model] };
            says(until.saturating_duration_since(Instant::now()), group, &options, command)
                .map(|told| String::from_utf8_lossy(&told.out).into_owned())
        };
        let (mut name, mut effort) = (model.to_owned(), String::new());
        if model.is_empty() {
            if let Some((now, its)) = current(&ask("", "/model")?) {
                // What it says of its own default, with no model set.
                (name, effort) = (now.strip_suffix(" (default)").unwrap_or(&now).to_owned(), its);
                // "Opus 5.6" is `opus` in short, but only if that is this one, and not a newer.
                let short = name.split(' ').next().unwrap_or_default().to_lowercase();
                if MODELS.contains(&short.as_str()) {
                    let now = ask(&short, "/model")?;
                    if ["", " (default)"].iter().any(|end| now.contains(&format!("Current model: `{name}{end}`"))) {
                        name = short;
                    }
                }
            }
        }
        if effort.is_empty() {
            // "Effort level: auto (currently medium)", or "Current effort level: high (some words)"
            let told = ask(model, "/effort status")?;
            if !told.contains("Effort isn't used on") {
                let its = word_after(&told, "(currently ", ")").or_else(|| word_after(&told, "level: ", ""));
                effort = its.unwrap_or_default().to_owned();
            }
        }
        Ok(Some((name, effort)))
    }

    fn least_compact(&self) -> Option<u64> {
        Some(100_000)
    }

    /// Only what's below the input box counts, as in "auto mode on · 1 shell · ↓ to manage", with or without empty lines before it.
    /// The same words higher up may be a test, a diff, or an earlier turn's "done" line, long out of date. With nothing below an input
    /// box, the whole screen counts.
    fn shows_job(&self, screen: &str) -> bool {
        let mut footer = Vec::new();
        for line in screen.lines() {
            if line.starts_with(RULE) {
                footer.clear();
            } else {
                footer.push(line);
            }
        }
        if footer.iter().all(|line| line.trim().is_empty()) {
            return screen.lines().any(counts_jobs);
        }
        footer.into_iter().any(counts_jobs)
    }

    /// A question's last lines say "Enter to select · ↑/↓ to navigate · Esc to cancel". What it gives are its options.
    fn question(&self, screen: &str) -> Option<String> {
        let full: Vec<&str> = screen.lines().filter(|line| !line.trim().is_empty()).collect();
        let footer = full[full.len().saturating_sub(12)..].join(" ");
        let footer = footer.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
        let says = |words: &str| footer.contains(words);
        if !says("enter to select") || says("do you want to proceed") || says("tab to amend") {
            return None;
        }
        let options: Vec<&str> = full.into_iter().filter_map(option).collect();
        (!options.is_empty()).then(|| options.join("\n"))
    }

    fn closes_question(&self) -> &'static str {
        "esc"
    }

    fn was_told(&self, folder: &str, since: f64, text: &str) -> bool {
        was_told(folder, since, text)
    }

    fn pulls(&self, talk: &str) -> BTreeSet<Pull> {
        Talk::of(talk).map(|talk| talk.pulls()).unwrap_or_default()
    }
}

/// Whether its input box, on a screen read with its colors, holds text of the user's that isn't sent yet. The box is what's between
/// the last two lines. What they type has no color, and Claude's own hints do.
#[cfg_attr(not(test), allow(dead_code, reason = "for bin/resume.sh, once that has moved"))]
pub fn has_typed(screen: &str) -> bool {
    let (mut inside, mut text) = (String::new(), String::new());
    for line in screen.lines() {
        let (all, plain) = without_colors(line);
        if all.starts_with(RULE) {
            inside = std::mem::take(&mut text);
        } else {
            text += &plain;
        }
    }
    inside.chars().any(|c| !c.is_whitespace() && c != '❯')
}

/// What a line of a screen says, and what of it has no color or other look.
fn without_colors(line: &str) -> (String, String) {
    let (mut all, mut plain, mut colored) = (String::new(), String::new(), false);
    let mut rest = line;
    while let Some(c) = rest.chars().next() {
        let look = rest.strip_prefix("\u{1b}[").and_then(|look| {
            let end = look.find(|c: char| !c.is_ascii_digit() && c != ';' && c != ':')?;
            look[end..].starts_with('m').then(|| (&look[..end], &look[end + 1..]))
        });
        if let Some((look, after)) = look {
            let mut parts = look.split(';');
            colored =
                !(matches!(parts.next(), Some("" | "0" | "22" | "39")) && parts.all(|part| matches!(part, "0" | "22" | "39")));
            rest = after;
            continue;
        }
        all.push(c);
        if !colored {
            plain.push(c);
        }
        rest = &rest[c.len_utf8()..];
    }
    (all, plain)
}

/// What Claude Code says to a command of its own. That is quick and local: no prompt is sent, and none of the user's hooks or servers
/// run. If it isn't there, or doesn't know that, it says nothing. Fails only if it takes too long.
fn says(limit: Duration, group: Group, options: &[&str], command: &str) -> Result<End> {
    let words = [&["--safe-mode", "--no-session-persistence"], options, &["-p", command]].concat();
    match end_within(limit, group, None, "claude", &words) {
        Err(failed) if !matches!(failed.why, Why::TooLong(_)) => Ok(End::default()),
        end => end,
    }
}

/// What it told about that model and that effort.
fn becomes(model: &str, effort: &str, told: &str) -> Runs {
    if told.contains("Unknown --effort value") {
        let levels = told.split_once("Valid values: ").map(|(_, levels)| levels.split('.').next().unwrap_or_default());
        let only = levels.filter(|levels| !levels.is_empty()).map(|levels| format!(", only {levels}"));
        return Runs::No(format!("Claude Code has no effort {effort}{}", only.unwrap_or_default()));
    }
    let mut notes = Vec::new();
    if told.contains("doesn't recognize the model") {
        notes.push(format!(
            "Claude Code doesn't know the model {model}, so it may not work. An effort alone is written like: default xhigh"
        ));
    }
    // CLAUDE_CODE_EFFORT_LEVEL, in the shell or in a settings file, beats what a session is started with.
    let now = told.lines().find_map(|line| Some(word(line.rsplit_once("Current effort level: ")?.1)));
    let asked = effort.to_lowercase();
    if effort.is_empty() {
    } else if told.contains("Effort isn't used on") {
        let model = if model.is_empty() { "the default model" } else { model };
        notes.push(format!("{model} has no effort levels, so the effort {effort} does nothing"));
    } else if let Some(now) = now.filter(|now| !now.is_empty() && *now != asked && asked != "ultracode") {
        notes.push(format!("Claude Code would run at the effort {now}, not {effort}: is CLAUDE_CODE_EFFORT_LEVEL set?"));
    }
    Runs::Yes(notes.join("\n"))
}

/// The model that it says is the current one, and the effort if it says that too: "Current model: `Opus 5.6` (effort: xhigh)".
fn current(told: &str) -> Option<(String, String)> {
    told.split("Current model: `").skip(1).find_map(|rest| {
        let (name, rest) = rest.split_once('`').filter(|(name, _)| !name.is_empty())?;
        let effort = rest.strip_prefix(" (effort: ").and_then(|rest| Some(rest.split_once(')')?.0));
        let effort = effort.filter(|effort| effort.bytes().all(|letter| letter.is_ascii_lowercase()));
        Some((name.to_owned(), effort.unwrap_or_default().to_owned()))
    })
}

/// The small letters that it begins with.
fn word(text: &str) -> &str {
    &text[..text.find(|letter: char| !letter.is_ascii_lowercase()).unwrap_or(text.len())]
}

/// The first word in small letters that stands right after that, and right before this.
fn word_after<'a>(text: &'a str, before: &str, after: &str) -> Option<&'a str> {
    text.split(before).skip(1).find_map(|rest| {
        let word = word(rest);
        (!word.is_empty() && rest[word.len()..].starts_with(after)).then_some(word)
    })
}

/// Whether the line counts background jobs: "· 2 shells", ", 1 monitor", or with nothing before it.
fn counts_jobs(line: &str) -> bool {
    [" shell", " monitor", " MCP task", " background"].iter().flat_map(|job| line.match_indices(job)).any(|(at, _)| {
        let count = &line[..at];
        let before = count.trim_end_matches(|c: char| c.is_ascii_digit());
        before.len() < count.len()
            && (before.ends_with("· ") || before.ends_with(", ") || before.bytes().all(|letter| letter == b' '))
    })
}

/// An option of a question, from its number on: "2. Blue".
fn option(line: &str) -> Option<&str> {
    let from = &line[line.find(|c: char| c.is_ascii_digit())?..];
    from.trim_start_matches(|c: char| c.is_ascii_digit()).starts_with(". ").then_some(from)
}

/// claude.sh has some of the same in shell, for the scripts that haven't moved. Both are held to the same here.
#[cfg(test)]
pub mod tests {
    use super::*;
    use std::io::Write as _;
    use std::process::{Command, Stdio};
    use std::thread;

    /// How that ends in shell, with the functions of claude.sh there, `args` from $1 on, and that to read. In a made-up world its home
    /// folder is that of the world.
    pub fn shell(script: &str, args: &[&str], input: &str) -> (bool, String) {
        let load = concat!(env!("CARGO_MANIFEST_DIR"), "/../agents/load.sh");
        let script = format!("set -euo pipefail; source \"$0\"; use_agent claude; {script}");
        let mut bash = Command::new("bash");
        bash.args(["-c", &script, load]).args(args).env("HOME", crate::home());
        let mut bash = bash.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
        let (mut stdin, input) = (bash.stdin.take().unwrap(), input.to_owned());
        thread::spawn(move || drop(stdin.write_all(input.as_bytes()))); // it may end before it has read all
        let end = bash.wait_with_output().unwrap();
        assert_eq!(String::from_utf8_lossy(&end.stderr), "", "{script}");
        (end.status.success(), String::from_utf8(end.stdout).unwrap().trim_end().to_owned())
    }

    /// A screen with that above its input box, in it, and below it.
    fn screen(above: &str, typed: &str, footer: &str) -> String {
        let rule = "─".repeat(80);
        format!("{above}\n\n{rule}\n❯ {typed}\n{rule}\n{footer}\n")
    }

    #[test]
    fn only_a_job_that_is_counted_below_the_input_box_runs() {
        let long = "2 shells\n".repeat(20_000);
        for (screen, runs) in [
            (screen("", "", "  ⏵⏵ auto mode on · 1 shell · ↓ to manage"), true),
            (screen("", "", "\n\n  ⏵⏵ auto mode on · 12 shells"), true),
            (screen("", "", "  2 monitors"), true),
            (screen("", "", "1 background task"), true),
            (screen("", "", "auto mode on · 1 shell, 1 monitor"), true),
            (screen("", "", "auto mode on · no shell, 3 MCP tasks"), true),
            (screen(&long, "", "auto mode on · 1 shell"), true),
            (screen(&long, "", "auto mode on"), false),
            (screen("· 1 shell", "2 shells", "auto mode on (shift+tab to cycle)"), false),
            (screen("", "", "auto mode on · 1 shelf · a shell"), false),
            (screen("", "", "took 2 shells"), false),
            (screen("", "", "a1 shell"), false),
            (screen("", "", " · 1  shell"), false),
            (screen("", "", " · x1 shell"), false),
            // With nothing below, it can't be told what is old.
            (screen("ran it · 1 shell", "", " "), true),
            (screen("ran it", "", ""), false),
            ("· 1 shell still running".to_owned(), true),
            ("· 1 shell\n──────────\n".to_owned(), true),
            ("· 1 shell\n──────────\nbash$".to_owned(), false),
            // A line that is shorter, or begins with something else, is none of the box.
            ("· 1 shell\n─────────\nbash$".to_owned(), true),
            ("· 1 shell\n ──────────\nbash$".to_owned(), true),
            (String::new(), false),
        ] {
            let end = &screen[screen.char_indices().rev().nth(300).map_or(0, |(at, _)| at)..];
            assert_eq!(Claude.shows_job(&screen), runs, "{end}");
            assert_eq!(shell("agent_shows_background_job", &[], &screen).0, runs, "in shell: {end}");
        }
    }

    #[test]
    fn what_the_user_has_typed_has_no_color() {
        let rule = format!("\x1b[38;5;244m{}\x1b[39m", "─".repeat(80));
        for (inside, typed) in [
            ("❯ ", false),
            ("❯\u{a0}", false),
            ("❯ fix it", true),
            ("\x1b[2m❯ \x1b[0mfix it\r", true),
            ("❯ \x1b[2mTry \"fix it\"\x1b[22m", false),
            ("❯ \x1b[7mT\x1b[0;2mry it\x1b[0m", false),
            ("❯ \x1b[7mT\x1b[0mry it", true),
            ("❯ \x1b[38;2;1;2;3mhint \x1b[1mmore\x1b[m \r", false),
            ("❯ \x1b[38:5:1mhint\x1b[0;39m", false),
            ("❯ \x1b[2Khint", true),
            ("❯\n  second line", true),
            ("", false),
        ] {
            let below = "\x1b[2m  ⏵⏵ auto mode on\x1b[0m plain";
            for (screen, typed) in [
                (format!("said before\n{rule}\n{inside}\n{rule}\n{below}\n"), typed),
                (format!("{rule}\nin an older box\n{rule}\ntext\n{rule}\n{inside}\n{rule}\n"), typed),
                (format!("no box\n{inside}\n"), false),
            ] {
                assert_eq!(has_typed(&screen), typed, "{screen:?}");
                assert_eq!(shell("agent_has_typed", &[], &screen).0, typed, "in shell: {screen:?}");
            }
        }
    }

    #[test]
    fn a_question_is_one_with_options_to_choose_from() {
        let footer = "Enter to select · ↑/↓ to navigate · Esc to cancel";
        let asked = "Which color?\n\n❯ 1. Blue\n     as the sky is\n  2. Red 3. or so\n  10. Type something.\n────\n  11. Chat about this\n";
        let options = "1. Blue\n2. Red 3. or so\n10. Type something.\n11. Chat about this";
        let narrow = "Enter to\n select · ↑/↓ to\n navigate";
        let far = format!("{asked}{footer}\n{}", "more\n".repeat(12));
        for (screen, options) in [
            (format!("{asked}\n{footer}\n\n"), Some(options)),
            (format!("{asked}\n{}", footer.to_uppercase()), Some(options)),
            (format!("{asked}{narrow}"), Some(options)),
            (format!("Which one?\n{footer}"), None),
            (format!("{asked}{footer}\nDo you want to proceed?"), None),
            (format!("{asked}{footer} · Tab to amend"), None),
            (asked.to_owned(), None),
            (far, None),
            (String::new(), None),
        ] {
            assert_eq!(Claude.question(&screen).as_deref(), options, "{screen}");
            assert_eq!(
                shell("agent_question", &[], &screen),
                (options.is_some(), options.unwrap_or_default().to_owned()),
                "{screen}"
            );
        }
        assert_eq!(shell("echo $agent_close_question", &[], "").1, Claude.closes_question());
    }

    #[test]
    fn what_becomes_of_a_model_and_an_effort_is_said_the_same() {
        let yes = |note: &str| Runs::Yes(note.to_owned());
        let no = |why: &str| Runs::No(why.to_owned());
        let unknown = "Warning: Unknown --effort value 'hihg' — ignoring it and using the default effort.";
        let recognize = "Claude Code doesn't recognize the model \"opsu\". Did you mean \"opus\"?";
        let new = "Claude Code doesn't know the model opsu, so it may not work. An effort alone is written like: default xhigh";
        let set = "Claude Code would run at the effort low, not High: is CLAUDE_CODE_EFFORT_LEVEL set?";
        for (model, effort, told, runs) in [
            ("opus", "high", "Current effort level: high (some words)", yes("")),
            ("opus", "High", "Current effort level: high", yes("")),
            ("opus", "High", "Current effort level: low (some words)", yes(set)),
            ("opus", "ultracode", "Current effort level: xhigh", yes("")),
            ("opus", "high", "Current effort level: ", yes("")),
            ("opus", "", "Current effort level: low", yes("")),
            ("opus", "high", "claude: command not found", yes("")),
            (
                "",
                "hihg",
                &format!("{unknown} Valid values: low, high. Or so."),
                no("Claude Code has no effort hihg, only low, high"),
            ),
            ("", "hihg", unknown, no("Claude Code has no effort hihg")),
            ("", "hihg", &format!("{unknown} Valid values: ."), no("Claude Code has no effort hihg")),
            ("opsu", "", recognize, yes(new)),
            ("opsu", "High", &format!("{recognize}\nCurrent effort level: low"), yes(&format!("{new}\n{set}"))),
            (
                "haiku",
                "low",
                "Effort level: auto · Effort isn't used on haiku",
                yes("haiku has no effort levels, so the effort low does nothing"),
            ),
            ("", "low", "Effort isn't used on it", yes("the default model has no effort levels, so the effort low does nothing")),
            ("haiku", "", "Effort isn't used on haiku", yes("")),
        ] {
            assert_eq!(becomes(model, effort, told), runs, "{told}");
            let script = "claude() { printf '%s\\n' \"$ANSWER\" >&2; }; ANSWER=$3; agent_check_model \"$1\" \"$2\"";
            let (Runs::Yes(words) | Runs::No(words)) = &runs;
            assert_eq!(shell(script, &[model, effort, told], ""), (matches!(runs, Runs::Yes(_)), words.clone()), "{told}");
        }
        let least = shell("echo $agent_least_compact", &[], "").1;
        assert_eq!(least.parse().ok(), Claude.least_compact());
    }

    /// Nobody waits for a session that isn't answered, nor is anything asked that could cost tokens.
    #[test]
    fn it_is_asked_only_what_it_answers_by_itself() {
        let w = crate::world::World::new();
        let asked = |model: &str, effort: &str| Claude.check(Group::Ours, model, effort).unwrap();
        assert_eq!(asked("", ""), Runs::Yes(String::new()));
        assert!(w.calls().is_empty());
        asked("opus", "high");
        asked("", "low");
        Claude.runs_as(Group::Ours, "").unwrap();
        let safe = "claude --safe-mode --no-session-persistence";
        assert_eq!(
            w.calls(),
            [
                format!("{safe} --model opus --effort high -p /effort status"),
                format!("{safe} --effort low -p /effort status"),
                format!("{safe} -p /model"),
                format!("{safe} --model opus -p /model"),
            ]
        );
    }

    #[test]
    fn what_it_runs_as_is_what_it_says_itself() {
        let w = crate::world::World::new();
        let now = |model: &str| Claude.runs_as(Group::Ours, model).unwrap().unwrap();
        let is = |model: &str, effort: &str| (model.to_owned(), effort.to_owned());
        assert_eq!(now(""), is("opus", "xhigh"));
        assert_eq!(now("sonnet"), is("sonnet", "medium"));
        assert_eq!(now("claude-haiku-4-5"), is("claude-haiku-4-5", ""));
        for (says, model, effort) in [
            // With no model set, it says so inside the name.
            ("Current model: `Opus 5.6 (default)`", "opus", "medium"),
            ("Current model: `Opus 4.8 (default)` (effort: low)", "Opus 4.8", "low"),
            // A version without the short name that is this one: the whole name.
            ("Current model: `Opus 4.8` (effort: high)", "Opus 4.8", "high"),
            ("Current model: `Newt 1` (effort: high)", "Newt 1", "high"),
            ("Current model: `Newt 1` (effort: 3)", "Newt 1", "medium"),
            ("Current model: `` Current model: `Newt 1`", "Newt 1", "medium"),
            // What it doesn't say isn't made up.
            ("Something else.", "", "medium"),
        ] {
            w.says("runs-as", says);
            assert_eq!(now(""), is(model, effort), "{says}");
        }
    }
}
