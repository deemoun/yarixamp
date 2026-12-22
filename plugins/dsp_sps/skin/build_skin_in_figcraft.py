#!/usr/bin/env python3
"""Signal Processing Studio's window skin (window.skin, plugins/SDK.md) as editable FigCraft vectors.

Winamp's SPS window, remastered in the plug-in family look: the preset's name in an amber display, four vertical
sliders with the preset's labels above, below and under them (the plug-in fills them with skin_text), and the keys:
Enable, the previous and next preset, Triggers 1-4 and the list of presets. Drawn with the shared kit,
plugins/tools/figcraft_skin.py; FigCraft must run with local automation and a write root for the output:

  /Applications/FigCraft.app/Contents/MacOS/FigCraft --control 19876 \\
      --automation-read-root <repo> --automation-write-root <repo>/plugins/dsp_sps/skin
  python3 build_skin_in_figcraft.py [--preview <folder in a write root>] [--stage <write root>]
"""
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[1] / "tools"))
from figcraft_skin import AMBER, DIM, LABEL, build, chassis, close_key, close_rect, f, hline, key, screw, sheet, skin_doc, svg, text, vline, well  # noqa: E402

NAME = "YarixAmp Signal Processing Studio"
W, H = 275, 116
TITLE = "SIGNAL PROCESSING STUDIO"  # the nameplate

# Layout (1x points). skin.json and the plug-in read these places; the plug-in moves the slider columns
# (Preset.Layout in dsp_sps+Presets.swift), so a slider's groove is a sprite, not part of the background.
LCD = (6, 18, 205, 16)
PRESET_TEXT = (10, 20, 197, 12)
SLIDERS = (6, 37, 205, 73)
COLUMN_W = 51                     # four columns across the slider well
SLIDER_W, SLIDER_Y, SLIDER_H = 11, 48, 40
TOP_Y, BOTTOM_Y, NAME_Y = 40, 89, 98
SEGMENTS = 12
PANEL = (214, 18, 56, 92)
KEYS = [  # setting, label, rect
    ("enabled", "ENABLE", (218, 22, 48, 12)),
    ("prev", "PREV", (218, 38, 23, 12)), ("next", "NEXT", (243, 38, 23, 12)),
    ("trig1", "1", (218, 66, 23, 12)), ("trig2", "2", (243, 66, 23, 12)),
    ("trig3", "3", (218, 80, 23, 12)), ("trig4", "4", (243, 80, 23, 12)),
    ("presets", "PRESETS", (218, 96, 48, 12)),
]
KEY_TEXT = 6.4
CLOSE = close_rect(W)

# The sheet under the window: slider pieces, the keys lit, the close key pressed; then the unfocused title bar
THUMB = (0, H, SLIDER_W, 7)
THUMB_PRESSED = (SLIDER_W, H)
FILL = (2 * SLIDER_W + 2, H)
TRACK = (250, H)
KEY_ON = [(36, H), (86, H), (111, H), (136, H), (161, H), (186, H), (211, H), (36, H + 14)]
KEY_DISABLED = {"trig1": (86, H + 14), "trig2": (111, H + 14), "trig3": (136, H + 14), "trig4": (161, H + 14)}
CLOSE_PRESSED = (238, H)
SHEET_H = H + SLIDER_H


def column_x(i):
    return SLIDERS[0] + i * COLUMN_W


def slider_x(i):
    return column_x(i) + (COLUMN_W - SLIDER_W) // 2


def track(x, y, lit):
    """The vertical groove and its LED segments, at the origin of a slider rect; lit from the bottom up"""
    gx, gy, gw, gh = x + 2.5, y, 6, SLIDER_H
    out = [f'<rect x="{f(gx)}" y="{f(gy)}" width="{f(gw)}" height="{f(gh)}" rx="1.6" fill="url(#groove)"/>',
           vline(gx + gw, gy + 1.5, gh - 3, "#4a515b", 0.5, 0.6)]
    step = (gh - 2) / SEGMENTS
    for i in range(SEGMENTS):
        sx, sy, sw, sh = gx + 1, gy + 1 + i * step + 0.45, gw - 2, step - 0.9
        if lit:
            out.append(f'<rect x="{f(sx - 0.6)}" y="{f(sy - 0.6)}" width="{f(sw + 1.2)}" height="{f(sh + 1.2)}" rx="1" fill="#ff8a00" opacity="0.28"/>')
            out.append(f'<rect x="{f(sx)}" y="{f(sy)}" width="{f(sw)}" height="{f(sh)}" rx="0.5" fill="url(#segOn)"/>')
            out.append(hline(sx + 0.4, sy + 0.4, sw - 0.8, "#fff6dc", 0.5, 0.85))
        else:
            out.append(f'<rect x="{f(sx)}" y="{f(sy)}" width="{f(sw)}" height="{f(sh)}" rx="0.5" fill="url(#segOff)"/>')
            out.append(hline(sx + 0.4, sy + 0.3, sw - 0.8, "#6b5326", 0.4, 0.35))
    return "\n".join(out)


def thumb(x, y, pressed):
    """A slider cap lying across the groove, grip lines along it; centred on the groove, its shadow falls straight down"""
    w, h = THUMB[2], THUMB[3]
    out = [f'<rect x="{f(x + 0.5)}" y="{f(y + 1)}" width="{f(w - 1)}" height="{f(h - 0.6)}" rx="1.4" fill="#000000" opacity="0.5"/>',
           f'<rect x="{f(x + 0.5)}" y="{f(y + 0.3)}" width="{f(w - 1)}" height="{f(h - 1)}" rx="1.4" fill="url(#{"capPressed" if pressed else "cap"})" stroke="#0a0b0d" stroke-width="0.5"/>',
           hline(x + 1.5, y + 0.8, w - 3, "#ffffff", 0.5, 0.9)]
    for gy in (y + 2.4, y + 3.4, y + 4.4):
        out.append(hline(x + 2.5, gy, w - 5, "#2a2d33" if not pressed else "#5a3407", 0.45, 0.85))
        out.append(hline(x + 2.5, gy + 0.45, w - 5, "#ffffff", 0.3, 0.5))
    return "\n".join(out)


def background():
    out = [chassis(W, H, TITLE), well(*LCD), well(*SLIDERS)]
    for x in (9.5, 207.5):
        out.append(screw(x, 40.5, 1.1))
        out.append(screw(x, 106.5, 1.1))
    # the keys
    out.append(well(*PANEL))
    for _, label, (x, y, w, h) in KEYS:
        out.append(key(x, y, w, h, label, on=False, size=KEY_TEXT))
    out.append(hline(219, 55, 46, "#000000", 0.5, 0.5))
    out.append(hline(219, 55.5, 46, "#5a616b", 0.5, 0.35))
    out.append(text(242, 63, "TRIGGERS", 5.6, DIM, "middle", 0.9))
    return "\n".join(out)


def sprites():
    out = [thumb(*THUMB[:2], False), thumb(*THUMB_PRESSED, True), track(*FILL, lit=True), track(*TRACK, lit=False)]
    for (_, label, (_, _, w, h)), (x, y) in zip(KEYS, KEY_ON):
        out.append(key(x, y, w, h, label, on=True, size=KEY_TEXT))
    for setting, label, (_, _, w, h) in KEYS:
        if setting in KEY_DISABLED:
            out.append(key(*KEY_DISABLED[setting], w, h, label, on=False, size=KEY_TEXT, disabled=True))
    out.append(close_key(*CLOSE_PRESSED, True))
    return "\n".join(out)


def preview(values, labels):
    """The window as YarixAmp assembles it: lit tracks up to each thumb, Enable on, a preset's text in place"""
    out = [background()]
    for i, value in enumerate(values):
        x = slider_x(i)
        ty = SLIDER_Y + (1 - value / 1000) * (SLIDER_H - THUMB[3])
        mid = round(ty + THUMB[3] / 2)
        out.append(track(x, SLIDER_Y, lit=False))
        out.append(f'<clipPath id="lit{i}"><rect x="{x}" y="{mid}" width="{SLIDER_W}" height="{SLIDER_Y + SLIDER_H - mid}"/></clipPath>')
        out.append(f'<g clip-path="url(#lit{i})">{track(x, SLIDER_Y, lit=True)}</g>')
        out.append(thumb(x, round(ty), False))
    name, rows = labels
    px, py, pw, ph = PRESET_TEXT
    out.append(text(px + pw / 2, py + ph - 3, name, 9, AMBER, "middle", 0.3))
    for i, (title, top, bottom) in enumerate(rows):
        cx = column_x(i) + COLUMN_W / 2
        out.append(text(cx, TOP_Y + 6, top, 5.6, LABEL, "middle", 0.3))
        out.append(text(cx, BOTTOM_Y + 6, bottom, 5.6, LABEL, "middle", 0.3))
        out.append(text(cx, NAME_Y + 7, title, 7, AMBER, "middle", 0.3))
    _, label, (x, y, w, h) = KEYS[0]
    out.append(key(x, y, w, h, label, on=True, size=KEY_TEXT))
    return svg(W, H, "\n".join(out))


def skin_json():
    controls = [{"type": "text", "id": "preset", "rect": list(PRESET_TEXT), "color": AMBER, "size": 9, "bold": True,
                 "align": "center", "text": ""}]
    for i in range(4):
        x, n = column_x(i) + 1, i + 1
        controls.append({"type": "text", "id": f"top{n}", "rect": [x, TOP_Y, COLUMN_W - 2, 7], "color": LABEL, "size": 6,
                         "align": "center", "text": ""})
        controls.append({"type": "slider", "setting": f"slider{n}", "rect": [slider_x(i), SLIDER_Y, SLIDER_W, SLIDER_H],
                         "thumb": list(THUMB), "thumbPressed": list(THUMB_PRESSED), "fill": list(FILL),
                         "track": list(TRACK)})
        controls.append({"type": "text", "id": f"bottom{n}", "rect": [x, BOTTOM_Y, COLUMN_W - 2, 7], "color": LABEL, "size": 6,
                         "align": "center", "text": ""})
        controls.append({"type": "text", "id": f"name{n}", "rect": [x, NAME_Y, COLUMN_W - 2, 9], "color": AMBER, "size": 7,
                         "bold": True, "align": "center", "text": ""})
    for (setting, _, rect), on in zip(KEYS, KEY_ON):
        controls.append({"type": "toggle", "setting": setting, "rect": list(rect), "on": list(on), "pressed": list(on)}
                        | ({"disabled": list(KEY_DISABLED[setting])} if setting in KEY_DISABLED else {}))
    controls.append({"type": "close", "rect": list(CLOSE), "pressed": list(CLOSE_PRESSED)})
    return skin_doc(NAME, (W, H), controls, SHEET_H)


if __name__ == "__main__":
    build(NAME, HERE, (W, H), SHEET_H,
          preview([300, 400, 400, 0], ("Echo", [("Delay", "1 s", "20 ms"), ("Repeats", "Many", "One"), ("Level", "Loud", "Off"), ("Ping-pong", "Wide", "Off")])),
          sheet(W, SHEET_H, background() + "\n" + sprites(), TITLE), skin_json(), __doc__)
