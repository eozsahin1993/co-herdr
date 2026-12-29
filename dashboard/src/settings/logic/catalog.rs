//! The settings there are: what each can be, what counts without a line of its own, and the words for it. To add one,
//! give it a name in `Key` and follow the compiler: the table, the chat and the commands of settings.sh go by this.

/// As in agents/load.sh: what leads and workers run on unless the setting `Agent` says otherwise, and what coordinators do.
pub const DEFAULT: &str = "claude";
pub const COORDINATOR: &str = "claude";

/// The tool of an agent, by the name that the user knows.
pub fn tool(kind: &str) -> &str {
    if kind == "claude" {
        "Claude Code"
    } else {
        kind
    }
}

/// Who has a model and an effort.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Coordinator,
    Lead,
    Worker,
}

pub const ROLES: [Role; 3] = [Role::Coordinator, Role::Lead, Role::Worker];

impl Role {
    pub fn name(self) -> &'static str {
        match self {
            Role::Coordinator => "Coordinator",
            Role::Lead => "Lead",
            Role::Worker => "Worker",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Review,
    Merge,
    PRs,
    Permissions,
    Workers,
    Model(Role),
    Effort(Role),
    CompactAt,
    Resume,
    Animations,
    MessageColor,
    Agent,
}

/// All of them, in the order they are shown in.
pub const KEYS: [Key; 16] = [
    Key::Review,
    Key::Merge,
    Key::PRs,
    Key::Permissions,
    Key::Workers,
    Key::Model(Role::Coordinator),
    Key::Effort(Role::Coordinator),
    Key::Model(Role::Lead),
    Key::Effort(Role::Lead),
    Key::Model(Role::Worker),
    Key::Effort(Role::Worker),
    Key::CompactAt,
    Key::Resume,
    Key::Animations,
    Key::MessageColor,
    Key::Agent,
];

/// What a value can be.
enum Can {
    OneOf(&'static [&'static str]),
    /// That word, or a number from 1 on.
    Count(&'static str),
    /// That word, or a number of tokens, as 150000 or 150k.
    Tokens(&'static str),
    /// A name that isn't ours, such as a model. What there is changes with the tool, which is asked.
    Word,
    /// Any one word.
    Any,
}

/// Whether it can be the name of a model or an effort: one that starts with - would be an option to the tool. Any space is
/// none of a word, also one that doesn't look like it, as a no-break space in what was copied from a web page.
pub fn is_word(text: &str) -> bool {
    text.starts_with(|first: char| first.is_ascii_alphanumeric()) && !text.contains(char::is_whitespace)
}

fn is_number(text: &str) -> bool {
    text.starts_with(|first: char| ('1'..='9').contains(&first)) && text.bytes().all(|digit| digit.is_ascii_digit())
}

impl Key {
    /// As the files have it.
    pub fn name(self) -> &'static str {
        match self {
            Key::Review => "Review",
            Key::Merge => "Merge",
            Key::PRs => "PRs",
            Key::Permissions => "Permissions",
            Key::Workers => "Workers",
            Key::Model(Role::Coordinator) => "Coordinator model",
            Key::Model(Role::Lead) => "Lead model",
            Key::Model(Role::Worker) => "Worker model",
            Key::Effort(Role::Coordinator) => "Coordinator effort",
            Key::Effort(Role::Lead) => "Lead effort",
            Key::Effort(Role::Worker) => "Worker effort",
            Key::CompactAt => "Compact at",
            Key::Resume => "Resume",
            Key::Animations => "Animations",
            Key::MessageColor => "Message color",
            Key::Agent => "Agent",
        }
    }

    pub fn named(name: &str) -> Option<Key> {
        KEYS.into_iter().find(|key| key.name() == name)
    }

    /// Whose model or effort it is.
    pub fn role(self) -> Option<Role> {
        match self {
            Key::Model(role) | Key::Effort(role) => Some(role),
            _ => None,
        }
    }

    /// What it is without a line of its own. "" if nothing is.
    pub fn default(self) -> &'static str {
        match self {
            Key::Review => "skim",
            Key::Merge => "you",
            Key::PRs => "single",
            Key::Permissions => "auto",
            Key::Workers => "none",
            Key::Resume | Key::Animations => "on",
            Key::MessageColor => "off",
            Key::Model(_) | Key::Effort(_) | Key::CompactAt | Key::Agent => "",
        }
    }

    fn can(self) -> Can {
        match self {
            Key::Review => Can::OneOf(&["none", "skim", "thorough"]),
            Key::Merge => Can::OneOf(&["you", "me"]),
            Key::PRs => Can::OneOf(&["single", "stacked"]),
            Key::Permissions => Can::OneOf(&["auto", "manual", "acceptEdits"]),
            Key::Workers => Can::Count("none"),
            Key::Model(_) | Key::Effort(_) => Can::Word,
            Key::CompactAt => Can::Tokens("default"),
            Key::Resume | Key::Animations => Can::OneOf(&["on", "off"]),
            Key::MessageColor => Can::OneOf(&["off", "theme"]),
            Key::Agent => Can::Any,
        }
    }

    /// What it can be, in words.
    pub fn values(self) -> String {
        match self {
            Key::Merge => "you or the coordinator",
            Key::Workers => "no limit or a number, 1 or more",
            Key::Model(Role::Coordinator) => "a model and, after it, an effort: such as opus xhigh",
            Key::Model(_) => "auto, or a model and, after it, an effort: such as opus xhigh",
            Key::Effort(_) => "an effort of its agent, such as high",
            Key::CompactAt => "a number of tokens, such as 200k",
            Key::Agent => "a kind of agent, such as claude",
            Key::Review | Key::PRs | Key::Permissions | Key::Resume | Key::Animations | Key::MessageColor => {
                return self.choices().join(", ");
            }
        }
        .to_owned()
    }

    pub fn allows(self, value: &str) -> bool {
        match self.can() {
            Can::OneOf(values) => values.contains(&value),
            Can::Count(word) => value == word || is_number(value),
            Can::Tokens(word) => {
                let number = value.strip_suffix(['k', 'K']).unwrap_or(value);
                value == word || (is_number(number) && number.len() <= 9)
            }
            // Nobody is there to pick the coordinator's own.
            Can::Word => is_word(value) && !(self == Key::Model(Role::Coordinator) && value == "auto"),
            Can::Any => !value.is_empty() && !value.contains(char::is_whitespace),
        }
    }

    /// What a file's value counts as. Until January 2027 Message color had eight fixed colors too.
    pub fn counts_as(self, value: &str) -> &str {
        match (self, value.strip_suffix("-light").unwrap_or(value)) {
            (Key::MessageColor, "blue" | "teal" | "purple" | "amber") => "theme",
            _ => value,
        }
    }

    /// The values that the table offers. For a role, its tool says more.
    pub fn choices(self) -> Vec<&'static str> {
        match self {
            Key::Workers => vec!["none", "1", "2", "3", "4", "5", "6", "7", "8"],
            Key::CompactAt => vec!["default", "100k", "150k", "200k", "300k", "500k"],
            Key::Model(Role::Lead | Role::Worker) => vec!["default", "auto"],
            Key::Model(Role::Coordinator) | Key::Effort(_) => vec!["default"],
            _ => match self.can() {
                Can::OneOf(values) => values.to_vec(),
                _ => Vec::new(),
            },
        }
    }

    /// What else can be typed in the table, and the help for that.
    pub fn typed(self, tool: &str) -> Option<(&'static str, String)> {
        match self {
            Key::Workers => Some(("a number", "Type how many may be busy at once.".to_owned())),
            Key::CompactAt => Some(("a size", "Type a size in tokens, 100k or more.".to_owned())),
            Key::Model(_) => Some((
                "a model",
                format!("Type a model that isn't in the list, by the name {tool} knows it by. An effort can follow: opus xhigh."),
            )),
            _ => None,
        }
    }

    // The user knows two things by another name than the files have, and both work here: `Workers` is "Busy at once", as it
    // counts leads too, and `Merge: me` is "the coordinator", as in a table that the user changes "me" would be the user.

    pub fn label(self) -> &'static str {
        if self == Key::Workers {
            "Busy at once"
        } else {
            self.name()
        }
    }

    pub fn said(self, value: &str) -> &str {
        match (self, value) {
            (Key::Merge, "me") => "the coordinator",
            (Key::Workers, "none") => "no limit",
            _ => value,
        }
    }

    /// The other way round: a value as the user says it, or as the files have it.
    pub fn meant(self, value: &str) -> &str {
        match (self, value) {
            (Key::Merge, "the coordinator" | "coordinator") => "me",
            (Key::Workers, "no limit") => "none",
            _ => value,
        }
    }

    /// What that value means, for the user, with the value first where it's one to say.
    pub fn in_words(self, value: &str) -> String {
        if !value.is_empty() && !self.allows(value) {
            return format!("{value}: wrong, it can be {}", self.values());
        }
        match (self, value) {
            (Key::Review, "skim") => "skim: a quick look for major problems",
            (Key::Review, "thorough") => "thorough: a full code review",
            (Key::Review, "none") => "none: you review it yourself",
            (Key::Merge, "you") => "you: you merge",
            (Key::Merge, "me") => "the coordinator: it merges by itself",
            (Key::PRs, "single") => "single: one per task",
            (Key::PRs, "stacked") => "stacked: small ones that build on each other",
            (Key::Workers, "none") => "no limit: on leads and workers",
            (Key::Workers, _) => return format!("{value}: leads and workers together"),
            (Key::Permissions, "auto") => "auto: only risky steps are checked",
            (Key::Permissions, "manual") => "manual: you approve each step",
            (Key::Permissions, "acceptEdits") => "acceptEdits: edits run, commands ask",
            (Key::CompactAt, "" | "default") => "not set: your own /autocompact decides",
            (Key::CompactAt, _) => return format!("{value}: its chat is summarized near {value} tokens"),
            (Key::Resume, "on") => "on: all come back when herdr restarts",
            (Key::Resume, "off") => "off: after a restart, heel resume by hand",
            (Key::Animations, "on") => "on: the report and usage move",
            (Key::Animations, "off") => "off: the report and usage stand still",
            (Key::MessageColor, "off") => "off: your messages have no color",
            (Key::MessageColor, "theme") => "theme: a tint that fits herdr's theme",
            _ => value,
        }
        .to_owned()
    }

    /// What the setting does, and that value of it, for who never read the docs. Without words for the value, they are for
    /// any. One line in a pane of 110 columns: 107 characters.
    pub fn help(self, value: &str, tool: &str) -> String {
        let does = match self {
            Key::Review => "How agents check a topic before you see it.",
            Key::Merge => "Who merges a pull request.",
            Key::PRs => "How a topic becomes pull requests.",
            Key::Permissions => "What agents may do without asking.",
            Key::Workers => {
                "How many leads and workers may be busy at once. The rest wait. Fewer save tokens, more get done sooner."
            }
            Key::CompactAt => {
                "How long the coordinator's chat gets, in tokens, before it's summarized. default: your own /autocompact."
            }
            Key::Resume => "What your sessions do when herdr has restarted.",
            Key::Animations => "Whether the report and usage panes move.",
            Key::MessageColor => "The background of your own messages in Claude's chat.",
            Key::Model(Role::Coordinator) => "The model of the coordinator, the one you talk to.",
            Key::Model(Role::Lead) => "The model of leads. Each has one topic, and does the work.",
            Key::Model(Role::Worker) => "The model of workers, who help a lead with parts of its topic.",
            Key::Effort(Role::Coordinator) => "How long the coordinator thinks. More costs more tokens.",
            Key::Effort(Role::Lead) => "How long leads think. More costs more tokens.",
            Key::Effort(Role::Worker) => "How long workers think. More costs more tokens.",
            Key::Agent => "",
        };
        let means = match (self, value) {
            (Key::Review, "none") => " none: they don't, so you review it yourself.",
            (Key::Review, "skim") => " skim: a quick look, for major problems only.",
            (Key::Review, "thorough") => " thorough: a full code review, which costs more tokens.",
            (Key::Merge, "you") => " you: on GitHub, or by telling the coordinator to.",
            (Key::Merge, "me") => " the coordinator: it does by itself, once review and CI pass.",
            (Key::PRs, "single") => " single: one for each topic.",
            (Key::PRs, "stacked") => " stacked: several small ones, each built on the last.",
            (Key::Permissions, "auto") => " auto: ordinary steps run, and risky ones are checked.",
            (Key::Permissions, "manual") => " manual: nothing, you approve each step.",
            (Key::Permissions, "acceptEdits") => " acceptEdits: they change files, but ask before commands.",
            (Key::Resume, "on") => " on: they come back and go on.",
            (Key::Resume, "off") => " off: they wait for you, or for heel resume.",
            (Key::Animations, "on") => " on: what works has a spinner.",
            (Key::Animations, "off") => " off: they stand still, which costs the computer a little less.",
            (Key::MessageColor, "off") => " off: none.",
            (Key::MessageColor, "theme") => " theme: a tint that follows herdr's theme.",
            (Key::Model(_) | Key::Effort(_), "auto") => " auto: picked for each topic.",
            (Key::Model(_) | Key::Effort(_), _) => return format!("{does} default: whatever {tool} is set to."),
            _ => "",
        };
        format!("{does}{means}")
    }

    /// From when a change counts, and whether something has to be started again first.
    pub fn when(self) -> (&'static str, bool) {
        match self {
            Key::Review => ("Counts from the next review.", false),
            Key::Merge => ("Counts from the next pull request that is ready.", false),
            Key::PRs => ("Counts for topics started from now on.", false),
            Key::Workers => ("Counts from the next lead or worker.", false),
            Key::Permissions => {
                ("Counts for each session from its next start. The coordinator: close its Claude, then run heel resume.", true)
            }
            Key::Model(Role::Coordinator) | Key::Effort(Role::Coordinator) | Key::CompactAt => {
                ("Counts once the coordinator restarts: close its Claude, then run heel resume in a terminal.", true)
            }
            Key::Model(Role::Lead) | Key::Effort(Role::Lead) => ("Counts for leads started from now on.", false),
            Key::Model(Role::Worker) | Key::Effort(Role::Worker) => ("Counts for workers started from now on.", false),
            Key::Resume => ("Counts from the next restart of herdr.", false),
            Key::Animations => ("Counts within seconds.", false),
            Key::MessageColor => ("Counts for each session once it restarts.", true),
            Key::Agent => ("", false),
        }
    }
}

/// A setting's name as the user or the files have it.
pub fn meant(name: &str) -> &str {
    match name {
        "Busy at once" | "busy at once" => "Workers",
        _ => name,
    }
}

/// A model and an effort written together, such as "opus xhigh". The effort is "" without one. None if it's anything else.
pub fn split_words(text: &str) -> Option<(&str, &str)> {
    let (model, effort) = match text.split_once(' ') {
        Some((model, effort)) if is_word(effort) => (model, effort),
        Some(_) => return None,
        None => (text, ""),
    };
    is_word(model).then_some((model, effort))
}

/// Whether the user merges, as `Merge` says: that's the default.
pub fn user_merges(value: &str) -> bool {
    ["you", ""].contains(&value)
}

/// Whether agents review, as `Review` says.
pub fn agents_review(value: &str) -> bool {
    value != "none"
}

/// How many may be busy at once, as `Workers` says. None without a limit.
pub fn limit(value: &str) -> Option<usize> {
    value.parse().ok().filter(|&limit| limit > 0)
}

/// Whether the panes move, as `Animations` says: they do unless it's off.
pub fn animated(value: &str) -> bool {
    !value.eq_ignore_ascii_case("off")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_defaults_are_those_of_the_scripts() {
        let load = include_str!("../../../../agents/load.sh");
        for line in [format!("\ndefault_agent={DEFAULT}\n"), format!("\ncoordinator_agent={COORDINATOR}\n")] {
            assert!(load.contains(&line), "{line}");
        }
    }

    #[test]
    fn each_name_is_its_own_and_every_default_can_be_set() {
        for key in KEYS {
            assert_eq!(Key::named(key.name()), Some(key));
            assert_eq!(Key::named(meant(key.label())), Some(key));
            assert!(key.default().is_empty() || key.allows(key.default()), "{key:?}");
            for value in key.choices() {
                assert!(key.allows(value), "{key:?} {value}");
                assert_eq!(key.meant(key.said(value)), value);
            }
        }
        assert_eq!(Key::named("review"), None);
        assert_eq!(Key::named(""), None);
    }

    #[test]
    fn a_value_is_only_what_it_can_be() {
        let refused = [
            (Key::Review, "deep"),
            (Key::Merge, "them"),
            (Key::PRs, "many"),
            (Key::Workers, "0"),
            (Key::Workers, "two"),
            (Key::Workers, "2 "),
            (Key::Permissions, "bypassPermissions"),
            (Key::Resume, "maybe"),
            (Key::Animations, "slow"),
            (Key::MessageColor, "red"),
            (Key::MessageColor, "teal"),
            (Key::CompactAt, "soon"),
            (Key::CompactAt, "0k"),
            (Key::CompactAt, "k"),
            (Key::CompactAt, "1234567890"),
            (Key::Model(Role::Lead), "-p"),
            (Key::Model(Role::Lead), ""),
            (Key::Model(Role::Lead), "opus xhigh"),
            (Key::Model(Role::Coordinator), "auto"),
            (Key::Effort(Role::Worker), "very high"),
            (Key::Agent, "a b"),
        ];
        for (key, value) in refused {
            assert!(!key.allows(value), "{key:?} {value}");
        }
        for value in ["default", "100000", "150k", "150K"] {
            assert!(Key::CompactAt.allows(value), "{value}");
        }
        assert!(Key::Workers.allows("12") && Key::Workers.allows("none"));
        assert!(Key::Model(Role::Worker).allows("auto") && Key::Model(Role::Coordinator).allows("claude-haiku-4-5"));
    }

    #[test]
    fn a_model_and_its_effort_can_be_written_together() {
        assert_eq!(split_words("opus"), Some(("opus", "")));
        assert_eq!(split_words("opus xhigh"), Some(("opus", "xhigh")));
        for text in ["", " opus", "opus ", "opus  xhigh", "opus xhigh now", "opus\txhigh", "-p", "opus -p"] {
            assert_eq!(split_words(text), None, "{text:?}");
        }
    }

    // So that a value added later isn't shown without words.
    #[test]
    fn every_value_has_words_and_its_help_fits_in_a_line() {
        for key in KEYS {
            for value in key.choices() {
                let help = key.help(value, "Claude Code");
                assert!(!help.is_empty() && help.chars().count() <= 107, "{key:?} {value}: {help}");
                if key.role().is_none() && (key, value) != (Key::CompactAt, "default") {
                    let words = key.in_words(value);
                    assert!(words.starts_with(&format!("{}: ", key.said(value))) && !words.contains("wrong"), "{words}");
                }
            }
        }
        assert_eq!(Key::Review.in_words("deep"), "deep: wrong, it can be none, skim, thorough");
        assert_eq!(Key::Workers.in_words("2"), "2: leads and workers together");
        assert_eq!(Key::CompactAt.in_words("200k"), "200k: its chat is summarized near 200k tokens");
    }
}
