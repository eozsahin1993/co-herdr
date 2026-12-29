//! What `settings.sh show` and `line` print: for an agent, for the user in a chat, and for a terminal.

use crate::settings::logic::catalog::Key;
use crate::settings::logic::in_force::Whose;
use crate::settings::logic::lines::as_items;
use crate::settings::logic::show::{Runs, Setting, Short, Shown};

/// Where the settings and the rules are shown to the user.
#[derive(Clone, Copy, PartialEq)]
enum For {
    Chat,
    /// With bold headings, or without.
    Terminal(bool),
}

/// A line for the user: a setting, its value in words, and where that is from.
type Row = [String; 3];

fn length(text: &str) -> usize {
    text.chars().count()
}

/// The text in lines of at most `max` characters. A word that is longer is only broken with `hard`.
fn fold(text: &str, max: usize, hard: bool) -> Vec<String> {
    let (mut lines, mut line) = (Vec::new(), String::new());
    // Several spaces are as one, but one at the start or the end stays.
    let mut words: Vec<&str> = text.split(' ').collect();
    let count = words.len();
    let mut at = 0;
    words.retain(|word| {
        at += 1;
        !word.is_empty() || at == 1 || at == count
    });
    for mut word in words {
        if !line.is_empty() && length(&line) + 1 + length(word) > max {
            lines.push(std::mem::take(&mut line));
        }
        while let Some((end, _)) = word.char_indices().nth(max).filter(|_| hard) {
            lines.push(word[..end].to_owned());
            word = &word[end..];
        }
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(word);
    }
    if !line.is_empty() || lines.is_empty() {
        lines.push(line);
    }
    lines
}

/// A model and an effort in words, "" for neither.
fn together(model: &str, effort: &str) -> String {
    let some = |text: &'_ str| !text.is_empty() && text != "default";
    match (some(model), some(effort)) {
        (_, false) => model.to_owned(),
        (true, true) => format!("{model}, effort {effort}"),
        (false, true) => format!("default model, effort {effort}"),
    }
}

/// The settings in columns, within 80.
fn table(rows: &[Row]) -> Vec<String> {
    let pad = |text: &str, to: usize| format!("{text}{}", " ".repeat(to.saturating_sub(length(text))));
    let mut lines = Vec::new();
    for [name, value, from] in rows {
        let values = fold(value, 39, true);
        let mut froms = fold(from, 20, true);
        // Better broken before the "(" than in it.
        if let Some((whose, rest)) = from.split_once(" (").filter(|_| froms.len() > 1) {
            froms = fold(&format!("({rest}"), 20, true);
            froms.insert(0, whose.to_owned());
        }
        for i in 0..values.len().max(froms.len()) {
            let part = |parts: &[String]| parts.get(i).cloned().unwrap_or_default();
            let name = if i == 0 { name } else { "" };
            let line = pad(name, 19) + &pad(&part(&values), 41) + &part(&froms);
            lines.push(line.trim_end_matches(' ').to_owned());
        }
    }
    lines
}

/// All of it: each setting in force, the user's rules and "Next up".
pub fn for_agent(shown: &Shown) -> String {
    let whose = if shown.for_all { "all your projects" } else { &shown.project };
    let mut text = format!("Settings of {whose}\n\n| Setting | In force | From | Default |\n|---|---|---|---|");
    for Setting { key, value, whose, others, wrong, passed } in &shown.settings {
        let from = match (whose, others) {
            (Whose::Project, Some(others)) => format!("**this project** (all others: {others})"),
            (Whose::Project, None) => "**this project**".to_owned(),
            (Whose::All, _) => "all projects".to_owned(),
            (Whose::Default, _) => "default".to_owned(),
        };
        let is = |value: &str| if value.is_empty() { "not set".to_owned() } else { value.to_owned() };
        let mut now = is(value);
        if *wrong {
            now += &format!(" (wrong: it can be {})", key.values());
        }
        if !passed.is_empty() {
            now += &format!(" ({})", passed.join(","));
        }
        text += &format!("\n| {} | {now} | {from} | {} |", key.name(), is(key.default()));
    }
    if let Some(file) = &shown.merge_for_all {
        text += &format!("\n\nMerge in {file} does nothing: who merges is set in each project.");
    }
    for (title, lines) in [
        ("More about the settings of this project", &shown.more),
        ("More about the settings for all projects", &shown.more_for_all),
        ("Rules for all projects", &shown.rules_for_all),
        ("Rules for this project", &shown.rules),
        ("Next up", &shown.next),
    ] {
        if !lines.is_empty() {
            text += &format!("\n\n{title}:\n\n{}", lines.join("\n"));
        }
    }
    text += "\n\nFiles:";
    for name in &shown.files {
        text += &format!("\n- {name}");
    }
    text
}

/// What decides about reviews and merges, in one line, for a coordinator at the moment it decides. Short, as it reads this
/// each time. The rules can have an exception, so before a merge it gets all of them too.
pub fn in_short(Short { review, merge, prs, rules }: &Short, with_rules: bool) -> String {
    let merge = match merge.as_str() {
        "me" => "me: the coordinator merges, without waiting for the user",
        _ => "you: the user merges, or says that it can be",
    };
    let nobody = if review == "none" { " (no agent reviews)" } else { "" };
    let line = format!("in force now: Review {review}{nobody} · Merge {merge} · PRs {prs}");
    match rules.len() {
        0 => line,
        _ if with_rules => format!("{line}\nand the user's rules, where one can make an exception:\n{}", rules.join("\n")),
        count => format!("{line} · and {count} of the user's rules: settings.sh show"),
    }
}

fn from(whose: Whose, others: Option<String>) -> String {
    match (whose, others) {
        (Whose::Project, Some(others)) => format!("this project (others: {others})"),
        (Whose::Project, None) => "this project".to_owned(),
        (Whose::All, _) => "all projects".to_owned(),
        (Whose::Default, _) => "default".to_owned(),
    }
}

/// The line of a role: its model and its effort in one, as each is short.
fn role_row(Runs { tool, model, effort, whose, others }: &Runs) -> Row {
    let part = |setting: &Setting| if setting.wrong { setting.key.in_words(&setting.value) } else { setting.value.clone() };
    let mut words = together(&part(model), &part(effort));
    if !model.wrong && !effort.wrong {
        let no_effort = ["", "default"].contains(&effort.value.as_str());
        match model.value.as_str() {
            "" if no_effort => words = format!("not set: {tool}'s own default"),
            "default" if no_effort => words = format!("default: {tool}'s own"),
            "auto" if effort.value.is_empty() => words = "auto: picked for each topic".to_owned(),
            "auto" => words = format!("auto: picked for each topic, effort {}", effort.value),
            _ if no_effort => words += ", at its default effort",
            _ => {}
        }
    }
    if let Some(passed) = model.passed.first().or(effort.passed.first()) {
        words += &format!(". {passed}");
    }
    let others = others.as_ref().map(|(model, effort)| together(model, effort));
    [model.key.name().to_owned(), words, from(*whose, others)]
}

/// For the user, a line per setting.
fn rows(shown: &Shown) -> Vec<Row> {
    let mut rows = Vec::new();
    for Setting { key, value, whose, others, .. } in &shown.settings {
        if key.role().is_some() {
            rows.extend(shown.runs.iter().find(|runs| runs.model.key == *key).map(role_row));
            continue;
        }
        let label = key.label().to_owned();
        rows.push(if shown.for_all && *key == Key::Merge {
            [label, "set in each project".to_owned(), "each project".to_owned()]
        } else {
            [label, key.in_words(value), from(*whose, others.as_ref().map(|others| key.said(others).to_owned()))]
        });
    }
    rows.into_iter().map(|row| row.map(|text| text.replace('\t', " "))).collect()
}

/// The settings and the rules, and how to change them.
fn for_people(shown: &Shown, to: For) -> String {
    let heading = |text: &str| match to {
        For::Chat => format!("**{text}**"),
        For::Terminal(true) => format!("\x1b[1m{text}\x1b[0m"),
        For::Terminal(false) => text.to_owned(),
    };
    let whose = if shown.for_all { "all your projects" } else { &shown.project };
    let mut lines = vec![heading(&format!("Settings of {whose}")), String::new()];
    let rows = rows(shown);
    if to == For::Chat {
        // The user may be on the phone: a narrow table.
        lines.extend(["| Setting | Value | From |", "|---|---|---|"].map(str::to_owned));
        for row in rows {
            let [name, value, from] = row.map(|text| text.replace('|', "\\|"));
            let from = match from.strip_prefix("this project") {
                Some(rest) => format!("**this project**{rest}"),
                None => from,
            };
            lines.push(format!("| {name} | {value} | {from} |"));
        }
    } else {
        let titles = ["Setting", "Value", "From"].map(str::to_owned);
        lines.extend(table(&[titles]).iter().map(|line| heading(line)));
        lines.extend(table(&rows));
    }
    if shown.merge_for_all.is_some() {
        lines.push("\nMerge for all projects does nothing: who merges is set in each project.".to_owned());
    }
    for (title, rules) in [
        ("More about these settings", &[&shown.more[..], &shown.more_for_all].concat()),
        ("Rules for all projects", &shown.rules_for_all),
        ("Rules for this project", &shown.rules),
    ] {
        let items = as_items(rules);
        if items.is_empty() {
            continue;
        }
        lines.extend([String::new(), heading(title), String::new()]);
        for item in items {
            if to == For::Chat {
                // Cut to about two lines on a phone.
                let parts = fold(&item, 110, false);
                lines.push(format!("{}{}", parts[0], if parts.len() > 1 { " …" } else { "" }));
            } else {
                let parts = fold(&item[2..], 78, false);
                lines.extend(parts.iter().enumerate().map(|(i, part)| format!("{}{part}", if i == 0 { "- " } else { "  " })));
            }
        }
    }
    lines.push(match to {
        For::Chat => "\nTo change something, say what you want changed, such as \"review more thoroughly\", and add \"in this project\" if it is only for this one.",
        For::Terminal(_) => "\nTo change them: heel settings in a terminal, or say in Claude what to change.",
    }.to_owned());
    lines.join("\n")
}

pub fn for_chat(shown: &Shown) -> String {
    for_people(shown, For::Chat)
}

pub fn for_terminal(shown: &Shown, bold: bool) -> String {
    for_people(shown, For::Terminal(bold))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::logic::catalog::Role;

    fn setting(key: Key, value: &str, whose: Whose) -> Setting {
        Setting { key, value: value.to_owned(), whose, others: None, wrong: false, passed: Vec::new() }
    }

    #[test]
    fn made_up_settings_are_told_to_a_chat_and_a_terminal() {
        let (model, effort) = (Key::Model(Role::Lead), Key::Effort(Role::Lead));
        let shown = Shown {
            project: "shop".to_owned(),
            settings: vec![
                Setting { others: Some("skim".to_owned()), ..setting(Key::Review, "none", Whose::Project) },
                setting(Key::Merge, "you", Whose::Default),
                setting(model, "opus", Whose::All),
                setting(effort, "default", Whose::Default),
            ],
            runs: vec![Runs {
                tool: "Claude Code".to_owned(),
                model: setting(model, "opus", Whose::All),
                effort: setting(effort, "default", Whose::Default),
                whose: Whose::All,
                others: None,
            }],
            rules: vec!["- Write tests".to_owned()],
            ..Shown::default()
        };
        let chat = "\
**Settings of shop**

| Setting | Value | From |
|---|---|---|
| Review | none: you review it yourself | **this project** (others: skim) |
| Merge | you: you merge | default |
| Lead model | opus, at its default effort | all projects |

**Rules for this project**

- Write tests

To change something";
        let told = for_chat(&shown);
        assert_eq!(told.split_once(", say what").map(|(before, _)| before), Some(chat));
        let terminal = "\
\x1b[1mSettings of shop\x1b[0m

\x1b[1mSetting            Value                                    From\x1b[0m
Review             none: you review it yourself             this project
                                                            (others: skim)
Merge              you: you merge                           default
Lead model         opus, at its default effort              all projects

\x1b[1mRules for this project\x1b[0m

- Write tests

To change them";
        let told = for_terminal(&shown, true);
        assert_eq!(told.split_once(": heel settings").map(|(before, _)| before), Some(terminal));
        let short = |review: &str, rules: &[&str]| Short {
            review: review.to_owned(),
            merge: "me".to_owned(),
            prs: "single".to_owned(),
            rules: rules.iter().map(|&rule| rule.to_owned()).collect(),
        };
        let line = "in force now: Review none (no agent reviews) · Merge me: the coordinator merges, without waiting for the user · PRs single";
        assert_eq!(in_short(&short("none", &[]), true), line);
        assert!(in_short(&short("none", &["- One"]), false).ends_with(" · and 1 of the user's rules: settings.sh show"));
        assert!(in_short(&short("none", &["- One"]), true).ends_with("an exception:\n- One"));
    }
}
