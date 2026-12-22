#!/usr/bin/env python3
"""Enhancer's window skin (window.skin, plugins/SDK.md) as editable FigCraft vectors.

Imports the sprite sheet and an assembled preview into a new FigCraft tab, exports skin.png (1x) and skin@2x.png
next to this script, writes skin.json, and saves the editable "YarixAmp Enhancer.figcraft". FigCraft must run with
local automation and this folder as a write root:

  /Applications/FigCraft.app/Contents/MacOS/FigCraft --control 19876 \\
      --automation-read-root <repo> --automation-write-root <repo>/plugins/dsp_enhancer/skin
  python3 build_skin_in_figcraft.py [--preview <folder in a write root>] [--stage <write root>]

The chassis, keys and FigCraft steps are the shared kit, plugins/tools/figcraft_skin.py.

275 x 116, the equalizer's size, so it stacks with the player. Graphite chassis, smoked glass, amber LEDs: a remaster
in the spirit of the old enhancer plug-ins, our own design.
"""
import math
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[1] / "tools"))
from figcraft_skin import AMBER, AMBER_HOT, DIM, LABEL, build, chassis, close_key, close_rect, f, hline, key, screw, sheet, skin_doc, svg, text, vline, well  # noqa: E402

NAME = "YarixAmp Enhancer"
W, H = 275, 116
SHEET_H = 142
TITLE = "YARIXAMP ENHANCER"  # the nameplate

# Layout (1x points). skin.json and the code read these places.
SLIDER_X, SLIDER_W, SLIDER_H = 72, 120, 11  # labels and sliders centred in the well, ~19 pt free each side (88 left 30 on the left, 3 on the right)
LABEL_END = SLIDER_X - 6
ROWS = [22, 40, 58, 76, 94]
KNOBS = [("fidelity", "FIDELITY"), ("ambience", "AMBIENCE"), ("surround", "3D SURROUND"),
         ("boost", "DYNAMIC BOOST"), ("hyperbass", "HYPERBASS")]
SEGMENTS = 20
POWER = (229, 21, 26, 26)
MODE_TEXT = 7.4  # 5.6 read too small at 1x, as on Sleep Timer's keys
MODES = [("Speakers", "SPEAKERS", (216, 77, 52, 12)), ("Headphones", "HEADPHONES", (216, 94, 52, 12))]
CLOSE = close_rect(W)
THUMB = (0, 116, 7, 11)
THUMB_PRESSED = (7, 116)
FILL = (14, 116)
POWER_ON = (134, 116)
POWER_PRESSED = (160, 116)
MODE_ON = [(186, 116), (186, 128)]
CLOSE_PRESSED = (238, 116)


def track(x, y, lit):
    """The slider's groove and its LED segments, at the origin of a slider rect"""
    gx, gy, gw, gh = x, y + 2.5, SLIDER_W, 6
    out = [f'<rect x="{f(gx)}" y="{f(gy)}" width="{f(gw)}" height="{f(gh)}" rx="1.6" fill="url(#groove)"/>',
           hline(gx + 1.5, gy + gh, gw - 3, "#4a515b", 0.5, 0.6)]
    step = (gw - 2) / SEGMENTS
    for i in range(SEGMENTS):
        sx, sy, sw, sh = gx + 1 + i * step + 0.45, gy + 1, step - 0.9, gh - 2
        if lit:
            # halo, lens, hot core: lit from inside, not painted
            out.append(f'<rect x="{f(sx - 0.6)}" y="{f(sy - 0.6)}" width="{f(sw + 1.2)}" height="{f(sh + 1.2)}" rx="1" fill="#ff8a00" opacity="0.28"/>')
            out.append(f'<rect x="{f(sx)}" y="{f(sy)}" width="{f(sw)}" height="{f(sh)}" rx="0.5" fill="url(#segOn)"/>')
            out.append(hline(sx + 0.5, sy + 0.4, sw - 1, "#fff6dc", 0.6, 0.85))
        else:
            out.append(f'<rect x="{f(sx)}" y="{f(sy)}" width="{f(sw)}" height="{f(sh)}" rx="0.5" fill="url(#segOff)"/>')
            out.append(hline(sx + 0.5, sy + 0.3, sw - 1, "#6b5326", 0.4, 0.35))
    return "\n".join(out)


def thumb(x, y, pressed):
    w, h = THUMB[2], THUMB[3]
    out = [f'<rect x="{f(x + 0.6)}" y="{f(y + 1)}" width="{f(w - 0.6)}" height="{f(h - 0.6)}" rx="1.4" fill="#000000" opacity="0.5"/>',
           f'<rect x="{f(x + 0.3)}" y="{f(y + 0.3)}" width="{f(w - 1)}" height="{f(h - 1)}" rx="1.4" fill="url(#{"capPressed" if pressed else "cap"})" stroke="#0a0b0d" stroke-width="0.5"/>',
           hline(x + 1.3, y + 0.8, w - 3, "#ffffff", 0.5, 0.9)]
    for gx in (x + 2.0, x + 3.0, x + 4.0):
        out.append(vline(gx, y + 3, h - 6, "#2a2d33" if not pressed else "#5a3407", 0.45, 0.85))
        out.append(vline(gx + 0.45, y + 3, h - 6, "#ffffff", 0.3, 0.5))
    return "\n".join(out)


def power(x, y, on, pressed):
    w = POWER[2]
    cx, cy, r = x + w / 2, y + w / 2, w / 2 - 0.8
    out = [f'<circle cx="{f(cx + 0.3)}" cy="{f(cy + 0.6)}" r="{f(r + 0.3)}" fill="#000000" opacity="0.6"/>',
           f'<circle cx="{f(cx)}" cy="{f(cy)}" r="{f(r)}" fill="url(#{"ringPressed" if pressed else "ring"})" stroke="#050607" stroke-width="0.6"/>']
    # knurled ring: fine radial ticks
    for i in range(48):
        a = i * math.pi * 2 / 48
        x1, y1 = cx + math.cos(a) * (r - 0.4), cy + math.sin(a) * (r - 0.4)
        x2, y2 = cx + math.cos(a) * (r - 2.2), cy + math.sin(a) * (r - 2.2)
        out.append(f'<line x1="{f(x1)}" y1="{f(y1)}" x2="{f(x2)}" y2="{f(y2)}" stroke="#0c0d10" stroke-width="0.35" opacity="0.55"/>')
    if on:
        out.append(f'<circle cx="{f(cx)}" cy="{f(cy)}" r="{f(r - 2.6)}" fill="none" stroke="#ff9a00" stroke-width="2.2" opacity="0.25"/>')
        out.append(f'<circle cx="{f(cx)}" cy="{f(cy)}" r="{f(r - 2.6)}" fill="none" stroke="{AMBER}" stroke-width="0.8"/>')
    face_r = r - 3.4
    out.append(f'<circle cx="{f(cx)}" cy="{f(cy + (0.4 if pressed else 0))}" r="{f(face_r)}" fill="url(#face)" stroke="#000000" stroke-width="0.5"/>')
    out.append(f'<path d="M {f(cx - face_r * 0.7)} {f(cy - face_r * 0.55)} A {f(face_r)} {f(face_r)} 0 0 1 {f(cx + face_r * 0.7)} {f(cy - face_r * 0.55)}" '
               f'fill="none" stroke="#ffffff" stroke-width="0.4" opacity="0.18"/>')
    sy = cy + (0.4 if pressed else 0)
    color = AMBER_HOT if on else DIM
    arc = (f'M {f(cx - 3.3)} {f(sy - 2.6)} A 4.2 4.2 0 1 0 {f(cx + 3.3)} {f(sy - 2.6)}')
    if on:
        for width, opacity in ((3.0, 0.15), (2.0, 0.3)):
            out.append(f'<path d="{arc}" fill="none" stroke="#ff9a00" stroke-width="{width}" stroke-linecap="round" opacity="{opacity}"/>')
            out.append(f'<line x1="{f(cx)}" y1="{f(sy - 5.4)}" x2="{f(cx)}" y2="{f(sy - 0.6)}" stroke="#ff9a00" stroke-width="{width}" stroke-linecap="round" opacity="{opacity}"/>')
    out.append(f'<path d="{arc}" fill="none" stroke="{color}" stroke-width="1.2" stroke-linecap="round"/>')
    out.append(f'<line x1="{f(cx)}" y1="{f(sy - 5.4)}" x2="{f(cx)}" y2="{f(sy - 0.6)}" stroke="{color}" stroke-width="1.2" stroke-linecap="round"/>')
    return "\n".join(out)


def background():
    out = [chassis(W, H, TITLE)]

    # left: the five knobs under glass
    out.append(well(6, 18, 205, 92))
    for (_, label), y in zip(KNOBS, ROWS):
        out.append(text(LABEL_END, y + 8.6, label, 6.6, LABEL, "end", 0.7))
        out.append(track(SLIDER_X, y, lit=False))
    for x in (9.5, 207.5):
        out.append(screw(x, 21.5, 1.1))
        out.append(screw(x, 106.5, 1.1))
    # right: power and output
    out.append(well(214, 18, 56, 92))
    out.append(power(*POWER[:2], on=False, pressed=False))
    out.append(text(242, 55.5, "POWER", 5.8, LABEL, "middle", 0.8))
    out.append(hline(219, 63, 46, "#000000", 0.5, 0.5))
    out.append(hline(219, 63.5, 46, "#5a616b", 0.5, 0.35))
    out.append(text(242, 72.5, "OUTPUT", 5.6, DIM, "middle", 0.9))
    for _, label, (x, y, w, h) in MODES:
        out.append(key(x, y, w, h, label, on=False, size=MODE_TEXT))
    return "\n".join(out)


def sprites():
    out = [thumb(*THUMB[:2], False), thumb(*THUMB_PRESSED, True), track(*FILL, lit=True),
           power(*POWER_ON, on=True, pressed=False), power(*POWER_PRESSED, on=True, pressed=True)]
    for (_, label, (_, _, w, h)), (x, y) in zip(MODES, MODE_ON):
        out.append(key(x, y, w, h, label, on=True, size=MODE_TEXT))
    out.append(close_key(*CLOSE_PRESSED, True))
    return "\n".join(out)


def preview(values):
    """The window as YarixAmp assembles it: lit tracks up to each thumb, power on, Speakers picked"""
    out = [background()]
    for ((setting, _), y) in zip(KNOBS, ROWS):
        frac = values[setting] / 100
        tx = SLIDER_X + frac * (SLIDER_W - THUMB[2])
        mid = round(tx + THUMB[2] / 2)
        out.append(f'<clipPath id="lit{y}"><rect x="{SLIDER_X}" y="{y}" width="{mid - SLIDER_X}" height="{SLIDER_H}"/></clipPath>')
        out.append(f'<g clip-path="url(#lit{y})">{track(SLIDER_X, y, lit=True)}</g>')
        out.append(thumb(round(tx), y, False))
    out.append(power(*POWER[:2], on=True, pressed=False))
    _, label, (x, y, w, h) = MODES[0]
    out.append(key(x, y, w, h, label, on=True, size=MODE_TEXT))
    return svg(W, H, "\n".join(out))


def skin_json():
    controls = [{"type": "slider", "setting": key_, "rect": [SLIDER_X, y, SLIDER_W, SLIDER_H], "thumb": list(THUMB),
                 "thumbPressed": list(THUMB_PRESSED), "fill": list(FILL)} for (key_, _), y in zip(KNOBS, ROWS)]
    controls.append({"type": "toggle", "setting": "power", "rect": list(POWER), "on": list(POWER_ON), "pressed": list(POWER_PRESSED)})
    for (value, _, rect), on in zip(MODES, MODE_ON):
        controls.append({"type": "choice", "setting": "output", "value": value, "rect": list(rect), "on": list(on)})
    controls.append({"type": "close", "rect": list(CLOSE), "pressed": list(CLOSE_PRESSED)})
    return skin_doc(NAME, (W, H), controls, SHEET_H)


if __name__ == "__main__":
    build(NAME, HERE, (W, H), SHEET_H,
          preview({"fidelity": 30, "ambience": 0, "surround": 30, "boost": 20, "hyperbass": 40}),
          sheet(W, SHEET_H, background() + "\n" + sprites(), TITLE), skin_json(), __doc__)
