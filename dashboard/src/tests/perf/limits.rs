//! What a pane may cost, and the table that says what it did.

use crate::measured::Measured;
use std::collections::HashMap;

/// How long each run is, in seconds. It ends before 120, when the report may ask GitHub again: asking more often shows as more calls.
pub const END: f64 = 115.0;
/// When a hidden tab is shown.
pub const SHOW: f64 = 90.0;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    Report,
    Usage,
}

/// One run of a pane.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Mode {
    pub kind: Kind,
    /// Its tab is, until `SHOW`. The report only reads its own settings by that: it's always up to date.
    pub hidden: bool,
    /// With animations.
    pub moves: bool,
}

type Part = (&'static str, f64, f64);

impl Mode {
    pub fn command(self) -> &'static str {
        match self.kind {
            Kind::Report => "report",
            Kind::Usage => "usage",
        }
    }

    /// The name of its limits.
    fn name(self) -> String {
        let (hidden, moves) = (if self.hidden { " hidden" } else { "" }, if self.moves { " on" } else { "" });
        format!("{}{hidden}{moves}", self.command())
    }

    /// Its parts. The data is made so that in the quiet ones not even a minute count changes: those all change at about 60. Once in each
    /// run something else changes, too: a topic's status, or the tokens of one.
    fn parts(self) -> &'static [Part] {
        match (self.kind, self.hidden, self.moves) {
            // The report is always up to date, so with its tab hidden it gets the same run, and the same limits.
            (Kind::Report, _, false) => &[
                ("start", 0.0, 12.0),
                ("quiet", 12.0, 52.0),
                ("minute", 52.0, 72.0),
                ("change", 72.0, 88.0),
                ("quiet", 88.0, END),
            ],
            // Usage may look only once a minute: its change comes right before that.
            (Kind::Usage, false, false) => {
                &[("start", 0.0, 12.0), ("quiet", 12.0, 50.0), ("update", 50.0, 76.0), ("quiet", 76.0, END)]
            }
            // Until its tab is shown it stands still, whatever changes.
            (Kind::Usage, true, _) => &[("start", 0.0, 12.0), ("hidden", 12.0, SHOW), ("back", SHOW, END)],
            // Shown, a pane is drawn at every step, whether something changes or not.
            (_, false, true) => &[("start", 0.0, 12.0), ("moving", 12.0, END)],
            // Hidden, it stands still as without them, until it's shown.
            (Kind::Report, true, true) => &[
                ("start", 0.0, 12.0),
                ("quiet", 12.0, 52.0),
                ("minute", 52.0, 72.0),
                ("change", 72.0, 88.0),
                ("quiet", 88.0, SHOW),
                ("back", SHOW, END),
            ],
        }
    }

    /// The part that it's in then. None in the last instant.
    pub fn part(self, at: f64) -> Option<&'static str> {
        self.parts().iter().find(|(_, from, to)| (*from..*to).contains(&at)).map(|(name, ..)| *name)
    }

    /// When its start is over.
    pub fn has_started(self) -> f64 {
        self.parts()[0].2
    }

    /// When something changes.
    pub fn changes(self) -> f64 {
        match self.kind {
            Kind::Report => 72.0,
            Kind::Usage => 50.0,
        }
    }
}

// The limits, with 20 topics. Raise one only for a cost the pull request means to add, and say so there. What each is, is in `ROWS`. What
// was measured is in the pull request that set it.
type Limits = &'static [(&'static str, u64)];
const ROUNDS: Limits = &[("first round", 35), ("round", 25), ("rounds", 25), ("gh", 2), ("requests", 700)];
const REPORT: Limits = &[
    ("quiet redraws", 0),
    ("quiet bytes", 0),
    ("start redraws", 6),
    ("start bytes", 40_000),
    ("minute redraws", 4),
    ("minute bytes", 30_000),
    ("change redraws", 2),
    ("change bytes", 2_000),
];
const ASKS: Limits = &[("commands", 5), ("gh", 0), ("requests", 12)];
const USAGE: Limits = &[
    ("quiet redraws", 0),
    ("quiet bytes", 0),
    ("start redraws", 6),
    ("start bytes", 40_000),
    ("update redraws", 5),
    ("update bytes", 10_000),
];
const USAGE_HIDDEN: Limits = &[("start redraws", 6), ("start bytes", 40_000), ("hidden redraws", 0), ("hidden bytes", 0)];
const USAGE_BACK: Limits = &[("back redraws", 3), ("back bytes", 10_000)];
// With animations: at most eight redraws a second while it's shown, so 96, 824 and 200, and a few for news. The bytes are about a third
// over what was measured. All else is as without them.
const REPORT_MOVES: Limits =
    &[("start redraws", 100), ("start bytes", 600_000), ("moving redraws", 840), ("moving bytes", 5_000_000)];
const REPORT_MOVES_BACK: Limits = &[("back redraws", 210), ("back bytes", 1_200_000)];
const USAGE_MOVES: Limits =
    &[("start redraws", 100), ("start bytes", 700_000), ("moving redraws", 840), ("moving bytes", 1_000_000)];
const USAGE_MOVES_BACK: Limits = &[("back redraws", 210), ("back bytes", 260_000)];

/// Each run with its limits, in the order of the table.
const LIMITS: [(Kind, bool, bool, &[Limits]); 8] = [
    (Kind::Report, false, false, &[REPORT, ROUNDS]),
    (Kind::Report, true, false, &[REPORT, ROUNDS]),
    (Kind::Usage, false, false, &[USAGE, ASKS]),
    (Kind::Usage, true, false, &[USAGE_HIDDEN, USAGE_BACK, ASKS]),
    (Kind::Report, false, true, &[REPORT_MOVES, ROUNDS]),
    (Kind::Report, true, true, &[REPORT, ROUNDS, REPORT_MOVES_BACK]),
    (Kind::Usage, false, true, &[USAGE_MOVES, ASKS]),
    (Kind::Usage, true, true, &[USAGE_HIDDEN, USAGE_MOVES_BACK, ASKS]),
];

const ROWS: [(&str, &str); 22] = [
    ("quiet redraws", "Redraws while nothing changes"),
    ("quiet bytes", "Bytes written while nothing changes"),
    ("start redraws", "Redraws in the first 12 s"),
    ("start bytes", "Bytes written in the first 12 s"),
    ("minute redraws", "Redraws when the minutes change"),
    ("minute bytes", "Bytes written when the minutes change"),
    ("change redraws", "Redraws for one change"),
    ("change bytes", "Bytes written for one change"),
    ("update redraws", "Redraws for new minutes and one change"),
    ("update bytes", "Bytes written for new minutes and one change"),
    ("first round", "Commands in the first round"),
    ("round", "Commands in one round after that, at most"),
    ("rounds", "Rounds of commands in 115 s"),
    ("commands", "Commands in 115 s"),
    ("gh", "Calls of gh in 115 s"),
    ("moving redraws", "Redraws in the 103 s after that"),
    ("moving bytes", "Bytes written in the 103 s after that"),
    ("hidden redraws", "Redraws in 78 s hidden"),
    ("hidden bytes", "Bytes written in 78 s hidden"),
    ("back redraws", "Redraws in the 25 s after it is shown"),
    ("back bytes", "Bytes written in the 25 s after it is shown"),
    ("requests", "Requests to herdr's socket in 115 s"),
];

/// What one cell of a row without a limit says.
type Says = fn(&Measured) -> Option<String>;

/// The numbers as Markdown, and what is over its limit.
pub fn judges(this: &HashMap<Mode, Measured>, other: &HashMap<Mode, Measured>) -> (String, Vec<String>) {
    let (mut out, mut over) = (String::new(), Vec::new());
    for (kind, hidden, moves, limits) in LIMITS {
        let mode = Mode { kind, hidden, moves };
        let (this, other) = (&this[&mode], other.get(&mode));
        out += &format!("### `heel {}`, 20 topics", mode.command());
        out += if hidden { ", its tab hidden until 90 s" } else { "" };
        out += if moves { ", with animations" } else { "" };
        out += "\n\n| | this | main | limit | |\n|---|--:|--:|--:|---|\n";
        for (key, name) in ROWS {
            let Some((_, limit)) = limits.iter().flat_map(|some| some.iter()).find(|(its, _)| *its == key) else { continue };
            let value = this.of(key);
            let (fine, main) = (value <= *limit, other.map_or("–".to_owned(), |other| grouped(other.of(key))));
            let (value, limit) = (grouped(value), grouped(*limit));
            out += &format!("| {name} | {value} | {main} | {limit} | {} |\n", if fine { "ok" } else { "**over**" });
            if !fine {
                let (first, rest) = name.split_at(1);
                let more = this.more_on(key);
                over.push(format!("heel {}: {}{rest}: {value}, the limit is {limit}{more}", mode.name(), first.to_lowercase()));
            }
        }
        let shown: [(&str, Says); 3] = [
            ("CPU time of the pane itself", |its| its.own_time.map(|time| format!("{time:.2} s"))),
            ("CPU time with its commands", |its| Some(format!("{:.2} s", its.time))),
            ("Memory, at most", |its| Some(format!("{:.0} MB", its.memory as f64 / 1e6))),
        ];
        for (name, says) in shown {
            let cell = |its: Option<&Measured>| its.and_then(says).unwrap_or("–".to_owned());
            out += &format!("| {name} | {} | {} | | only shown |\n", cell(Some(this)), cell(other));
        }
        out += "\n";
    }
    out += "CPU time and memory have no limit: they change from run to run. What herdr itself spends on drawing isn't in any of this.\n";
    (out, over)
}

/// As 1,200,000.
fn grouped(number: u64) -> String {
    let digits = number.to_string();
    let mut out = String::new();
    for (at, digit) in digits.chars().enumerate() {
        if at > 0 && (digits.len() - at) % 3 == 0 {
            out.push(',');
        }
        out.push(digit);
    }
    out
}
