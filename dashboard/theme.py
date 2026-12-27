"""The colors of herdr's theme, for the dashboard's panes.

herdr tells no program its theme, so this reads herdr's config file, and knows the colors of
herdr's own themes. They are from src/app/state.rs of herdr 0.9.5 (Apache-2.0).
Standard library only.
"""
import os
import re

TOKENS = ('text', 'subtext0', 'overlay1', 'surface1', 'surface0', 'panel_bg',
          'green', 'blue', 'mauve', 'yellow', 'peach', 'red')
THEMES = {
    'catppuccin':      'cdd6f4 a6adc8 7f849c 45475a 313244 181825 a6e3a1 89b4fa cba6f7 f9e2af fab387 f38ba8',
    'catppuccin-latte':'4c4f69 6c6f85 8c8fa1 bcc0cc ccd0da eff1f5 40a02b 1e66f5 8839ef df8e1d fe640b d20f39',
    'tokyo-night':     'c0caf5 a9b1d6 697196 414868 24283b 1a1b26 9ece6a 7aa2f7 bb9af7 e0af68 ff9e64 f7768e',
    'tokyo-night-day': '3760bf 6172b0 68709a a8aecb c4c8da e1e2e7 587539 2e7de9 7847bd 8c6c3e b15c00 f52a65',
    'dracula':         'f8f8f2 d2d2dc 828cb4 6272a4 44475a 282a36 50fa7b 8be9fd ff79c6 f1fa8c ffb86c ff5555',
    'nord':            'eceff4 d8dee9 646e82 434c5e 3b4252 2e3440 a3be8c 81a1c1 b48ead ebcb8b d08770 bf616a',
    'gruvbox':         'ebdbb2 d5c4a1 a89984 504945 3c3836 282828 b8bb26 83a598 d3869b fabd2f fe8019 fb4934',
    'gruvbox-light':   '3c3836 504945 7c6f64 d5c4a1 ebdbb2 fbf1c7 79740e 076678 8f3f71 b57614 af3a03 9d0006',
    'one-dark':        'abb2bf 969ca8 737a87 3e4451 2c313a 282c34 98c379 61afef c678dd e5c07b d19a66 e06c75',
    'one-light':       '383a42 686b77 686b77 e5e5e6 f0f0f1 fafafa 50a14f 4078f2 a626a4 c18401 986801 e45649',
    'solarized':       '93a1a1 839496 657b83 586e75 073642 002b36 859900 268bd2 d33682 b58900 cb4b16 dc322f',
    'solarized-light': '657b83 839496 586e75 93a1a1 eee8d5 fdf6e3 859900 268bd2 d33682 b58900 cb4b16 dc322f',
    'kanagawa':        'dcd7ba c8c3aa 87867d 363646 2a2a37 1f1f28 76946a 7e9cd8 957fb8 c0a36e ffa066 c34043',
    'kanagawa-lotus':  '545464 43436c 8a8980 c9cbd1 dcd5ac f2ecbc 6f894e 4d699b 624c83 77713f cc6d00 c84053',
    'rose-pine':       'e0def4 c8c5dc 908caa 26233a 1f1d2e 191724 31748f 31748f c4a7e7 f6c177 ea9a97 eb6f92',
    'rose-pine-dawn':  '464261 797593 797593 fffaf3 f2e9e1 faf4ed 286983 286983 907aa9 ea9d34 d7827e b4637a',
    'vesper':          'ffffff a0a0a0 7e7e7e 282828 232323 1a1a1a 99ffe4 b0b0b0 ffd1a8 ffc799 ffc799 ff8080',
}
# herdr's other names for them, as in its src/config/theme.rs.
ALIASES = {'catppuccin-mocha': 'catppuccin', 'latte': 'catppuccin-latte', 'light': 'catppuccin-latte',
           'tokyonight': 'tokyo-night', 'tokyo-day': 'tokyo-night-day', 'tokyonight-day': 'tokyo-night-day',
           'gruvbox-dark': 'gruvbox', 'onedark': 'one-dark', 'onelight': 'one-light', 'solarized-dark': 'solarized',
           'lotus': 'kanagawa-lotus', 'rosepine': 'rose-pine', 'rosepine-dawn': 'rose-pine-dawn', 'dawn': 'rose-pine-dawn'}


def config_path():
    """As in sidebar.sh."""
    folder = os.environ.get('XDG_CONFIG_HOME') or os.path.join(os.path.expanduser('~'), '.config')
    return os.environ.get('HERDR_CONFIG_PATH') or os.path.join(folder, 'herdr/config.toml')


def settings(path):
    """The config's plain settings by their full name, as {'theme.name': 'nord'}. Python has a TOML
    reader only since 3.11, and strings and true are all this needs: any other value is None."""
    found, table = {}, ''
    try:
        with open(path, encoding='utf-8', errors='replace') as f:
            lines = f.read().splitlines()
    except OSError:
        return found
    for line in lines:
        head = re.match(r'\s*\[\s*([\w.-]+)\s*\]\s*(#.*)?$', line)
        pair = re.match(r'\s*([\w.-]+)\s*=\s*(.*)$', line)
        if head:
            table = head[1] + '.'
        elif re.match(r'\s*\[\[', line):
            table = '[].'  # a list of tables: nothing here is looked at
        elif pair:
            value = re.match(r'(?:"([^"\\]*)"|\'([^\']*)\'|(true|false))\s*(?:#.*)?$', pair[2])
            found[table + pair[1]] = next((v for v in value.groups() if v is not None), None) if value else None
    return found


def mentions(text):
    """Whether herdr's config has that text, other than in a comment."""
    try:
        with open(config_path(), encoding='utf-8', errors='replace') as f:
            return any(text in line for line in f if not line.lstrip().startswith('#'))
    except OSError:
        return False


def rgb(value):
    """A color as herdr's config takes it, or None for a named one or none: those are the terminal's own."""
    value = (value or '').strip().lower()
    if re.fullmatch('#?[0-9a-f]{6}', value):
        return tuple(bytes.fromhex(value[-6:]))
    if re.fullmatch('#[0-9a-f]{3}', value):
        return tuple(int(c, 16) * 17 for c in value[1:])
    parts = re.fullmatch(r'rgb\(\s*(\d+)\s*,\s*(\d+)\s*,\s*(\d+)\s*\)', value)
    parts = tuple(int(p) for p in parts.groups()) if parts else (256,)
    return parts if max(parts) < 256 else None


def colors(found):
    """The color of each of TOKENS, or None with herdr's theme `terminal`: only the terminal knows those."""
    name = found.get('theme.name') or 'catppuccin'
    auto = found.get('theme.auto_switch') == 'true'
    if auto:  # which of the two is on isn't in the config: most terminals are dark
        name = found.get('theme.dark_name') or 'catppuccin'
    name = re.sub('[ _]', '-', name.lower())
    name = ALIASES.get(name, name)
    if name == 'terminal':
        return None
    theme = dict(zip(TOKENS, map(rgb, THEMES.get(name, THEMES['catppuccin']).split())))
    for table in ('theme.custom.',) + (('theme.custom.dark.',) if auto else ()):
        theme.update({t: c for t in TOKENS for c in [rgb(found.get(table + t))] if c})
    return theme


if __name__ == '__main__':  # for sidebar.sh: herdr's sidebar takes a color only as #rrggbb
    now = colors(settings(config_path())) or colors({})
    print(*('#%02x%02x%02x' % now[name] for name in ('red', 'yellow')))
