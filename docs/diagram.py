#!/usr/bin/env python3
"""Draws the README's diagram, for light and for dark: docs/diagram.py writes docs/pictures/how-*.svg."""
import os

THEMES = {
    'light': {'text': '#1f2328', 'dim': '#59636e', 'line': '#818b98', 'box': '#f6f8fa', 'you': '#0969da', 'coord': '#8250df',
              'lead': '#bc4c00', 'done': '#1a7f37'},
    'dark': {'text': '#f0f6fc', 'dim': '#9198a1', 'line': '#656c76', 'box': '#151b23', 'you': '#89b4fa', 'coord': '#cba6f7',
             'lead': '#fab387', 'done': '#a6e3a1'},
}
WIDTH, HEIGHT = 616, 682
# The task, its pull request, how many workers its lead has, and the middle and the width of its column.
LEADS = [('login timeout', '#42', 0, 84, 160), ('CSV export', '#43', 3, 308, 268), ('signup errors', '#41', 0, 532, 160)]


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

    left, right = LEADS[0][3], LEADS[-1][3]
    path(f'M{middle} 214V262M{left} 262V250Q{left} 242 {left + 8} 242H{right - 8}Q{right} 242 {right} 250V262')
    for task, pull, workers, x, width in LEADS:
        edge = x - width // 2
        arrow(x, 252, 276)
        # The frame is the branch. The lead and its workers share it.
        box(edge, 282, width, 200 if workers else 126, 'line')
        text(x, 309, task, 'text', 17)
        text(x, 332, 'own branch', 'dim', 17)
        box(x - 60, 346, 120, 48, 'lead')
        text(x, 377, 'lead', 'lead', 22, True)
        if workers:
            path(f'M{x} 394V424M{x - 86} 424V416Q{x - 86} 408 {x - 78} 408H{x + 78}Q{x + 86} 408 {x + 86} 416V424')
            for at in (x - 86, x, x + 86):
                box(at - 39, 424, 78, 44, 'lead')
                text(at, 452, 'worker', 'text', 17)
        arrow(x, 488 if workers else 414, 522)
        box(edge, 528, width, 66, 'line')
        text(x, 555, f'PR {pull}', 'text', 18, True)
        text(x, 580, 'review ✓ CI ✓', 'done', 17)
        arrow(x, 600, 624)
    box(4, 630, WIDTH - 8, 44, 'done')
    text(middle, 658, 'merged by you, or by the coordinator', 'text')
    return (f'<svg xmlns="http://www.w3.org/2000/svg" width="{WIDTH}" height="{HEIGHT}" viewBox="0 0 {WIDTH} {HEIGHT}" '
            f'font-family="ui-monospace, SFMono-Regular, Menlo, Consolas, monospace">\n' + '\n'.join(out) + '\n</svg>\n')


for theme, colors in THEMES.items():
    with open(f'{os.path.dirname(os.path.realpath(__file__))}/pictures/how-{theme}.svg', 'w', encoding='utf-8') as file:
        file.write(draw(colors))
