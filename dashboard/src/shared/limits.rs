//! The plan limits, as they are in state/limits.json. Claude Code tells them to a session's status line in the same form: see
//! ../status_line/, which writes the file.

use super::kept::object;
use serde_json::Number;

object! {
    pub struct Limits {
        /// When they were told, in seconds since 1970.
        pub at: Option<Number>,
        pub rate_limits: Option<Windows>,
    }
}

object! {
    pub struct Windows {
        pub five_hour: Option<Window>,
        pub seven_day: Option<Window>,
    }
}

object! {
    pub struct Window {
        pub used_percentage: Option<Number>,
        /// When it begins anew, in seconds since 1970.
        pub resets_at: Option<Number>,
    }
}
