//! What was pressed in a pane, and what comes after it. ui/ finds it out from what the terminal sends, and a window's logic says
//! what it does. So neither of them has to know the other.

/// A key, or a click in the table that stands for something else than going somewhere.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Press {
    Up,
    Down,
    Left,
    Right,
    Tab,
    Enter,
    Esc,
    Back,
    Char(char),
    /// That row of the table.
    Row(usize),
    /// An arrow beside its value: that many values on.
    Flip(usize, i64),
    /// That value of the chosen row, by its place among those it can have.
    Pick(usize),
    /// To type a value.
    Type,
    /// Whether what is changed is for all projects.
    All(bool),
}

/// What comes after it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Then {
    Nothing,
    Draw,
    End,
}
