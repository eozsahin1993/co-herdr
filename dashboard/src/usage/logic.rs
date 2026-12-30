//! What there is to show of the usage: what is so, not how it looks. Nothing in here asks anything, and the time is given.

#[derive(Default)]
pub struct Facts {
    pub limits: Limits,
    /// Whether herdr's own bar has the limits, so that the pane needn't.
    pub in_bar: bool,
    /// The biggest first. None until the logs are read.
    pub totals: Option<Vec<Total>>,
    /// Whether the last look broke off, so that these can be old.
    pub broke: bool,
}

/// The plan limits.
#[derive(Default)]
pub struct Limits {
    /// Since when they're known, None if they aren't.
    pub at: Option<f64>,
    pub windows: Vec<Window>,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Length {
    FiveHours,
    Week,
}

pub struct Window {
    pub length: Length,
    /// The percentage that was used, as it was last told.
    pub told: Option<f64>,
    pub resets: Option<f64>,
}

pub enum Used {
    Percent(f64),
    NotReported,
    /// It began anew that many seconds ago, and there's no number since.
    Reset(f64),
}

impl Window {
    pub fn used(&self, now: f64) -> Used {
        match (self.told, self.resets) {
            (None, _) => Used::NotReported,
            (_, Some(resets)) if resets <= now => Used::Reset(now - resets),
            (Some(told), _) => Used::Percent(told.clamp(0.0, 100.0)),
        }
    }
}

/// The tokens of one topic today, and when the last were.
#[derive(Clone, Debug, PartialEq)]
pub struct Total {
    pub topic: String,
    pub again: f64,
    pub new: f64,
    pub last: f64,
}

impl Total {
    pub fn all(&self) -> f64 {
        self.again + self.new
    }

    pub fn is_active(&self, now: f64) -> bool {
        now - self.last < 90.0
    }
}
