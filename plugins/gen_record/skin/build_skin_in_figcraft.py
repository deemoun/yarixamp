#!/usr/bin/env python3
"""Radio Recorder's window skin (window.skin, plugins/SDK.md) as editable FigCraft vectors.

A small recording deck next to the player, as Streamripper was for Winamp: an amber display with the song being
recorded over the time and size (the plug-in fills both with skin_text), REC and SPLIT SONGS. Drawn with the shared
kit, plugins/tools/figcraft_skin.py; FigCraft must run with local automation and a write root for the output:

  /Applications/FigCraft.app/Contents/MacOS/FigCraft --control 19876 \\
      --automation-read-root <repo> --automation-write-root <repo>/plugins/gen_record/skin
  python3 build_skin_in_figcraft.py [--preview <folder in a write root>] [--stage <write root>]
"""
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[1] / "tools"))
from figcraft_skin import AMBER, build, chassis, close_key, close_rect, hline, key, sheet, skin_doc, svg, text, well  # noqa: E402

NAME = "YarixAmp Radio Recorder"
W, H = 275, 58
SHEET_H = 77
TITLE = "YARIXAMP RADIO RECORDER"  # the nameplate

# Layout (1x points). skin.json and the plug-in read these places.
LCD = (6, 18, 198, 36)
SONG_TEXT = (10, 21, 190, 16)
INFO_TEXT = (10, 39, 190, 12)
CAPTION = "#c8861c"
REC = (210, 18, 59, 19)
SPLIT = (210, 40, 59, 14)
REC_ON = (0, 58)
SPLIT_ON = (59, 58)
CLOSE = close_rect(W)
CLOSE_PRESSED = (240, 58)


def background():
    out = [chassis(W, H, TITLE)]
    out.append(well(*LCD, fill="lcd"))
    for y in range(LCD[1] + 3, LCD[1] + LCD[3] - 2, 2):
        out.append(hline(LCD[0] + 2, y, LCD[2] - 4, "#ffb224", 0.3, 0.035))
    out.append(hline(LCD[0] + 8, INFO_TEXT[1] - 1, LCD[2] - 16, "#ff9a00", 0.4, 0.18))
    out.append(key(*REC, "REC", on=False, size=8.6, red=True))
    out.append(key(*SPLIT, "SPLIT SONGS", on=False, size=6.4))
    return "\n".join(out)


def sprites():
    return "\n".join([key(*REC_ON, *REC[2:], "REC", on=True, size=8.6, red=True),
                      key(*SPLIT_ON, *SPLIT[2:], "SPLIT SONGS", on=True, size=6.4),
                      close_key(*CLOSE_PRESSED, True)])


def preview():
    """The window as YarixAmp shows it while a song is being recorded"""
    out = [background(), key(*REC, "REC", on=True, size=8.6, red=True), key(*SPLIT, "SPLIT SONGS", on=True, size=6.4)]
    out.append(text(SONG_TEXT[0] + SONG_TEXT[2] / 2, SONG_TEXT[1] + 11.5, "Daft Punk - One More Time", 10, AMBER, "middle", 0.2))
    out.append(text(INFO_TEXT[0] + INFO_TEXT[2] / 2, INFO_TEXT[1] + 8.5, "REC  3:12  ·  4.6 MB", 7, CAPTION, "middle", 0.4))
    return svg(W, H, "\n".join(out))


def skin_json():
    controls = [
        {"type": "text", "id": "song", "rect": list(SONG_TEXT), "color": AMBER, "size": 10, "bold": True, "align": "center", "text": ""},
        {"type": "text", "id": "info", "rect": list(INFO_TEXT), "color": CAPTION, "size": 7, "bold": True, "align": "center", "text": ""},
        {"type": "toggle", "setting": "record", "rect": list(REC), "on": list(REC_ON), "pressed": list(REC_ON)},
        {"type": "toggle", "setting": "split", "rect": list(SPLIT), "on": list(SPLIT_ON), "pressed": list(SPLIT_ON)},
        {"type": "close", "rect": list(CLOSE), "pressed": list(CLOSE_PRESSED)},
    ]
    return skin_doc(NAME, (W, H), controls, SHEET_H)


if __name__ == "__main__":
    build(NAME, HERE, (W, H), SHEET_H, preview(), sheet(W, SHEET_H, background() + "\n" + sprites(), TITLE), skin_json(), __doc__)
