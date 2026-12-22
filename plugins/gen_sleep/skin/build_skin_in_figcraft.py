#!/usr/bin/env python3
"""Sleep Timer's window skin (window.skin, plugins/SDK.md) as editable FigCraft vectors.

A compact window to set the timer while the music plays, without Preferences: an amber display with the time left
(the plug-in fills it with skin_text), the timer keys and what happens when it runs out. Drawn with the shared kit,
plugins/tools/figcraft_skin.py; FigCraft must run with local automation and a write root for the output:

  /Applications/FigCraft.app/Contents/MacOS/FigCraft --control 19876 \\
      --automation-read-root <repo> --automation-write-root <repo>/plugins/gen_sleep/skin
  python3 build_skin_in_figcraft.py [--preview <folder in a write root>] [--stage <write root>]
"""
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[1] / "tools"))
from figcraft_skin import AMBER, build, chassis, close_key, close_rect, hline, key, sheet, skin_doc, svg, text, well  # noqa: E402

NAME = "YarixAmp Sleep Timer"
W, H = 275, 58  # the playlist's height steps (58 + 29·n), as Radio Recorder
SHEET_H = H + 27
TITLE = "YARIXAMP SLEEP TIMER"  # the nameplate

# Layout (1x points). skin.json and the plug-in read these places.
LCD = (6, 18, 86, 36)
LEFT_TEXT = (9, 19, 80, 21)
UNIT_TEXT = (9, 40, 80, 11)
KEYS = (95, 18, 174, 36)
TIMERS = [("Off", "OFF"), ("15 minutes", "15 MIN"), ("30 minutes", "30 MIN"), ("45 minutes", "45 MIN"),
          ("60 minutes", "60 MIN"), ("90 minutes", "90 MIN"), ("120 minutes", "120 MIN"), ("At end of current track", "END")]
ACTIONS = [("Stop with fadeout", "FADE OUT"), ("Stop", "STOP"), ("Pause", "PAUSE")]
TIMER_W, ACTION_W, KEY_H = 40, 54, 9
KEY_TEXT = 7.4  # 5.6 (Enhancer's) read too small at 1x
TIMER_ROWS, ACTION_ROW, KEYS_X = (20, 31), 43, 99
CLOSE = close_rect(W)
CLOSE_PRESSED = (240, H)


def timer_rect(i):
    return (KEYS_X + (i % 4) * (TIMER_W + 2), TIMER_ROWS[i // 4], TIMER_W, KEY_H)


def action_rect(i):
    return (KEYS_X + i * (ACTION_W + 2), ACTION_ROW, ACTION_W, KEY_H)


def timer_on(i):
    return ((i % 4) * TIMER_W, H + (i // 4) * KEY_H)


def action_on(i):
    return (i * ACTION_W, H + 2 * KEY_H)


def background():
    out = [chassis(W, H, TITLE)]
    # the display: warm black glass, faint scan lines, the amber caption rule
    out.append(well(*LCD, fill="lcd"))
    for y in range(LCD[1] + 3, LCD[1] + LCD[3] - 2, 2):
        out.append(hline(LCD[0] + 2, y, LCD[2] - 4, "#ffb224", 0.3, 0.035))
    out.append(hline(LCD[0] + 10, UNIT_TEXT[1] - 0.5, LCD[2] - 20, "#ff9a00", 0.4, 0.18))
    out.append(well(*KEYS))
    for i, (_, label) in enumerate(TIMERS):
        out.append(key(*timer_rect(i), label, on=False, size=KEY_TEXT))
    out.append(hline(KEYS_X, ACTION_ROW - 2.5, KEYS[2] - 8, "#000000", 0.5, 0.5))
    out.append(hline(KEYS_X, ACTION_ROW - 2, KEYS[2] - 8, "#5a616b", 0.5, 0.35))
    for i, (_, label) in enumerate(ACTIONS):
        out.append(key(*action_rect(i), label, on=False, size=KEY_TEXT))
    return "\n".join(out)


def sprites():
    out = [key(*timer_on(i), TIMER_W, KEY_H, label, on=True, size=KEY_TEXT) for i, (_, label) in enumerate(TIMERS)]
    out += [key(*action_on(i), ACTION_W, KEY_H, label, on=True, size=KEY_TEXT) for i, (_, label) in enumerate(ACTIONS)]
    out.append(close_key(*CLOSE_PRESSED, True))
    return "\n".join(out)


def preview():
    """The window as YarixAmp shows it: 30 minutes running, fade out, the time left as the plug-in writes it"""
    out = [background(), key(*timer_rect(2), TIMERS[2][1], on=True, size=KEY_TEXT), key(*action_rect(0), ACTIONS[0][1], on=True, size=KEY_TEXT)]
    out.append(text(LEFT_TEXT[0] + LEFT_TEXT[2] / 2, LEFT_TEXT[1] + 16, "23", 16, AMBER, "middle", 0.2))
    out.append(text(UNIT_TEXT[0] + UNIT_TEXT[2] / 2, UNIT_TEXT[1] + 8, "MIN LEFT", 7, "#c8861c", "middle", 0.4))
    return svg(W, H, "\n".join(out))


def skin_json():
    controls = [{"type": "text", "id": "left", "rect": list(LEFT_TEXT), "color": AMBER, "size": 16, "bold": True,
                 "align": "center", "text": "OFF"},
                {"type": "text", "id": "unit", "rect": list(UNIT_TEXT), "color": "#c8861c", "size": 7, "bold": True,
                 "align": "center", "text": ""}]
    for i, (value, _) in enumerate(TIMERS):
        on = list(timer_on(i))
        controls.append({"type": "choice", "setting": "timer", "value": value, "rect": list(timer_rect(i)), "on": on, "pressed": on})
    for i, (value, _) in enumerate(ACTIONS):
        on = list(action_on(i))
        controls.append({"type": "choice", "setting": "action", "value": value, "rect": list(action_rect(i)), "on": on, "pressed": on})
    controls.append({"type": "close", "rect": list(CLOSE), "pressed": list(CLOSE_PRESSED)})
    return skin_doc(NAME, (W, H), controls, SHEET_H)


if __name__ == "__main__":
    build(NAME, HERE, (W, H), SHEET_H, preview(), sheet(W, SHEET_H, background() + "\n" + sprites(), TITLE), skin_json(), __doc__)
