//! The colors of herdr's theme: all that Heel shows are from here, so that one change in herdr's config
//! changes them all. tests/test-colors.sh finds one that is written anywhere else.
//!
//! herdr tells no program its theme, so this reads herdr's config file, and knows the colors of
//! herdr's own themes. They are from src/app/state.rs of herdr 0.9.5 (Apache-2.0). What the config leaves
//! to the terminal, that says itself: see terminal.rs.

use crate::draw::Rgb;
use crate::system::says;
use crate::terminal::{self, Terminal};
use serde_json::json;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::{env, fs};

/// What light is mixed from.
pub const WHITE: Rgb = (255, 255, 255);

/// The colors a frame is drawn in.
#[derive(Clone, Copy)]
pub struct Palette {
    pub text: Rgb,
    pub dim: Rgb,
    pub off: Rgb,
    pub track: Rgb,
    pub ink: Rgb,
    pub green: Rgb,
    pub blue: Rgb,
    pub pink: Rgb,
    pub yellow: Rgb,
    pub orange: Rgb,
    pub red: Rgb,
    pub teal: Rgb,
}

/// For what only the terminal knows, such as with herdr's theme `terminal`, until it says it.
pub const OWN: Palette = Palette {
    text: (215, 218, 230),
    dim: (110, 115, 140),
    off: (60, 64, 84),
    track: (50, 53, 70),
    ink: (20, 22, 30),
    green: (90, 220, 130),
    blue: (80, 140, 250),
    pink: (245, 110, 190),
    yellow: (255, 200, 80),
    orange: (255, 190, 90),
    red: (255, 85, 85),
    teal: (80, 210, 220),
};

impl Palette {
    /// An agent's status, as status_color() in herdr's src/client/shell.rs has it, so that a color means the
    /// same here as in herdr's sidebar: yellow is busy, red is stuck, teal is finished and not looked at yet,
    /// green is idle.
    pub fn of_status(&self, status: Option<&str>) -> Rgb {
        match status {
            Some("working") => self.yellow,
            Some("blocked") => self.red,
            Some("done") => self.teal,
            Some("idle") => self.green,
            _ => self.dim,
        }
    }

    /// How much of a plan limit is used, in percent. No status, but a traffic light.
    pub fn of_limit(&self, used: f64) -> Rgb {
        [self.green, self.yellow, self.red][level(used)]
    }
}

/// The same for herdr's bar. That gives a command's words one color of its own, so these characters bring
/// theirs, and can't be the theme's.
pub fn light(used: f64) -> &'static str {
    ["🟢", "🟡", "🔴"][level(used)]
}

fn level(used: f64) -> usize {
    usize::from(used >= 60.0) + usize::from(used >= 85.0)
}

const TOKENS: [&str; 13] = [
    "text", "subtext0", "overlay1", "surface1", "surface0", "panel_bg", "green", "blue", "mauve", "yellow", "peach", "red",
    "teal",
];
#[rustfmt::skip]
const THEMES: [(&str, &str); 18] = [
    // The terminal's own colors, by herdr's names for them. Two are not herdr's: its overlay1 is white, brighter than
    // the text here, and its mauve gray, as if the last stages were still to come.
    ("terminal",         "reset gray gray darkgray darkgray reset green blue magenta yellow yellow lightred cyan"),
    ("catppuccin",       "cdd6f4 a6adc8 7f849c 45475a 313244 181825 a6e3a1 89b4fa cba6f7 f9e2af fab387 f38ba8 94e2d5"),
    ("catppuccin-latte", "4c4f69 6c6f85 8c8fa1 bcc0cc ccd0da eff1f5 40a02b 1e66f5 8839ef df8e1d fe640b d20f39 179299"),
    ("tokyo-night",      "c0caf5 a9b1d6 697196 414868 24283b 1a1b26 9ece6a 7aa2f7 bb9af7 e0af68 ff9e64 f7768e 7dcfff"),
    ("tokyo-night-day",  "3760bf 6172b0 68709a a8aecb c4c8da e1e2e7 587539 2e7de9 7847bd 8c6c3e b15c00 f52a65 118c74"),
    ("dracula",          "f8f8f2 d2d2dc 828cb4 6272a4 44475a 282a36 50fa7b 8be9fd ff79c6 f1fa8c ffb86c ff5555 8be9fd"),
    ("nord",             "eceff4 d8dee9 646e82 434c5e 3b4252 2e3440 a3be8c 81a1c1 b48ead ebcb8b d08770 bf616a 8fbcbb"),
    ("gruvbox",          "ebdbb2 d5c4a1 a89984 504945 3c3836 282828 b8bb26 83a598 d3869b fabd2f fe8019 fb4934 8ec07c"),
    ("gruvbox-light",    "3c3836 504945 7c6f64 d5c4a1 ebdbb2 fbf1c7 79740e 076678 8f3f71 b57614 af3a03 9d0006 427b58"),
    ("one-dark",         "abb2bf 969ca8 737a87 3e4451 2c313a 282c34 98c379 61afef c678dd e5c07b d19a66 e06c75 56b6c2"),
    ("one-light",        "383a42 686b77 686b77 e5e5e6 f0f0f1 fafafa 50a14f 4078f2 a626a4 c18401 986801 e45649 0184bc"),
    ("solarized",        "93a1a1 839496 657b83 586e75 073642 002b36 859900 268bd2 d33682 b58900 cb4b16 dc322f 2aa198"),
    ("solarized-light",  "657b83 839496 586e75 93a1a1 eee8d5 fdf6e3 859900 268bd2 d33682 b58900 cb4b16 dc322f 2aa198"),
    ("kanagawa",         "dcd7ba c8c3aa 87867d 363646 2a2a37 1f1f28 76946a 7e9cd8 957fb8 c0a36e ffa066 c34043 7fb4ca"),
    ("kanagawa-lotus",   "545464 43436c 8a8980 c9cbd1 dcd5ac f2ecbc 6f894e 4d699b 624c83 77713f cc6d00 c84053 4e8ca2"),
    ("rose-pine",        "e0def4 c8c5dc 908caa 26233a 1f1d2e 191724 31748f 31748f c4a7e7 f6c177 ea9a97 eb6f92 9ccfd8"),
    ("rose-pine-dawn",   "464261 797593 797593 fffaf3 f2e9e1 faf4ed 286983 286983 907aa9 ea9d34 d7827e b4637a 56949f"),
    ("vesper",           "ffffff a0a0a0 7e7e7e 282828 232323 1a1a1a 99ffe4 b0b0b0 ffd1a8 ffc799 ffc799 ff8080 66ddcc"),
];

/// herdr's other names for them, as in its src/config/theme.rs.
fn alias(name: &str) -> &str {
    match name {
        "catppuccin-mocha" => "catppuccin",
        "latte" | "light" => "catppuccin-latte",
        "tokyonight" => "tokyo-night",
        "tokyo-day" | "tokyonight-day" => "tokyo-night-day",
        "gruvbox-dark" => "gruvbox",
        "onedark" => "one-dark",
        "onelight" => "one-light",
        "solarized-dark" => "solarized",
        "lotus" => "kanagawa-lotus",
        "rosepine" => "rose-pine",
        "rosepine-dawn" | "dawn" => "rose-pine-dawn",
        name => name,
    }
}

/// As in sidebar.sh.
pub fn config_path() -> PathBuf {
    #[cfg(test)]
    if let Some(home) = crate::world::home() {
        return home.join(".config/herdr/config.toml");
    }
    let set = |name| env::var_os(name).filter(|value| !value.is_empty()).map(PathBuf::from);
    set("HERDR_CONFIG_PATH")
        .unwrap_or_else(|| set("XDG_CONFIG_HOME").unwrap_or_else(|| crate::home().join(".config")).join("herdr/config.toml"))
}

fn read(path: &Path) -> Option<String> {
    Some(String::from_utf8_lossy(&fs::read(path).ok()?).into_owned())
}

type Settings = HashMap<String, Option<String>>;

fn is_key(text: &str) -> bool {
    !text.is_empty() && text.chars().all(|c| c.is_alphanumeric() || "_.-".contains(c))
}

/// The config's plain settings by their full name, such as theme.name. Strings and true are all
/// this needs, so it's no TOML reader: any other value is None.
fn settings(config: &str) -> Settings {
    let (mut found, mut table) = (Settings::new(), String::new());
    let ends = |rest: &str| rest.trim_start().is_empty() || rest.trim_start().starts_with('#');
    for line in config.lines().map(str::trim_start) {
        let head = line.strip_prefix('[').and_then(|rest| rest.split_once(']'));
        if let Some((name, _)) = head.filter(|(name, rest)| is_key(name.trim()) && ends(rest)) {
            table = format!("{}.", name.trim());
        } else if line.starts_with("[[") {
            table = "[].".to_owned(); // a list of tables: nothing here is looked at
        } else if let Some((name, value)) = line.split_once('=').filter(|(name, _)| is_key(name.trim_end())) {
            let value = value.trim_start();
            let (value, rest) = if let Some(rest) = value.strip_prefix('"') {
                rest.split_once('"').filter(|(text, _)| !text.contains('\\')).unwrap_or(("", "?"))
            } else if let Some(rest) = value.strip_prefix('\'') {
                rest.split_once('\'').unwrap_or(("", "?"))
            } else if let Some(rest) = value.strip_prefix("true") {
                ("true", rest)
            } else if let Some(rest) = value.strip_prefix("false") {
                ("false", rest)
            } else {
                ("", "?")
            };
            found.insert(format!("{table}{}", name.trim_end()), ends(rest).then(|| value.to_owned()));
        }
    }
    found
}

/// Whether herdr's config has that text, other than in a comment.
pub fn mentions(text: &str) -> bool {
    mentions_all(&[text])
}

/// In one line.
pub fn mentions_all(texts: &[&str]) -> bool {
    let has = |line: &str| !line.trim_start().starts_with('#') && texts.iter().all(|text| line.contains(text));
    read(&config_path()).is_some_and(|config| config.lines().any(has))
}

/// How many columns herdr's sidebar starts with. One that was dragged since isn't known here.
pub fn sidebar_width() -> i64 {
    width_in(&read(&config_path()).unwrap_or_default())
}

/// Within its bounds, as herdr draws it. What isn't set is herdr's own.
fn width_in(config: &str) -> i64 {
    let number = |name: &str, own: i64| {
        let set = |line: &str| line.trim_start().strip_prefix(name)?.trim_start().strip_prefix('=').map(str::to_owned);
        config.lines().find_map(set).and_then(|value| value.split('#').next()?.trim().parse().ok()).unwrap_or(own)
    };
    let (least, most) = (number("sidebar_min_width", 18), number("sidebar_max_width", 36));
    let (least, most) = if least <= most { (least, most) } else { (18, 36) };
    number("sidebar_width", 26).clamp(least, most)
}

/// A color as herdr's config takes it.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Color {
    Rgb(Rgb),
    /// One of the terminal's 16.
    Named(usize),
    /// The terminal's own, for text or for the background.
    Reset,
}

/// As parse_color() in herdr's src/config/theme.rs, where what it doesn't know is cyan.
fn color(value: &str) -> Color {
    let value = value.trim().to_lowercase();
    if let Some(color) = value.strip_prefix('#').and_then(hex_digits).or_else(|| decimals(&value)) {
        return Color::Rgb(color);
    }
    Color::Named(match value.as_str() {
        "reset" | "default" | "none" | "transparent" => return Color::Reset,
        "black" => 0,
        "red" => 1,
        "green" => 2,
        "yellow" => 3,
        "blue" => 4,
        "magenta" | "purple" => 5,
        "gray" | "grey" => 7,
        "darkgray" | "darkgrey" => 8,
        "lightred" => 9,
        "lightgreen" => 10,
        "lightyellow" => 11,
        "lightblue" => 12,
        "lightmagenta" => 13,
        "lightcyan" => 14,
        "white" => 15,
        _ => 6,
    })
}

fn hex_digits(digits: &str) -> Option<Rgb> {
    let hex = |text: &str| u8::from_str_radix(text, 16).ok();
    match digits.len() {
        _ if !digits.bytes().all(|b| b.is_ascii_hexdigit()) => None,
        6 => Some((hex(&digits[..2])?, hex(&digits[2..4])?, hex(&digits[4..])?)),
        3 => Some((hex(&digits[..1])? * 17, hex(&digits[1..2])? * 17, hex(&digits[2..])? * 17)),
        _ => None,
    }
}

/// "rgb(1, 2, 3)"
fn decimals(value: &str) -> Option<Rgb> {
    let mut parts = value.strip_prefix("rgb(")?.strip_suffix(')')?.split(',').map(|part| part.trim().parse::<u8>().ok());
    let color = (parts.next()??, parts.next()??, parts.next()??);
    parts.next().is_none().then_some(color)
}

/// herdr's theme as this knows it.
#[derive(Debug, Default, PartialEq)]
struct Theme {
    /// The color of each of TOKENS, or None if only the terminal knows it, and hasn't said it.
    colors: [Option<Rgb>; 13],
    /// Whether the terminal has a say in it.
    asks: bool,
    /// Its name, if herdr has this theme and it isn't among THEMES.
    new: Option<String>,
}

/// The dark and the light theme that belong to one, as sibling_theme_names() in herdr's src/app/mod.rs.
fn pair(name: &str) -> (&str, &str) {
    const PAIRS: [(&str, &str); 7] = [
        ("catppuccin", "catppuccin-latte"),
        ("tokyo-night", "tokyo-night-day"),
        ("gruvbox", "gruvbox-light"),
        ("one-dark", "one-light"),
        ("solarized", "solarized-light"),
        ("kanagawa", "kanagawa-lotus"),
        ("rose-pine", "rose-pine-dawn"),
    ];
    let of = plain_name(name);
    PAIRS.into_iter().find(|(dark, light)| [*dark, *light].contains(&of.as_str())).unwrap_or((name, name))
}

/// A theme's name as herdr reads it.
fn plain_name(name: &str) -> String {
    alias(&name.to_lowercase().replace([' ', '_'], "-")).to_owned()
}

/// `herdr_has` says whether herdr has a theme of that name.
fn theme(found: &Settings, terminal: &Terminal, herdr_has: impl Fn(&str) -> bool) -> Theme {
    let get = |name: &str| found.get(name).and_then(|value| value.as_deref()).filter(|value| !value.is_empty());
    let (auto, light) = (get("theme.auto_switch") == Some("true"), terminal.is_light());
    let name = get("theme.name").unwrap_or("catppuccin");
    let (name, usual, mode) = match (auto, light) {
        (false, _) => (name, "catppuccin", None),
        (true, false) => (get("theme.dark_name").unwrap_or(pair(name).0), "catppuccin", Some("theme.custom.dark.")),
        (true, true) => (get("theme.light_name").unwrap_or(pair(name).1), "catppuccin-latte", Some("theme.custom.light.")),
    };
    let known = |name: &str| THEMES.iter().find(|(known, _)| *known == name).map(|(_, colors)| *colors);
    let (own, new) = match known(&plain_name(name)) {
        Some(own) => (own, None),
        // The terminal's colors are at least the user's. herdr has its default in place of a name it doesn't know.
        None if herdr_has(name) => (known("terminal").unwrap_or_default(), Some(name.to_owned())),
        None => (known(usual).unwrap_or_default(), None),
    };
    let mut theme = Theme { new, asks: auto, ..Theme::default() };
    for ((slot, own), token) in theme.colors.iter_mut().zip(own.split(' ')).zip(TOKENS) {
        let ground = ["surface1", "surface0", "panel_bg"].contains(&token);
        let mut say = |color: Color| match color {
            Color::Rgb(color) => Some(color),
            Color::Named(n) => {
                theme.asks = true;
                terminal.colors[n]
            }
            Color::Reset => {
                theme.asks = true;
                if ground {
                    terminal.ground
                } else {
                    terminal.text
                }
            }
        };
        // Without a background of its own there, the theme's still says what goes with its colors.
        let set = |table: &str| get(&format!("{table}{token}")).map(color).filter(|&color| !(ground && color == Color::Reset));
        let set = mode.and_then(set).or_else(|| set("theme.custom."));
        *slot = set.and_then(&mut say).or_else(|| say(hex_digits(own).map_or_else(|| color(own), Color::Rgb)));
    }
    theme
}

fn now() -> Settings {
    settings(&read(&config_path()).unwrap_or_default())
}

/// Whether the herdr that is installed has a theme of that name, asked once for each name: `herdr config
/// check` names those it doesn't know. If it can't be asked, the theme counts as one that it has.
fn herdr_has(name: &str) -> bool {
    static SAID: Mutex<Option<(String, bool)>> = Mutex::new(None);
    let mut said = SAID.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some((_, has)) = said.as_ref().filter(|(of, _)| of == name) {
        return *has;
    }
    let has = !says("herdr", &["config", "check"]).unwrap_or_default().contains(&format!("= {name:?}; using "));
    *said = Some((name.to_owned(), has));
    has
}

fn palette_of(theme: &Theme) -> Palette {
    let [text, _, dim, off, track, ink, green, blue, pink, yellow, orange, red, teal] = theme.colors;
    let or = |color: Option<Rgb>, own| color.unwrap_or(own);
    Palette {
        text: or(text, OWN.text),
        dim: or(dim, OWN.dim),
        off: or(off, OWN.off),
        track: or(track, OWN.track),
        ink: or(ink, OWN.ink),
        green: or(green, OWN.green),
        blue: or(blue, OWN.blue),
        pink: or(pink, OWN.pink),
        yellow: or(yellow, OWN.yellow),
        orange: or(orange, OWN.orange),
        red: or(red, OWN.red),
        teal: or(teal, OWN.teal),
    }
}

static NEW: Mutex<Option<String>> = Mutex::new(None);

/// What to draw in: the colors of herdr's theme, from the settings in its config. If they depend on the
/// terminal, the pane asks it.
pub fn palette() -> Palette {
    let theme = theme(&now(), &terminal::known(), herdr_has);
    if theme.asks {
        terminal::ask();
    }
    let palette = palette_of(&theme);
    *NEW.lock().unwrap_or_else(PoisonError::into_inner) = theme.new;
    palette
}

/// The colors as "yellow #f9e2af", one on each line: a script takes its colors from here. fetch.sh sees by it
/// that the program runs.
pub fn list() -> String {
    let p = palette();
    let all = [
        ("text", p.text),
        ("dim", p.dim),
        ("off", p.off),
        ("green", p.green),
        ("blue", p.blue),
        ("pink", p.pink),
        ("yellow", p.yellow),
        ("orange", p.orange),
        ("red", p.red),
        ("teal", p.teal),
    ];
    all.map(|(name, color)| format!("{name} {}", hex(color))).join("\n")
}

/// The name of herdr's theme, if palette() found that it's newer than this program.
pub fn unknown() -> Option<String> {
    NEW.lock().unwrap_or_else(PoisonError::into_inner).clone()
}

fn hex((r, g, b): Rgb) -> String {
    format!("#{r:02x}{g:02x}{b:02x}")
}

/// How light a color looks, from 0 to 1, as WCAG has it.
fn luminance((r, g, b): Rgb) -> f64 {
    let linear = |part: u8| {
        let part = f64::from(part) / 255.0;
        if part <= 0.04045 {
            part / 12.92
        } else {
            ((part + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b)
}

fn contrast(one: Rgb, other: Rgb) -> f64 {
    let (one, other) = (luminance(one) + 0.05, luminance(other) + 0.05);
    one.max(other) / one.min(other)
}

/// Its saturation, from 0 to 1, as in HSL.
fn saturation((r, g, b): Rgb) -> f64 {
    let (most, least) = (f64::from(r.max(g).max(b)), f64::from(r.min(g).min(b)));
    if most == least {
        0.0
    } else {
        (most - least) / (255.0 - (most + least - 255.0).abs())
    }
}

/// A color of the same hue, with that saturation and lightness, as in HSL.
fn shade((r, g, b): Rgb, saturation: f64, lightness: f64) -> Rgb {
    let (most, least) = (f64::from(r.max(g).max(b)), f64::from(r.min(g).min(b)));
    let reach = saturation * (1.0 - (2.0 * lightness - 1.0).abs());
    let part = |value: u8| {
        let place = if most == least { 0.5 } else { (f64::from(value) - least) / (most - least) };
        ((lightness + reach * (place - 0.5)) * 255.0).round() as u8
    };
    (part(r), part(g), part(b))
}

/// The accent, and the background of the user's messages in Claude's chat, plain and under the
/// mouse: the accent's hue, just far enough from the theme's own background to stand out clearly.
fn message_colors(accent: Rgb, orange: Rgb, ground: Rgb) -> (Rgb, Rgb, Rgb) {
    let accent = if saturation(accent) < 0.1 { orange } else { accent }; // vesper's blue is a gray
    let light = is_light(ground);
    let (strength, enough, step) =
        if light { (saturation(accent).clamp(0.5, 0.8), 1.3, -0.01) } else { (saturation(accent).clamp(0.36, 0.45), 1.8, 0.01) };
    let mut lightness = if light { 1.0 } else { 0.0 };
    let tint = |lightness| shade(accent, strength, lightness);
    // On the far side of the background, so that one as light as it doesn't count.
    let beyond = |color| if light { luminance(color) < luminance(ground) } else { luminance(color) > luminance(ground) };
    while (0.0..=1.0).contains(&lightness) && !(beyond(tint(lightness)) && contrast(tint(lightness), ground) >= enough) {
        lightness += step;
    }
    (accent, tint(lightness), tint(lightness + 6.0 * step))
}

fn is_light(ground: Rgb) -> bool {
    luminance(ground) > 0.4
}

/// What Claude's theme is called inside. By it, a file of ours is told from one of the user's.
const CLAUDE_NAME: &str = "Heel, as herdr's theme";

fn claude_theme(theme: &Theme) -> String {
    let Palette { blue, orange, ink, .. } = palette_of(theme);
    let (accent, message, hover) = message_colors(blue, orange, ink);
    let theme = json!({
        "name": CLAUDE_NAME,
        "base": if is_light(ink) { "light" } else { "dark" },
        "overrides": {
            "claude": hex(accent),
            "briefLabelYou": hex(accent),
            "userMessageBackground": hex(message),
            "userMessageBackgroundHover": hex(hover),
        },
    });
    format!("{theme:#}")
}

/// The theme file that Claude Code sessions started with `Message color: theme` have. A session that
/// runs takes a change of it within seconds.
fn claude_file() -> PathBuf {
    crate::home().join(".claude/themes/heel-theme.json")
}

fn is_ours(file: &Path) -> bool {
    let theme = fs::read_to_string(file).ok().and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok());
    theme.is_some_and(|theme| theme["name"] == CLAUDE_NAME)
}

/// Keep a file of the user's that has the same name, never over an earlier one.
fn set_aside(file: &Path) -> std::io::Result<()> {
    let mut kept = file.with_extension("json.before-heel");
    let mut n = 1;
    while kept.symlink_metadata().is_ok() {
        n += 1;
        kept = file.with_extension(format!("json.before-heel.{n}"));
    }
    fs::rename(file, kept)
}

/// For agents/claude.sh: writes that file, with the accent of herdr's theme, unless it's as it should be.
pub fn dress_claude() -> std::io::Result<()> {
    dress(&claude_theme(&theme(&now(), &terminal::known(), herdr_has)))
}

fn dress(theme: &str) -> std::io::Result<()> {
    let (file, theme) = (claude_file(), format!("{theme}\n"));
    if fs::read_to_string(&file).is_ok_and(|before| before == theme) {
        return Ok(());
    }
    if file.symlink_metadata().is_ok() && !is_ours(&file) {
        set_aside(&file)?;
    }
    fs::create_dir_all(file.parent().unwrap_or(Path::new("")))?;
    // Into its place at once, as Claude Code may read it meanwhile.
    let new = file.with_extension(format!("{}.new", std::process::id()));
    fs::write(&new, theme).and_then(|()| fs::rename(&new, &file)).inspect_err(|_| drop(fs::remove_file(&new)))
}

/// The same for a pane, after herdr's theme or the terminal changed: only if some session has used the
/// file, and not one of the user's. It can't tell whether one still does, so it goes on after
/// `Message color` is off, for the sessions that are open.
pub fn keep_claude_dressed() {
    static LAST: Mutex<String> = Mutex::new(String::new());
    let theme = claude_theme(&theme(&now(), &terminal::known(), herdr_has));
    let mut last = LAST.lock().unwrap_or_else(PoisonError::into_inner);
    // Only what is news to this pane: one that hasn't heard yet of a change would undo another's.
    if *last != theme && is_ours(&claude_file()) && dress(&theme).is_ok() {
        *last = theme;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// With a terminal that says nothing, and a herdr that knows no theme but those here.
    fn of(config: &str) -> Theme {
        theme(&settings(config), &Terminal::default(), |_| false)
    }

    /// Each of the terminal's colors is one of its own: the text is 100, the background 200, and the 16 are 0 to 15.
    fn terminal(light: bool) -> Terminal {
        let gray = |n| Some((n, n, n));
        Terminal { light: Some(light), text: gray(100), ground: gray(200), colors: std::array::from_fn(|n| gray(n as u8)) }
    }

    fn red(theme: &Theme) -> String {
        hex(palette_of(theme).red)[1..].to_owned()
    }

    #[test]
    fn the_colors_are_those_of_herdrs_theme() {
        let red = |config| red(&of(config));
        assert_eq!(red(""), "f38ba8");
        assert_eq!(red("[theme]\nname = \"nord\" # mine"), "bf616a");
        assert_eq!(red("[theme]\nname = \"Rose Pine\"\n[theme.custom]\nred = \"#123\""), "112233");
        assert_eq!(red("[theme]\nname = \"terminal\""), "ff5555");
        assert_eq!(red("[theme]\nname = \"new-one\"\n[theme.custom]\nred = \"reset\""), "f38ba8");
        assert_eq!(red("[theme]\nauto_switch = true\ndark_name = \"dracula\""), "ff5555");
        assert_eq!(red("theme.name = 'dracula'\n[[theme]]\nname = \"nord\""), "ff5555");
        assert_eq!(red("[ theme.custom ] # x\nred = \"rgb(1, 2, 3)\""), "010203");
        assert_eq!(red("[theme.custom]\nred = \"rgb(1, 2, 300)\""), "f38ba8");
    }

    #[test]
    fn the_sidebar_is_as_wide_as_herdr_draws_it() {
        assert_eq!(width_in(""), 26);
        assert_eq!(width_in("[ui]\r\nsidebar_width = 32 # mine\r\n"), 32);
        assert_eq!(width_in("[ui]\n# sidebar_width = 30\nsidebar_width = 40"), 36);
        assert_eq!(width_in("[ui]\nsidebar_width = 40\nsidebar_max_width = 60"), 40);
        assert_eq!(width_in("[ui]\nsidebar_width = 10"), 18);
        assert_eq!(width_in("[ui]\nsidebar_width = 40\nsidebar_min_width = 50\nsidebar_max_width = 30"), 36);
    }

    #[test]
    fn a_status_has_the_color_it_has_in_herdrs_sidebar() {
        let status = |config: &str, status| hex(palette_of(&of(config)).of_status(status));
        for (name, colors) in [
            ("catppuccin", ["#f9e2af", "#f38ba8", "#94e2d5", "#a6e3a1"]),
            ("tokyo-night", ["#e0af68", "#f7768e", "#7dcfff", "#9ece6a"]),
            ("dracula", ["#f1fa8c", "#ff5555", "#8be9fd", "#50fa7b"]),
        ] {
            let config = format!("[theme]\nname = \"{name}\"");
            assert_eq!(["working", "blocked", "done", "idle"].map(|of| status(&config, Some(of))), colors, "{name}");
        }
        assert_eq!(status("[theme.custom]\nteal = \"#123456\"", Some("done")), "#123456");
        assert_eq!(status("", None), status("", Some("unknown")));
    }

    #[test]
    fn colors_left_to_the_terminal_are_what_it_says() {
        let of = |config: &str| {
            let theme = theme(&settings(config), &terminal(false), |_| false);
            (palette_of(&theme), theme.asks)
        };
        let (p, asks) = of("[theme]\nname = \"terminal\"\n[theme.custom]\ngreen = \"#010203\"");
        assert_eq!([p.text.0, p.ink.0, p.yellow.0, p.red.0, p.teal.0, p.blue.0, p.green.0], [100, 200, 3, 9, 6, 4, 1]);
        assert!(asks);
        let (p, asks) = of("[theme.custom]\nteal = \"cyan\"\nred = \"Light Red\"\nyellow = \"lightyellow\"\ngreen = \"reset\"");
        assert_eq!([p.teal.0, p.red.0, p.yellow.0, p.green.0], [6, 6, 11, 100], "what herdr doesn't know is cyan there");
        assert!(asks);
        // Its background stays the theme's here: it's what the words on a color are written in.
        let (p, asks) = of("[theme.custom]\npanel_bg = \"reset\"");
        assert_eq!((hex(p.ink), asks), ("#181825".to_owned(), false), "nothing to ask it");
    }

    #[test]
    fn the_theme_switches_with_the_terminal() {
        let red = |config: &str, light| {
            red(&theme(&settings(&format!("[theme]\nauto_switch = true\n{config}")), &terminal(light), |_| false))
        };
        assert_eq!([red("", false), red("", true)], ["f38ba8", "d20f39"]);
        // The other half of a pair, whichever of the two is named.
        for name in ["tokyo-night", "Tokyo Day"] {
            let name = format!("name = \"{name}\"");
            assert_eq!([red(&name, false), red(&name, true)], ["f7768e", "f52a65"]);
        }
        assert_eq!([red("name = \"nord\"", false), red("name = \"nord\"", true)], ["bf616a", "bf616a"]);
        let both =
            "dark_name = \"nord\"\nlight_name = \"nope\"\n[theme.custom]\nred = \"#111\"\n[theme.custom.light]\nred = \"#222\"";
        assert_eq!([red(both, false), red(both, true)], ["111111", "222222"]);
        assert_eq!(red("light_name = \"nope\"", true), "d20f39");
    }

    #[test]
    fn a_theme_that_only_herdr_knows_is_not_shown_as_another() {
        let config = settings("[theme]\nname = \"aurora\"\n[theme.custom]\nteal = \"#123456\"");
        let new = theme(&config, &terminal(false), |name| name == "aurora");
        let p = palette_of(&new);
        assert_eq!((new.new.as_deref(), p.yellow.0, hex(p.teal)), (Some("aurora"), 3, "#123456".to_owned()));
        // A name that herdr doesn't know either: it has its default then.
        assert_eq!((of("[theme]\nname = \"aurora\"").new, of("[theme]\nname = \"aurora\"").colors), (None, of("").colors));
    }

    #[test]
    fn the_users_messages_stand_out_in_every_theme() {
        for (name, _) in THEMES {
            let Palette { blue, orange, ink, .. } = palette_of(&of(&format!("[theme]\nname = \"{name}\"")));
            let (_, message, hover) = message_colors(blue, orange, ink);
            let (text, enough) = if is_light(ink) { ((0, 0, 0), 1.3) } else { ((255, 255, 255), 1.8) };
            assert!(contrast(message, ink) >= enough, "{name}: {message:?} is lost on {ink:?}");
            assert!(saturation(message) > 0.3, "{name}: {message:?} is gray");
            for ground in [message, hover] {
                assert!(contrast(text, ground) >= 4.5, "{name}: the text is hard to read on {ground:?}");
            }
        }
    }

    #[test]
    fn claudes_theme_is_light_or_dark_as_herdrs_is() {
        let of = |config, light| claude_theme(&theme(&settings(config), &terminal(light), |_| false));
        let theme = |config| of(config, false);
        assert!(theme("[theme]\nname = \"nord\"").contains(r##""claude": "#81a1c1""##));
        assert!(theme("[theme]\nname = \"nord\"\n[theme.custom]\npanel_bg = \"reset\"").contains(r#""base": "dark""#));
        assert!(theme("[theme]\nname = \"tokyo-day\"").contains(r#""base": "light""#));
        assert!(theme("[theme]\nname = \"terminal\"").contains(r#""base": "light""#), "by its background");
        for (light, base) in [(false, r#""base": "dark""#), (true, r#""base": "light""#)] {
            assert!(of("[theme]\nauto_switch = true\nlight_name = \"latte\"", light).contains(base));
        }
    }
}
