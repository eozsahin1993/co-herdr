//! A pane of herdr's, and how the panes of a tab lie there.

/// As herdr lists it.
#[derive(Clone, Default)]
pub struct Pane {
    pub id: String,
    pub space: Option<String>,
    pub tab: Option<String>,
    pub label: Option<String>,
    /// The folder that it was opened in.
    pub cwd: Option<String>,
    /// The kind of the agent that runs in it, if one does.
    pub agent: Option<String>,
    /// What herdr says of that one, such as `idle`.
    pub status: Option<String>,
    /// The conversation that herdr knows of there, also of one that has ended: of which kind of agent, and its id.
    pub talk: Option<(String, String)>,
    pub focused: bool,
}

impl Pane {
    pub fn is_called(&self, name: &str) -> bool {
        self.label.as_deref() == Some(name)
    }
}

/// In columns and rows, from the left and from the top.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// A tab.
#[derive(Default)]
pub struct Layout {
    /// Whether one pane has all of it just now.
    pub zoomed: bool,
    pub focused: Option<String>,
    pub panes: Vec<(String, Rect)>,
}

impl Layout {
    /// None if that pane isn't in this tab.
    pub fn of(&self, id: &str) -> Option<Rect> {
        self.panes.iter().find(|(pane, _)| pane == id).map(|(_, rect)| *rect)
    }
}
