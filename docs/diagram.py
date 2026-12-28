#!/usr/bin/env python3
"""Draws the README's diagram, for light and for dark: docs/diagram.py writes docs/pictures/how-*.svg."""
import os

THEMES = {
    'light': {'text': '#1f2328', 'dim': '#59636e', 'line': '#818b98', 'box': '#f6f8fa', 'you': '#0969da', 'coord': '#8250df',
              'lead': '#bc4c00', 'done': '#1a7f37'},
    'dark': {'text': '#f0f6fc', 'dim': '#9198a1', 'line': '#656c76', 'box': '#151b23', 'you': '#89b4fa', 'coord': '#cba6f7',
             'lead': '#fab387', 'done': '#a6e3a1'},
}
WIDTH, HEIGHT = 560, 652
# The branch, its pull request, and how many workers its lead has.
LEADS = [('fix-login-timeout', '#42', 0), ('feat-export-csv', '#43', 2)]


def draw(c):
    out = []

    def text(x, y, words, color='text', size=18, bold=False):
        # The width is fixed, as every computer has another monospaced font.
        out.append(f'<text x="{x:g}" y="{y}" fill="{c[color]}" font-size="{size}" text-anchor="middle" '
                   f'textLength="{len(words) * size * 0.6:.0f}" lengthAdjust="spacingAndGlyphs"'
                   f'{" font-weight=\'700\'" if bold else ""}>{words}</text>')

    def box(x, y, width, height, color):
        out.append(f'<rect x="{x}" y="{y}" width="{width}" height="{height}" rx="8" fill="{c["box"]}" stroke="{c[color]}" stroke-width="2"/>')

    def path(line):
        out.append(f'<path d="{line}" fill="none" stroke="{c["line"]}" stroke-width="2"/>')

    def arrow(x, top, bottom, up=False):
        tip, back = (top, 9) if up else (bottom, -9)
        path(f'M{x} {top}V{bottom}M{x - 6} {tip + back}L{x} {tip}L{x + 6} {tip + back}')

    def pair(x, y, first, second, colors, size, bold=False):
        # Two texts in one line, with a space between them, and x in the middle of both.
        start, step = x - (len(first) + 1 + len(second)) * size * 0.3, size * 0.6
        text(start + len(first) * step / 2, y, first, colors[0], size, bold)
        text(start + (len(first) + 1 + len(second) / 2) * step, y, second, colors[1], size)

    middle = WIDTH // 2
    box(middle - 100, 10, 200, 52, 'you')
    text(middle, 43, 'you', 'you', 22, True)
    arrow(middle - 30, 68, 126)
    arrow(middle + 30, 68, 126, up=True)
    text(middle - 124, 103, 'what you want', 'dim')
    text(middle + 154, 103, 'ready, or a question', 'dim')

    box(middle - 220, 132, 440, 82, 'coord')
    text(middle, 165, 'coordinator', 'coord', 22, True)
    text(middle, 195, 'splits it up, checks the results', 'text')

    left, right = centers = [140, 420]
    path(f'M{middle} 214V242M{left} 262V250Q{left} 242 {left + 8} 242H{right - 8}Q{right} 242 {right} 250V262')
    for x, (branch, pull, workers) in zip(centers, LEADS):
        arrow(x, 252, 276)
        # The frame is the branch. The lead and its workers share it.
        box(x - 132, 282, 264, 186 if workers else 110, 'line')
        pair(x, 312, 'branch', branch, ('dim', 'text'), 16)
        box(x - 66, 328, 132, 48, 'lead')
        text(x, 359, 'lead', 'lead', 22, True)
        if workers:
            path(f'M{x} 376V390M{x - 62} 406V398Q{x - 62} 390 {x - 54} 390H{x + 54}Q{x + 62} 390 {x + 62} 398V406')
            for at in (x - 62, x + 62):
                box(at - 54, 406, 108, 46, 'lead')
                text(at, 435, 'worker', 'text')
        arrow(x, 474 if workers else 398, 508)
        box(x - 132, 514, 264, 50, 'line')
        pair(x, 545, f'PR {pull}', 'review ✓ CI ✓', ('text', 'done'), 17, True)
        arrow(x, 570, 594)
    box(8, 600, WIDTH - 16, 44, 'done')
    text(middle, 628, 'merged by you, or by the coordinator', 'text')
    return (f'<svg xmlns="http://www.w3.org/2000/svg" width="{WIDTH}" height="{HEIGHT}" viewBox="0 0 {WIDTH} {HEIGHT}" '
            f'font-family="ui-monospace, SFMono-Regular, Menlo, Consolas, monospace">\n' + '\n'.join(out) + '\n</svg>\n')


for theme, colors in THEMES.items():
    with open(f'{os.path.dirname(os.path.realpath(__file__))}/pictures/how-{theme}.svg', 'w', encoding='utf-8') as file:
        file.write(draw(colors))
