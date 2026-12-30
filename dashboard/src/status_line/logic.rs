//! Which limits count, and which status line is the user's own.

use crate::shared::kept::One;
use crate::shared::limits::{Limits, Window, Windows};
use serde_json::{json, Map, Number, Value};

/// The limits in what Claude Code gives, and nothing else of that. None if there are none, as before a session's first reply.
pub fn told(given: &Value) -> Option<Windows> {
    let all = Windows::read(&given["rate_limits"])?;
    let only = |window: Option<Window>| {
        let Window { used_percentage, resets_at, .. } = window?;
        used_percentage.is_some().then(|| Window { used_percentage, resets_at, ..Window::default() })
    };
    let told = Windows { five_hour: only(all.five_hour), seven_day: only(all.seven_day), ..Windows::default() };
    (told != Windows::default()).then_some(told)
}

/// What to keep from now on, or None if that is older than what is kept. Every open session tells the limits, and an idle one
/// repeats the numbers of its last reply. So numbers from an earlier window, or lower ones for the same window, are old, unless
/// nothing newer came for an hour: another account, or a limit reset early.
pub fn newer(kept: Limits, told: Windows, now: f64) -> Option<Limits> {
    let now = now.floor();
    let before = kept.rate_limits.clone().unwrap_or_default();
    let is_old = is_older(&told.five_hour, &before.five_hour) || is_older(&told.seven_day, &before.seven_day);
    if is_old && now - number(&kept.at) < 3600.0 {
        return None;
    }
    Some(Limits { at: Some((now as i64).into()), rate_limits: Some(told), ..kept })
}

fn is_older(told: &Option<Window>, kept: &Option<Window>) -> bool {
    let (Some(told), Some(kept)) = (told, kept) else { return false };
    // The same window can be told with a few seconds between.
    let later = number(&told.resets_at) - number(&kept.resets_at);
    later < -60.0 || later <= 60.0 && number(&told.used_percentage) < number(&kept.used_percentage)
}

fn number(number: &Option<Number>) -> f64 {
    number.as_ref().and_then(Number::as_f64).unwrap_or_default()
}

/// The folder that a session's project is in, or "".
pub fn folder(given: &Value) -> &str {
    given["workspace"]["project_dir"].as_str().or(given["cwd"].as_str()).unwrap_or_default()
}

/// The statusLine setting that this one stands in front of: the first there is in these settings.
pub fn own(settings: impl Iterator<Item = Value>) -> Map<String, Value> {
    let mut all = settings.filter_map(|mut settings| match settings.get_mut("statusLine")?.take() {
        Value::Object(own) => Some(own),
        _ => None,
    });
    all.next().unwrap_or_default()
}

/// The settings for `claude --settings` with that command in its place. They replace the whole statusLine setting, so the user's
/// padding and the like stay. Their command is read at each run instead: they may change it.
pub fn in_front(mut own: Map<String, Value>, command: String) -> Value {
    own.insert("type".to_owned(), json!("command"));
    own.insert("command".to_owned(), json!(command));
    json!({"statusLine": own})
}

/// The command of that one, if it has one.
pub fn command(own: &Map<String, Value>) -> Option<String> {
    let command = own.get("command").filter(|_| own.get("type").is_some_and(|kind| kind == "command"))?;
    command.as_str().filter(|command| !command.is_empty()).map(str::to_owned)
}
