//! What a release says, from the titles of what was merged.

use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Added,
    Fixed,
    Other,
}

/// One pull request, or a commit that went straight to main.
#[derive(Debug, PartialEq, Eq)]
pub struct Merged {
    pub kind: Kind,
    pub is_breaking: bool,
    pub title: String,
    /// `#12`, or the first characters of a commit.
    pub at: String,
}

impl Merged {
    /// Of a commit as git tells it: its name, its parents, its first line and the rest, with \x1f between them. None for one that is
    /// only a part of a pull request, as `main` has the commits of main itself.
    pub fn of(commit: &str, main: &[&str]) -> Option<Self> {
        let [hash, parents, subject, body] = commit.splitn(4, '\x1f').collect::<Vec<_>>()[..] else { return None };
        let (title, at) = if let Some((number, branch)) = merge(subject) {
            // The branch, if the merge doesn't have the title.
            let title = body.lines().find(|line| !line.replace(' ', "").is_empty()).unwrap_or(branch);
            (title, format!("#{number}"))
        } else if parents.contains(' ') || !main.contains(&hash) {
            return None;
        } else if let Some((title, number)) = squashed(subject) {
            (title, format!("#{number}"))
        } else {
            (subject, crate::run::short(hash).to_owned()) // straight to main
        };
        let title = harmless(title);
        let (kind, is_breaking, title) = typed(&title).unwrap_or((Kind::Other, false, &title));
        Some(Merged { kind, is_breaking, title: with_capital(title), at })
    }
}

/// `Merge pull request #12 from someone/feat/x`: its number and branch.
fn merge(subject: &str) -> Option<(&str, &str)> {
    let (number, from) = subject.strip_prefix("Merge pull request #")?.split_once(" from ")?;
    let (owner, branch) = from.split_once('/')?;
    (is_number(number) && !owner.is_empty() && !branch.is_empty()).then_some((number, branch))
}

/// `A title (#12)`
fn squashed(subject: &str) -> Option<(&str, &str)> {
    let (title, number) = subject.strip_suffix(')')?.rsplit_once(" (#")?;
    (is_number(number) && !title.is_empty()).then_some((title, number))
}

fn is_number(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|one| one.is_ascii_digit())
}

/// `feat(panes)!: a title`: what it is, whether it breaks something, and the title.
fn typed(title: &str) -> Option<(Kind, bool, &str)> {
    let name = title.find(|one: char| !one.is_ascii_lowercase()).filter(|end| *end > 0)?;
    let (kind, mut rest) = title.split_at(name);
    if let Some(inside) = rest.strip_prefix('(') {
        rest = inside.split_once(')')?.1;
    }
    let is_breaking = rest.starts_with('!');
    let title = rest.strip_prefix('!').unwrap_or(rest).strip_prefix(':')?.trim_start_matches(' ');
    let kind = match kind {
        "feat" => Kind::Added,
        "fix" => Kind::Fixed,
        _ => Kind::Other,
    };
    (!title.is_empty()).then_some((kind, is_breaking, title))
}

/// A title, shown as it was written. GitHub would notify the person of an @name, so an invisible character comes after the @, and would
/// take <name> for HTML, and leave it out. In `code` it does neither, and would show what is added, so that stays as it is, unless its
/// backticks are doubled or escaped: then it isn't sure what is code.
pub fn harmless(title: &str) -> String {
    let is_sure = !title.contains("``") && !title.contains("\\`");
    let parts: Vec<&str> = title.split('`').collect();
    let parts = parts.iter().enumerate().map(|(n, part)| {
        // Every second part is code, but not after a last backtick without a partner.
        let is_code = is_sure && n % 2 == 1 && n + 1 < parts.len();
        if is_code {
            (*part).to_owned()
        } else {
            part.replace('@', "@&#8203;").replace('<', "\\<")
        }
    });
    parts.collect::<Vec<_>>().join("`")
}

/// With a capital, unless it starts with a name such as start-lead.sh or heel-watch.
pub fn with_capital(title: &str) -> String {
    let first = title.split(' ').next().unwrap_or_default();
    let word = first.strip_suffix([',', ':']).unwrap_or(first);
    let is_word = word.split('-').all(|part| !part.is_empty() && part.bytes().all(|one| one.is_ascii_lowercase()));
    let is_a_name = ["heel-", "coord-", "herdr-", "gh-"].iter().any(|name| word.starts_with(name));
    if is_word && !is_a_name {
        format!("{}{}", title[..1].to_uppercase(), &title[1..])
    } else {
        title.to_owned()
    }
}

/// What the text of the release says, without the end of its last line.
pub struct Notes<'a> {
    pub tag: &'a str,
    pub last: Option<&'a str>,
    /// What release/<tag>.md says.
    pub about: Option<&'a str>,
    pub merged: &'a [Merged],
    /// What Heel's program of that version is named after.
    pub program: &'a str,
    pub repo: &'a str,
}

const FIRST: &str = "The first version of Heel. You talk to one coordinator per project, also from your phone. It gives each topic a lead in its \
own git worktree, checks what they finish, and brings you only what needs you. All of them run in [herdr](https://herdr.dev/tui/).";

impl Notes<'_> {
    /// Each kind that there is, one after the other.
    fn changes(&self) -> String {
        let mut all = String::new();
        for (kind, name) in [(Kind::Added, "Added"), (Kind::Fixed, "Fixed"), (Kind::Other, "Other")] {
            let its: Vec<String> = self.merged.iter().filter(|one| one.kind == kind).map(|one| self.line(one)).collect();
            if !its.is_empty() {
                all += &format!("## {name}\n\n{}\n\n", its.join("\n"));
            }
        }
        all
    }

    fn line(&self, one: &Merged) -> String {
        // Before the first release there was nothing to break.
        let breaking = if one.is_breaking && self.last.is_some() { "**Breaking:** " } else { "" };
        format!("- {breaking}{} ({})", one.title, one.at)
    }

    fn get_it(&self) -> String {
        let Notes { tag, program, repo, .. } = self;
        format!(
            "## Get it\n\n\
             To update, in a terminal: `heel update`. New here? See [how to install it]({repo}/blob/{tag}/README.md#install).\n\n\
             Heel's program comes by itself. This version's is [panes-{program}]({repo}/releases/tag/panes-{program}).\n\n"
        )
    }

    fn all(&self) -> String {
        let Notes { tag, repo, .. } = self;
        match self.last {
            Some(last) => format!("Every change: [{last} to {tag}]({repo}/compare/{last}...{tag})"),
            None => format!("Every change: [the commits up to {tag}]({repo}/commits/{tag})"),
        }
    }
}

impl fmt::Display for Notes<'_> {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let (changes, get_it, all) = (self.changes(), self.get_it(), self.all());
        if let Some(about) = self.about {
            // Whoever wants the list can open it.
            let list = format!("<details>\n<summary>All changes, by pull request</summary>\n\n{changes}</details>");
            return write!(f, "{}\n\n{get_it}{all}\n\n{list}", about.trim_matches('\n'));
        }
        if self.last.is_none() {
            let (tag, repo) = (self.tag, self.repo);
            write!(
                f,
                "{FIRST}\n\nBelow is everything since the project began, newest first. Some of it was renamed or replaced later on: the \
                 [README]({repo}/blob/{tag}/README.md) says how it works now.\n\n"
            )?;
        }
        write!(f, "{changes}{get_it}{all}")
    }
}
