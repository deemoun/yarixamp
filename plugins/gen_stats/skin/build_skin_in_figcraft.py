#!/usr/bin/env python3
"""Listening Stats' window skin (window.skin, plugins/SDK.md) as editable FigCraft vectors.

The plug-in family look: keys for the list (Tracks, Artists, Stations) and the period (3 days, Week, Month), a chart
of listening time (solid amber columns on a faint grid, not LED segments: nothing here should look like a slider),
the Top 10 under smoked glass (the first with its cover big, the rest with a small one, a level bar and a play key)
and the period's total. Each period has its own set of columns (wide for a week, narrow for a month); the plug-in
shows one, fills the texts, levels and covers with skin_set, places the day labels and turns play keys off
(gen_stats.swift, Layout). Drawn with the shared kit,
plugins/tools/figcraft_skin.py; FigCraft must run with local automation and a write root for the output:

  /Applications/FigCraft.app/Contents/MacOS/FigCraft --control 19876 \\
      --automation-read-root <repo> --automation-write-root <repo>/plugins/gen_stats/skin
  python3 build_skin_in_figcraft.py [--preview <folder in a write root>] [--stage <write root>]
"""
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[1] / "tools"))
from figcraft_skin import AMBER, DIM, LABEL, build, chassis, close_key, close_rect, f, hline, key, sheet, skin_doc, svg, text, vline, well  # noqa: E402

NAME = "YarixAmp Listening Stats"
W, H = 275, 319  # the playlist's height steps: 58 + 29·n
TITLE = "LISTENING STATS"
KEY_TEXT = 6.2

# Layout (1x points); gen_stats.swift's Layout holds the chart's numbers too
KEYS = [  # setting, value, label, rect
    ("view", "Tracks", "TRACKS", (6, 19, 42, 12)), ("view", "Artists", "ARTISTS", (50, 19, 42, 12)),
    ("view", "Stations", "STATIONS", (94, 19, 46, 12)),
    ("period", "3 days", "3 DAYS", (155, 19, 36, 12)), ("period", "Week", "WEEK", (193, 19, 36, 12)),
    ("period", "Month", "MONTH", (231, 19, 38, 12)),
]
CHART = (6, 35, 263, 76)
CHART_Y, BAR_H = 39, 58
# Per period: id prefix, columns, column width, pitch (gen_stats.swift Layout.columns)
SETS = [("days", 12, 14, 20), ("week", 7, 26, 36), ("month", 30, 6, 8)]
TICKS, TICK_Y, TICK_W, TICK_H = 7, 100, 34, 7
LIST = (6, 114, 263, 189)  # 4 under the last row as over the first
HERO_ART = (10, 118, 32, 32)  # its frame 2 clear of the divider
HERO_NAME, HERO_DETAIL = (48, 118, 196, 11), (48, 130, 196, 8)  # the detail cut by the plug-in before the value
HERO_BAR, HERO_VALUE = (48, 143, 196, 4), (150, 130, 94, 8)  # the bars run to the play key, their values above them
PLAY_W, PLAY_H = 17, 14
HERO_PLAY = (248, 127)
DIVIDER_Y = 154.5
ROWS, ROW_Y, ROW_H = 9, 157, 16
ROW_BAR_W, ROW_BAR_H = 216, 3
ROW_VALUE = (180, 1, 64, 8)  # x, y in the row, w, h: on the name's line
TOTAL = (6, 306, 263, 10)
CLOSE = close_rect(W)


def row_y(r):
    """Row r of 1...9 (the 2nd to the 10th)"""
    return ROW_Y + (r - 1) * ROW_H


def chart_x(i, count, width, pitch):
    return CHART[0] + (CHART[2] - ((count - 1) * pitch + width)) // 2 + i * pitch


# The sheet under the window: the keys lit, bars lit and unlit, the play key pressed and off, the close key pressed;
# then the unfocused title bar
KEY_ON = [(0, H), (43, H), (86, H), (133, H), (170, H), (207, H)]
COLUMN_FILL = {"days": (0, H + 13), "week": (15, H + 13), "month": (42, H + 13)}
PLAY_PRESSED, PLAY_DISABLED = (49, H + 13), (67, H + 13)
CLOSE_PRESSED = (85, H + 13)
HERO_FILL, HERO_TRACK = (49, H + 30), (49, H + 35)  # under the play keys: the bars are longer than the room beside them
ROW_FILL, ROW_TRACK = (49, H + 40), (49, H + 44)
SHEET_H = H + 13 + BAR_H + 1


def column(x, y, w, h):
    """A chart column, solid: amber deepening towards the base, a light edge on top and down its left side. YarixAmp shows
    its lower part up to the level, so a tall column ends brighter than a short one"""
    gid = f"col{int(x)}_{int(y)}"
    return "\n".join([
        f'<defs><linearGradient id="{gid}" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#ffe3a3"/>'
        f'<stop offset="0.35" stop-color="#ffb224"/><stop offset="1" stop-color="#b85400"/></linearGradient></defs>',
        f'<rect x="{f(x)}" y="{f(y)}" width="{f(w)}" height="{f(h)}" fill="url(#{gid})"/>',
        vline(x, y, h, "#fff1c9", 0.5, 0.45),
        vline(x + w - 0.5, y, h, "#5a2a00", 0.5, 0.5),
    ])


def level_bar(x, y, w, h, lit):
    """A thin level bar, smooth: a dark rail, or amber brightening to the right"""
    if not lit:
        return "\n".join([f'<rect x="{f(x)}" y="{f(y)}" width="{f(w)}" height="{f(h)}" rx="{f(h / 2)}" fill="#07080a" opacity="0.85"/>',
                           hline(x + 1, y + h - 0.4, w - 2, "#5a616b", 0.4, 0.35)])
    gid = f"lvl{int(x)}_{int(y)}"
    return "\n".join([
        f'<defs><linearGradient id="{gid}" x1="0" y1="0" x2="1" y2="0"><stop offset="0" stop-color="#b85400"/>'
        f'<stop offset="0.7" stop-color="#ffb224"/><stop offset="1" stop-color="#ffe3a3"/></linearGradient></defs>',
        f'<rect x="{f(x)}" y="{f(y)}" width="{f(w)}" height="{f(h)}" rx="{f(h / 2)}" fill="url(#{gid})"/>',
        hline(x + 1, y + 0.3, w - 2, "#fff1c9", 0.4, 0.5),
    ])


def grid():
    """The chart's lines: a quarter, half and three quarters up, and the base"""
    x0, w = CHART[0] + 4, CHART[2] - 8
    out = [hline(x0, CHART_Y + BAR_H * q, w, "#ffffff", 0.4, 0.06) for q in (0.0, 0.25, 0.5, 0.75)]
    out.append(hline(x0, CHART_Y + BAR_H, w, "#000000", 0.6, 0.6))
    out.append(hline(x0, CHART_Y + BAR_H + 0.6, w, "#5a616b", 0.4, 0.45))
    return "\n".join(out)


def play_key(x, y, state):
    """A small dark key with a play triangle: up (on the background), pressed (sunk, amber) or off (faded)"""
    w, h = PLAY_W, PLAY_H
    pressed = state == "pressed"
    out = [f'<rect x="{f(x + 0.3)}" y="{f(y + 0.7)}" width="{f(w - 0.3)}" height="{f(h - 0.4)}" rx="2" fill="#000000" opacity="0.55"/>',
           f'<rect x="{f(x + 0.3)}" y="{f(y + 0.3)}" width="{f(w - 0.8)}" height="{f(h - 0.9)}" rx="2" fill="url(#{"keyPressed" if pressed else "key"})" stroke="#07080a" stroke-width="0.5"/>']
    if not pressed:
        out.append(hline(x + 2, y + 0.8, w - 4.5, "#ffffff", 0.4, 0.22))
    cx, cy = x + w / 2 - 0.2, y + h / 2 - 0.3
    color, opacity = {"up": (LABEL, 1), "pressed": (AMBER, 1), "off": (DIM, 0.45)}[state]
    if pressed:
        out.append(f'<circle cx="{f(cx)}" cy="{f(cy)}" r="4.5" fill="url(#amberHalo)"/>')
    out.append(f'<path d="M{f(cx - 2)} {f(cy - 3)}L{f(cx + 3)} {f(cy)}L{f(cx - 2)} {f(cy + 3)}Z" fill="{color}" opacity="{f(opacity)}"/>')
    return "\n".join(out)


def art_frame(x, y, s):
    """A cover's place: a dark inset square with a faint pair of beamed notes, under the picture the plug-in sends"""
    def p(u, v):
        return f"{f(x + u * s)} {f(y + v * s)}"
    heads = [(0.35, 0.69), (0.65, 0.63)]
    stem = max(0.5, s / 30)
    out = [well(x - 1, y - 1, s + 2, s + 2, r=1.6, fill="lcd", lip=False), f'<g fill="{DIM}" opacity="0.5">']
    for u, v in heads:
        out.append(f'<ellipse cx="{f(x + u * s)}" cy="{f(y + v * s)}" rx="{f(s * 0.095)}" ry="{f(s * 0.068)}" '
                   f'transform="rotate(-20 {f(x + u * s)} {f(y + v * s)})"/>')
        out.append(f'<rect x="{f(x + (u + 0.085) * s - stem)}" y="{f(y + (v - 0.38) * s)}" width="{f(stem)}" height="{f(s * 0.38)}"/>')
    # the beam joins the stem tops, slanting up to the right like the heads
    out.append(f'<path d="M{p(0.435, 0.31)}L{p(0.735, 0.25)}L{p(0.735, 0.33)}L{p(0.435, 0.39)}Z"/>')
    out.append("</g>")
    return "\n".join(out)


def background():
    out = [chassis(W, H, TITLE)]
    for _, _, label, (x, y, w, h) in KEYS:
        out.append(key(x, y, w, h, label, on=False, size=KEY_TEXT))
    out.append(vline(147.5, 20, 10, "#000000", 0.5, 0.5))
    out.append(vline(148, 20, 10, "#5a616b", 0.5, 0.3))
    out.append(well(*CHART))
    out.append(grid())
    out.append(well(*LIST))
    out.append(art_frame(*HERO_ART[:2], HERO_ART[2]))
    out.append(play_key(*HERO_PLAY, "up"))
    out.append(hline(LIST[0] + 4, DIVIDER_Y - 0.5, LIST[2] - 8, "#000000", 0.5, 0.5))
    out.append(hline(LIST[0] + 4, DIVIDER_Y, LIST[2] - 8, "#5a616b", 0.5, 0.3))
    for r in range(1, ROWS + 1):
        y = row_y(r)
        out.append(art_frame(11, y + 2, 12))  # as high as the play key, 2 apart like the keys
        out.append(play_key(248, y + 1, "up"))
    return "\n".join(out)


def sprites():
    out = []
    for (_, _, label, (_, _, w, h)), (x, y) in zip(KEYS, KEY_ON):
        out.append(key(x, y, w, h, label, on=True, size=KEY_TEXT))
    out += [column(*COLUMN_FILL[name], width, BAR_H) for name, _, width, _ in SETS]
    out += [play_key(*PLAY_PRESSED, "pressed"), play_key(*PLAY_DISABLED, "off"), close_key(*CLOSE_PRESSED, True),
            level_bar(*HERO_FILL, HERO_BAR[2], HERO_BAR[3], True), level_bar(*HERO_TRACK, HERO_BAR[2], HERO_BAR[3], False),
            level_bar(*ROW_FILL, ROW_BAR_W, ROW_BAR_H, True), level_bar(*ROW_TRACK, ROW_BAR_W, ROW_BAR_H, False)]
    return "\n".join(out)


def lit(x, y, w, h, fraction, vertical):
    """A bar as YarixAmp draws it: the rail (level bars), the lit sprite up to its level"""
    out = [] if vertical else [level_bar(x, y, w, h, False)]
    if fraction > 0:
        clip = (f'<rect x="{f(x)}" y="{f(y + h * (1 - fraction))}" width="{f(w)}" height="{f(h * fraction)}"/>' if vertical
                else f'<rect x="{f(x)}" y="{f(y)}" width="{f(w * fraction)}" height="{f(h)}"/>')
        cid = f"c{int(x)}_{int(y)}"
        sprite = column(x, y, w, h) if vertical else level_bar(x, y, w, h, True)
        out.append(f'<clipPath id="{cid}">{clip}</clipPath><g clip-path="url(#{cid})">{sprite}</g>')
    return "\n".join(out)


def preview():
    """The window as YarixAmp assembles it: Tracks over a week, a demo Top 10 (covers left empty)"""
    out = [background()]
    for (setting, value, label, (x, y, w, h)) in KEYS:
        if value in ("Tracks", "Week"):
            out.append(key(x, y, w, h, label, on=True, size=KEY_TEXT))
    week = [0.35, 0.6, 0.2, 0.8, 0.45, 1.0, 0.7]
    _, count, width, pitch = SETS[1]
    for i, (level, day) in enumerate(zip(week, ["FRI", "SAT", "SUN", "MON", "TUE", "WED", "TODAY"])):
        x = chart_x(i, count, width, pitch)
        out.append(lit(x, CHART_Y, width, BAR_H, level, True))
        out.append(text(x + width / 2, TICK_Y + 6, day, 5.5, DIM, "middle", 0.4))
    out.append(text(HERO_NAME[0], HERO_NAME[1] + 8.5, "One More Time", 9, AMBER, "start", 0.2))
    out.append(text(HERO_DETAIL[0], HERO_DETAIL[1] + 6, "Daft Punk · Discovery", 6.5, LABEL, "start", 0.2, 500))
    out.append(lit(*HERO_BAR, 1.0, False))
    out.append(text(HERO_VALUE[0] + HERO_VALUE[2], HERO_VALUE[1] + 6, "24 PLAYS · 1 H 52 MIN", 6.5, AMBER, "end", 0.2))
    demo = [("Teardrop", 18), ("La femme d'argent", 12), ("Windowlicker", 11), ("Halcyon On And On", 9), ("Porcelain", 7),
            ("Unfinished Sympathy", 6), ("Svefn-g-englar", 5), ("Roygbiv", 4), ("Smalltown Boy", 3)]
    for r, (name, plays) in enumerate(demo, 1):
        y = row_y(r)
        out.append(text(28, y + 8, name, 7, LABEL, "start", 0.2))
        out.append(lit(28, y + 11, ROW_BAR_W, ROW_BAR_H, plays / 24, False))
        out.append(text(ROW_VALUE[0] + ROW_VALUE[2], y + 7.5, f"{plays} PLAYS", 6.5, AMBER, "end", 0.2))
    out.append(text(W / 2, TOTAL[1] + 7.5, "WEEK · 14 H 20 MIN · 212 PLAYS", 7, AMBER, "middle", 0.4))
    return svg(W, H, "\n".join(out))


def skin_json():
    controls = []
    for (setting, value, _, rect), on in zip(KEYS, KEY_ON):
        controls.append({"type": "choice", "setting": setting, "value": value, "rect": list(rect), "on": list(on), "pressed": list(on)})

    def label(id, rect, color, size, align="left", bold=True, initial=""):
        controls.append({"type": "text", "id": id, "rect": list(rect), "color": color, "size": size, "bold": bold,
                         "align": align, "text": initial})

    for name, count, width, pitch in SETS:
        for i in range(count):
            controls.append({"type": "bar", "id": f"{name}{i}", "rect": [chart_x(i, count, width, pitch), CHART_Y, width, BAR_H],
                             "fill": list(COLUMN_FILL[name])})
    for i in range(TICKS):  # the plug-in places them under their columns
        label(f"tick{i}", (CHART[0] + i * TICK_W, TICK_Y, TICK_W, TICK_H), DIM, 5.5, "center")
    controls.append({"type": "image", "id": "art0", "rect": list(HERO_ART)})
    label("name0", HERO_NAME, AMBER, 9)
    label("detail0", HERO_DETAIL, LABEL, 6.5, bold=False)
    controls.append({"type": "bar", "id": "bar0", "rect": list(HERO_BAR), "fill": list(HERO_FILL), "track": list(HERO_TRACK)})
    label("value0", HERO_VALUE, AMBER, 6.5, "right")
    controls.append({"type": "button", "id": "play0", "title": "Play the first", "rect": [*HERO_PLAY, PLAY_W, PLAY_H],
                     "pressed": list(PLAY_PRESSED), "disabled": list(PLAY_DISABLED)})
    for r in range(1, ROWS + 1):
        y = row_y(r)
        controls.append({"type": "image", "id": f"art{r}", "rect": [11, y + 2, 12, 12]})
        label(f"name{r}", (28, y + 1, ROW_BAR_W, 8), LABEL, 7)  # to the row's end: the plug-in cuts it before its value
        controls.append({"type": "bar", "id": f"bar{r}", "rect": [28, y + 11, ROW_BAR_W, ROW_BAR_H],
                         "fill": list(ROW_FILL), "track": list(ROW_TRACK)})
        label(f"value{r}", (ROW_VALUE[0], y + ROW_VALUE[1], ROW_VALUE[2], ROW_VALUE[3]), AMBER, 6.5, "right")
        controls.append({"type": "button", "id": f"play{r}", "title": f"Play number {r + 1}", "rect": [248, y + 1, PLAY_W, PLAY_H],
                         "pressed": list(PLAY_PRESSED), "disabled": list(PLAY_DISABLED)})
    label("total", TOTAL, AMBER, 7, "center")
    controls.append({"type": "close", "rect": list(CLOSE), "pressed": list(CLOSE_PRESSED)})
    assert len(controls) <= 200, len(controls)
    return skin_doc(NAME, (W, H), controls, SHEET_H)


if __name__ == "__main__":
    build(NAME, HERE, (W, H), SHEET_H, preview(), sheet(W, SHEET_H, background() + "\n" + sprites(), TITLE), skin_json(), __doc__)
