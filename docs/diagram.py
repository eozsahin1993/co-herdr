#!/usr/bin/env python3
"""Draws the README's diagram, for light and for dark: docs/diagram.py writes docs/pictures/how-*.svg."""
import os

THEMES = {
    'light': {'text': '#1f2328', 'dim': '#59636e', 'line': '#818b98', 'box': '#f6f8fa', 'you': '#0969da', 'coord': '#8250df',
              'lead': '#bc4c00', 'done': '#1a7f37'},
    'dark': {'text': '#f0f6fc', 'dim': '#9198a1', 'line': '#656c76', 'box': '#151b23', 'you': '#89b4fa', 'coord': '#cba6f7',
             'lead': '#fab387', 'done': '#a6e3a1'},
}
WIDTH, HEIGHT = 640, 640
LEADS = [('fix-login-timeout', '#42'), ('feat-export-csv', '#43'), ('fix-signup-errors', '#41')]


def draw(c):
    out = []

    def text(x, y, words, color='text', size=18, bold=False):
        # The width is fixed, as every computer has another monospaced font.
        out.append(f'<text x="{x}" y="{y}" fill="{c[color]}" font-size="{size}" text-anchor="middle" '
                   f'textLength="{len(words) * size * 0.6:.0f}" lengthAdjust="spacingAndGlyphs"'
                   f'{" font-weight=\'700\'" if bold else ""}>{words}</text>')

    def box(x, y, width, height, color):
        out.append(f'<rect x="{x}" y="{y}" width="{width}" height="{height}" rx="8" fill="{c["box"]}" stroke="{c[color]}" stroke-width="2"/>')

    def arrow(x, top, bottom, up=False):
        tip, back = (top, 9) if up else (bottom, -9)
        out.append(f'<path d="M{x} {top}V{bottom}M{x - 6} {tip + back}L{x} {tip}L{x + 6} {tip + back}" fill="none" stroke="{c["line"]}" stroke-width="2"/>')

    box(220, 10, 200, 52, 'you')
    text(320, 43, 'you', 'you', 22, True)
    arrow(290, 68, 126)
    arrow(350, 68, 126, up=True)
    text(166, 103, 'what you want', 'dim')
    text(494, 103, 'ready, or a question', 'dim')

    box(100, 132, 440, 82, 'coord')
    text(320, 165, 'coordinator', 'coord', 22, True)
    text(320, 195, 'splits it up, checks the results', 'text')

    centers = [108, 320, 532]
    out.append(f'<path d="M320 214V242M{centers[0]} 262V250Q{centers[0]} 242 {centers[0] + 8} 242H{centers[2] - 8}Q{centers[2]} 242 {centers[2]} 250V262" '
               f'fill="none" stroke="{c["line"]}" stroke-width="2"/>')
    for x, (name, pull) in zip(centers, LEADS):
        arrow(x, 242 if x == 320 else 252, 276)
        box(x - 100, 282, 200, 112, 'lead')
        text(x, 316, 'lead', 'lead', 22, True)
        text(x, 346, name, 'text', 17)
        text(x, 375, 'its own branch', 'dim', 17)
        arrow(x, 400, 434)
        box(x - 100, 440, 200, 82, 'line')
        text(x, 472, f'pull request {pull}'.replace('pull request', 'PR'), 'text', 20, True)
        text(x, 502, 'review ✓  CI ✓', 'done', 17)
        arrow(x, 528, 562)
    box(8, 568, 624, 60, 'done')
    text(320, 605, 'merged by you, or by the coordinator', 'text', 20)
    return (f'<svg xmlns="http://www.w3.org/2000/svg" width="{WIDTH}" height="{HEIGHT}" viewBox="0 0 {WIDTH} {HEIGHT}" '
            f'font-family="ui-monospace, SFMono-Regular, Menlo, Consolas, monospace">\n' + '\n'.join(out) + '\n</svg>\n')


for theme, colors in THEMES.items():
    with open(f'{os.path.dirname(os.path.realpath(__file__))}/pictures/how-{theme}.svg', 'w', encoding='utf-8') as file:
        file.write(draw(colors))
