//! Where the help is read.

use crate::settings::data::script;

pub fn has_colors() -> bool {
    script::is_for_a_terminal()
}
