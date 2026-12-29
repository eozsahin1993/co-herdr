//! What `settings.sh show` and `line` print: for an agent, for the user in a chat, and for a terminal.

use crate::settings::agents::Agents;
use crate::settings::catalog::{Key, Role, KEYS};
use crate::settings::files::{path, In, Result};
use crate::settings::lines::as_items;
use crate::settings::{Settings, Whose};

/// Where the settings and the rules are shown to the user.
#[derive(Clone, Copy, PartialEq)]
enum For {
    Chat,
    Terminal,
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

impl Settings {
    /// All of it: each setting in force, the user's rules and "Next up".
    pub fn shown(&self) -> Result<String> {
        let files = &self.files;
        let whose = if self.is_shared { "all your projects" } else { &files.project };
        let shared = files.said(In::Shared)?;
        let mut text = format!("Settings of {whose}\n\n| Setting | In force | From | Default |\n|---|---|---|---|");
        for key in KEYS {
            let (value, whose) = self.in_force(key)?;
            if key == Key::Agent && whose == Whose::Default {
                continue; // there is only one so far
            }
            let others = if key == Key::Merge { "" } else { shared.value(key) };
            let from = match whose {
                Whose::Project if !others.is_empty() && others != value => {
                    format!("**this project** (all others: {others})")
                }
                Whose::Project => "**this project**".to_owned(),
                Whose::All => "all projects".to_owned(),
                Whose::Default => "default".to_owned(),
            };
            let is = |value: &str| if value.is_empty() { "not set".to_owned() } else { value.to_owned() };
            let mut shown = is(&value);
            if !value.is_empty() && !key.allows(&value) {
                shown += &format!(" (wrong: it can be {})", key.values());
            }
            let passed = self.passed_over(key)?;
            if !passed.is_empty() {
                shown += &format!(" ({})", passed.join(","));
            }
            text += &format!("\n| {} | {shown} | {from} | {} |", key.name(), is(key.default()));
        }
        if !shared.value(Key::Merge).is_empty() {
            text += &format!("\n\nMerge in {} does nothing: who merges is set in each project.", files.shared);
        }
        for (title, lines) in [
            ("More about the settings of this project", files.said(In::Own)?.more()),
            ("More about the settings for all projects", shared.more()),
            ("Rules for all projects", shared.rules(true)),
            ("Rules for this project", files.said(In::Notes)?.rules(false)),
            ("Next up", files.said(In::Notes)?.next()),
        ] {
            if !lines.is_empty() {
                text += &format!("\n\n{title}:\n\n{}", lines.join("\n"));
            }
        }
        text += "\n\nFiles:";
        for name in [&files.shared, &files.own, &files.notes].into_iter().filter(|name| path(name).exists()) {
            text += &format!("\n- {name}");
        }
        Ok(text)
    }

    /// What decides about reviews and merges, in one line, for a coordinator at the moment it decides. Short, as it reads this
    /// each time. The rules can have an exception, so before a merge it gets all of them too.
    pub fn in_short(&self, with_rules: bool) -> Result<String> {
        let files = &self.files;
        let review = self.in_force(Key::Review)?.0;
        let merge = match self.in_force(Key::Merge)?.0.as_str() {
            "me" => "me: the coordinator merges, without waiting for the user",
            _ => "you: the user merges, or says that it can be",
        };
        let prs = self.in_force(Key::PRs)?.0;
        let nobody = if review == "none" { " (no agent reviews)" } else { "" };
        let line = format!("in force now: Review {review}{nobody} · Merge {merge} · PRs {prs}");
        let (shared, own, notes) = (files.said(In::Shared)?, files.said(In::Own)?, files.said(In::Notes)?);
        let rules = as_items(&[own.more(), shared.more(), notes.rules(false), shared.rules(true)].concat());
        Ok(match rules.len() {
            0 => line,
            _ if with_rules => {
                format!("{line}\nand the user's rules, where one can make an exception:\n{}", rules.join("\n"))
            }
            count => format!("{line} · and {count} of the user's rules: settings.sh show"),
        })
    }

    /// The line of a role: its model and its effort in one, as each is short.
    fn role_row(&self, role: Role) -> Result<Row> {
        let on = self.runs_on(role)?;
        let tool = Agents::tool(&on);
        let mut from = Whose::Default;
        let mut wrong = false;
        let mut part = |key: Key| -> Result<String> {
            let (value, whose) = self.in_force(key)?;
            if whose == Whose::Project || from == Whose::Default {
                from = whose;
            }
            let is_wrong = !value.is_empty() && !key.allows(&value);
            wrong |= is_wrong;
            Ok(if is_wrong { key.in_words(&value) } else { value })
        };
        let (model, effort) = (part(Key::Model(role))?, part(Key::Effort(role))?);
        let mut words = together(&model, &effort);
        let whose = match from {
            Whose::Project => {
                let others = [Key::Model(role), Key::Effort(role)].map(|key| self.counts(In::Shared, key));
                let [model, effort] = others;
                let others = together(&model?, &effort?);
                let differs = !others.is_empty() && others != words;
                format!("this project{}", if differs { format!(" (others: {others})") } else { String::new() })
            }
            Whose::All => "all projects".to_owned(),
            Whose::Default => "default".to_owned(),
        };
        if !wrong {
            let no_effort = ["", "default"].contains(&effort.as_str());
            match model.as_str() {
                "" if no_effort => words = format!("not set: {tool}'s own default"),
                "default" if no_effort => words = format!("default: {tool}'s own"),
                "auto" if effort.is_empty() => words = "auto: picked for each topic".to_owned(),
                "auto" => words = format!("auto: picked for each topic, effort {effort}"),
                _ if no_effort => words += ", at its default effort",
                _ => {}
            }
        }
        let passed = [self.passed_over(Key::Model(role))?, self.passed_over(Key::Effort(role))?].concat();
        if let Some(passed) = passed.first() {
            words += &format!(". {passed}");
        }
        Ok([Key::Model(role).name().to_owned(), words, whose])
    }

    /// For the user, a line per setting.
    fn rows(&self) -> Result<Vec<Row>> {
        let mut rows = Vec::new();
        for key in KEYS {
            if let Some(role) = key.role() {
                if key == Key::Model(role) {
                    rows.push(self.role_row(role)?);
                }
                continue;
            }
            let (value, whose) = self.in_force(key)?;
            if key == Key::Agent && whose == Whose::Default {
                continue;
            }
            let label = key.label().to_owned();
            if self.is_shared && key == Key::Merge {
                rows.push([label, "set in each project".to_owned(), "each project".to_owned()]);
                continue;
            }
            let others = if key == Key::Merge { "" } else { self.files.said(In::Shared)?.value(key) };
            let from = match whose {
                Whose::Project if !others.is_empty() && others != value => {
                    format!("this project (others: {})", key.said(others))
                }
                Whose::Project => "this project".to_owned(),
                Whose::All => "all projects".to_owned(),
                Whose::Default => "default".to_owned(),
            };
            rows.push([label, key.in_words(&value), from]);
        }
        Ok(rows.into_iter().map(|row| row.map(|text| text.replace('\t', " "))).collect())
    }

    /// The settings and the rules, and how to change them.
    fn for_people(&self, to: For) -> Result<String> {
        let heading = |text: &str| match to {
            For::Chat => format!("**{text}**"),
            For::Terminal if self.bold => format!("\x1b[1m{text}\x1b[0m"),
            For::Terminal => text.to_owned(),
        };
        let whose = if self.is_shared { "all your projects" } else { &self.files.project };
        let mut lines = vec![heading(&format!("Settings of {whose}")), String::new()];
        let rows = self.rows()?;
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
        let (shared, own, notes) = (self.files.said(In::Shared)?, self.files.said(In::Own)?, self.files.said(In::Notes)?);
        if !shared.value(Key::Merge).is_empty() {
            lines.push("\nMerge for all projects does nothing: who merges is set in each project.".to_owned());
        }
        for (title, rules) in [
            ("More about these settings", [own.more(), shared.more()].concat()),
            ("Rules for all projects", shared.rules(true)),
            ("Rules for this project", notes.rules(false)),
        ] {
            let items = as_items(&rules);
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
            For::Terminal => "\nTo change them: heel settings in a terminal, or say in Claude what to change.",
        }.to_owned());
        Ok(lines.join("\n"))
    }

    pub fn for_chat(&self) -> Result<String> {
        self.for_people(For::Chat)
    }

    pub fn for_terminal(&self) -> Result<String> {
        self.for_people(For::Terminal)
    }
}
