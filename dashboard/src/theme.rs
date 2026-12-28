//! The colors of herdr's theme.
//!
//! herdr tells no program its theme, so this reads herdr's config file, and knows the colors of
//! herdr's own themes. They are from src/app/state.rs of herdr 0.9.5 (Apache-2.0).

use crate::draw::{Palette, Rgb, OWN};
use serde_json::json;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::{env, fs};

const TOKENS: [&str; 12] =
    ["text", "subtext0", "overlay1", "surface1", "surface0", "panel_bg", "green", "blue", "mauve", "yellow", "peach", "red"];
#[rustfmt::skip]
const THEMES: [(&str, &str); 17] = [
    ("catppuccin",       "cdd6f4 a6adc8 7f849c 45475a 313244 181825 a6e3a1 89b4fa cba6f7 f9e2af fab387 f38ba8"),
    ("catppuccin-latte", "4c4f69 6c6f85 8c8fa1 bcc0cc ccd0da eff1f5 40a02b 1e66f5 8839ef df8e1d fe640b d20f39"),
    ("tokyo-night",      "c0caf5 a9b1d6 697196 414868 24283b 1a1b26 9ece6a 7aa2f7 bb9af7 e0af68 ff9e64 f7768e"),
    ("tokyo-night-day",  "3760bf 6172b0 68709a a8aecb c4c8da e1e2e7 587539 2e7de9 7847bd 8c6c3e b15c00 f52a65"),
    ("dracula",          "f8f8f2 d2d2dc 828cb4 6272a4 44475a 282a36 50fa7b 8be9fd ff79c6 f1fa8c ffb86c ff5555"),
    ("nord",             "eceff4 d8dee9 646e82 434c5e 3b4252 2e3440 a3be8c 81a1c1 b48ead ebcb8b d08770 bf616a"),
    ("gruvbox",          "ebdbb2 d5c4a1 a89984 504945 3c3836 282828 b8bb26 83a598 d3869b fabd2f fe8019 fb4934"),
    ("gruvbox-light",    "3c3836 504945 7c6f64 d5c4a1 ebdbb2 fbf1c7 79740e 076678 8f3f71 b57614 af3a03 9d0006"),
    ("one-dark",         "abb2bf 969ca8 737a87 3e4451 2c313a 282c34 98c379 61afef c678dd e5c07b d19a66 e06c75"),
    ("one-light",        "383a42 686b77 686b77 e5e5e6 f0f0f1 fafafa 50a14f 4078f2 a626a4 c18401 986801 e45649"),
    ("solarized",        "93a1a1 839496 657b83 586e75 073642 002b36 859900 268bd2 d33682 b58900 cb4b16 dc322f"),
    ("solarized-light",  "657b83 839496 586e75 93a1a1 eee8d5 fdf6e3 859900 268bd2 d33682 b58900 cb4b16 dc322f"),
    ("kanagawa",         "dcd7ba c8c3aa 87867d 363646 2a2a37 1f1f28 76946a 7e9cd8 957fb8 c0a36e ffa066 c34043"),
    ("kanagawa-lotus",   "545464 43436c 8a8980 c9cbd1 dcd5ac f2ecbc 6f894e 4d699b 624c83 77713f cc6d00 c84053"),
    ("rose-pine",        "e0def4 c8c5dc 908caa 26233a 1f1d2e 191724 31748f 31748f c4a7e7 f6c177 ea9a97 eb6f92"),
    ("rose-pine-dawn",   "464261 797593 797593 fffaf3 f2e9e1 faf4ed 286983 286983 907aa9 ea9d34 d7827e b4637a"),
    ("vesper",           "ffffff a0a0a0 7e7e7e 282828 232323 1a1a1a 99ffe4 b0b0b0 ffd1a8 ffc799 ffc799 ff8080"),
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
    read(&config_path())
        .is_some_and(|config| config.lines().any(|line| line.contains(text) && !line.trim_start().starts_with('#')))
}

/// A color as herdr's config takes it, or None for a named one or none: those are the terminal's own.
fn rgb(value: &str) -> Option<Rgb> {
    let value = value.trim().to_lowercase();
    let digits = value.strip_prefix('#').unwrap_or(&value);
    if digits.bytes().all(|b| b.is_ascii_hexdigit()) {
        let hex = |text: &str| u8::from_str_radix(text, 16).ok();
        if digits.len() == 6 {
            return Some((hex(&digits[..2])?, hex(&digits[2..4])?, hex(&digits[4..])?));
        }
        if digits.len() == 3 && value.starts_with('#') {
            return Some((hex(&digits[..1])? * 17, hex(&digits[1..2])? * 17, hex(&digits[2..])? * 17));
        }
    }
    let mut parts = value.strip_prefix("rgb(")?.strip_suffix(')')?.split(',').map(|part| part.trim().parse::<u8>().ok());
    let color = (parts.next()??, parts.next()??, parts.next()??);
    parts.next().is_none().then_some(color)
}

/// The color of each of TOKENS, or None with herdr's theme `terminal`: only the terminal knows those.
fn colors(found: &Settings) -> Option<[Rgb; 12]> {
    let get = |name: &str| found.get(name).and_then(|value| value.as_deref()).filter(|value| !value.is_empty());
    let auto = get("theme.auto_switch") == Some("true");
    // Which of the two is on isn't in the config: most terminals are dark.
    let name = get(if auto { "theme.dark_name" } else { "theme.name" }).unwrap_or("catppuccin");
    let name = name.to_lowercase().replace([' ', '_'], "-");
    let name = alias(&name);
    if name == "terminal" {
        return None;
    }
    let theme = THEMES.iter().find(|(known, _)| *known == name).unwrap_or(&THEMES[0]).1;
    let mut colors = [(0, 0, 0); 12];
    for ((color, own), token) in colors.iter_mut().zip(theme.split(' ')).zip(TOKENS) {
        let custom = |table: &str| get(&format!("{table}{token}")).and_then(rgb);
        *color = (if auto { custom("theme.custom.dark.") } else { None })
            .or_else(|| custom("theme.custom."))
            .or_else(|| rgb(own))
            .unwrap_or_default();
    }
    Some(colors)
}

fn now() -> Settings {
    settings(&read(&config_path()).unwrap_or_default())
}

fn palette_of(found: &Settings) -> Palette {
    match colors(found) {
        None => OWN,
        Some([text, _, dim, off, track, ink, green, blue, pink, yellow, orange, red]) => {
            Palette { text, dim, off, track, ink, green, blue, pink, yellow, orange, red }
        }
    }
}

/// What to draw in: the colors of herdr's theme, from the settings in its config.
pub fn palette() -> Palette {
    palette_of(&now())
}

/// For sidebar.sh: the theme's red and yellow, as herdr's sidebar takes a color only as #rrggbb.
pub fn for_sidebar() -> String {
    let colors = colors(&now()).or_else(|| colors(&Settings::new())).unwrap_or_default();
    format!("{} {}", hex(colors[11]), hex(colors[9]))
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
const CLAUDE_NAME: &str = "co-herdr, as herdr's theme";

fn claude_theme(found: &Settings) -> String {
    let Palette { blue, orange, ink, .. } = palette_of(found);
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
    crate::home().join(".claude/themes/co-herdr-theme.json")
}

fn is_ours(file: &Path) -> bool {
    let theme = fs::read_to_string(file).ok().and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok());
    theme.is_some_and(|theme| theme["name"] == CLAUDE_NAME)
}

/// Keep a file of the user's that has the same name, never over an earlier one.
fn set_aside(file: &Path) -> std::io::Result<()> {
    let mut kept = file.with_extension("json.before-co-herdr");
    let mut n = 1;
    while kept.symlink_metadata().is_ok() {
        n += 1;
        kept = file.with_extension(format!("json.before-co-herdr.{n}"));
    }
    fs::rename(file, kept)
}

/// For agents/claude.sh: writes that file, with the accent of herdr's theme, unless it's as it should be.
pub fn dress_claude() -> std::io::Result<()> {
    let (file, theme) = (claude_file(), claude_theme(&now()) + "\n");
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

/// The same for a pane, after the user changes herdr's theme: only if some session has used the
/// file, and not one of the user's. It can't tell whether one still does, so it goes on after
/// `Message color` is off, for the sessions that are open.
pub fn keep_claude_dressed() {
    if is_ours(&claude_file()) {
        let _ = dress_claude();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_colors_are_those_of_herdrs_theme() {
        let red = |config| {
            let (r, g, b) = palette_of(&settings(config)).red;
            format!("{r:02x}{g:02x}{b:02x}")
        };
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
    fn the_users_messages_stand_out_in_every_theme() {
        for (name, _) in THEMES {
            let found = settings(&format!("[theme]\nname = \"{name}\""));
            let Palette { blue, orange, ink, .. } = palette_of(&found);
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
        let theme = |config| claude_theme(&settings(config));
        assert!(theme("[theme]\nname = \"nord\"").contains(r##""claude": "#81a1c1""##));
        assert!(theme("[theme]\nname = \"nord\"\n[theme.custom]\npanel_bg = \"reset\"").contains(r#""base": "dark""#));
        assert!(theme("[theme]\nname = \"tokyo-day\"").contains(r#""base": "light""#));
        assert!(theme("[theme]\nname = \"terminal\"").contains(r#""base": "dark""#));
        assert!(theme("[theme]\nauto_switch = true\nlight_name = \"latte\"").contains(r#""base": "dark""#));
    }
}
