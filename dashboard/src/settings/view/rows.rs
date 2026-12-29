//! The rows of the table as `settings.sh table` prints them, for a script.

use crate::settings::logic::rows::{Choice, Content, Row};
use std::fmt::{self, Display, Formatter};

/// In lines with tabs between:
///
///     file <path>                 one that it depends on
///     project <name>              not outside a project
///     setting <Key> <name> <part> <this project's own value> <the shared one> <default> <flags> <when it counts> <its values>
///     place <below> <below>       how the item below its line starts, in this project's file and in the shared one
///     type <what> <help>          the last setting takes a value that is typed, too
///     choice <value> <as the user knows it> <help>      one for each that it offers, and one without a value for any other
///     rule <all or project> <the user's own rule>
///     end                         without it, something went wrong
impl Display for Content {
    fn fmt(&self, to: &mut Formatter<'_>) -> fmt::Result {
        let one = |text: &str| text.replace('\t', " ");
        for file in &self.files {
            writeln!(to, "file\t{file}")?;
        }
        if let Some(project) = &self.project {
            writeln!(to, "project\t{project}")?;
        }
        for row in &self.rows {
            let [own, shared] = [&row.own, &row.shared].map(|value| one(value.as_deref().unwrap_or_default()));
            let Row { key, label, part, default, when, values, .. } = row;
            let flags = row.flags.join(" ");
            writeln!(to, "setting\t{key}\t{label}\t{part}\t{own}\t{shared}\t{default}\t{flags}\t{when}\t{values}")?;
            if row.below != Default::default() {
                writeln!(to, "place\t{}\t{}", row.below.0, row.below.1)?;
            }
            if let Some((what, help)) = &row.typed {
                writeln!(to, "type\t{what}\t{help}")?;
            }
            for Choice { value, shown, help } in &row.choices {
                writeln!(to, "choice\t{value}\t{shown}\t{help}")?;
            }
            if part != "tool" {
                writeln!(to, "choice\t\t\t{}", row.help)?;
            }
        }
        for (all, rule) in &self.rules {
            writeln!(to, "rule\t{}\t{}", if *all { "all" } else { "project" }, one(rule))?;
        }
        write!(to, "end")
    }
}
