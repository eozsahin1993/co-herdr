//! What it says.

pub mod key;
pub mod sidebar;

use super::logic::{Cant, Left, Unwritten};

const RELOAD: &str = "herdr server reload-config";

pub fn cant(path: &str, cant: Cant) -> String {
    match cant {
        Cant::Read => format!("can't read {path}"),
        Cant::Write => format!("{path} is read-only"),
        Cant::WriteFolder => format!("the folder of {path} is read-only"),
    }
}

pub fn unwritten(path: &str, unwritten: &Unwritten) -> String {
    let Unwritten { why, left } = unwritten;
    let said = format!("couldn't write {path}: {why}");
    match left {
        Left::AsItWas => said,
        Left::Back(kept) => format!("{said}. It's as it was before, and there is a copy of that in {kept}"),
        Left::OnlyIn(kept) => format!("{said}. What was in it is in {kept} now: copy that back by hand"),
    }
}
