//! Which text a word gets.

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Page {
    List,
    Init,
    /// `heel <name>`, which starts a coordinator of that name.
    Name,
    Open,
    Resume,
    Report,
    Usage,
    Layout,
    Settings,
    Sidebar,
    Key,
    Bar,
    Update,
    Uninstall,
    Version,
    Help,
}

impl Page {
    /// None if there is no such command.
    pub fn of(word: &str) -> Option<Self> {
        Some(match word {
            "" => Page::List,
            "init" => Page::Init,
            "name" | "<name>" => Page::Name,
            "open" => Page::Open,
            "resume" => Page::Resume,
            "report" => Page::Report,
            "usage" => Page::Usage,
            "layout" => Page::Layout,
            "settings" | "config" => Page::Settings,
            "sidebar" => Page::Sidebar,
            "key" => Page::Key,
            "bar" => Page::Bar,
            "update" => Page::Update,
            "uninstall" => Page::Uninstall,
            "--version" | "version" => Page::Version,
            "help" => Page::Help,
            _ => return None,
        })
    }
}

/// What is typed in Claude, and is no command here, nor the name of a coordinator.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Claudes {
    Kickoff,
    Cleanup,
    Yourself,
}

impl Claudes {
    pub fn of(word: &str) -> Option<Self> {
        match word {
            "kickoff" => Some(Claudes::Kickoff),
            "cleanup" => Some(Claudes::Cleanup),
            "yourself" => Some(Claudes::Yourself),
            _ => None,
        }
    }
}
