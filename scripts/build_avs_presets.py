"""Generate YarixAmp's original AVS SuperScope presets with no external input."""
from pathlib import Path
from struct import pack

ROOT = Path(__file__).resolve().parents[1] / "resources" / "AVS"
HEADER = b"Nullsoft AVS Preset 0.2\x1a\x01"
CYAN, PINK, GOLD, VIOLET = 0x4CFFF2, 0xFF348C, 0xFFC46A, 0x977BFF


def scope(point, color, spectrum=False):
    # SuperScope effect 36 stores four length-prefixed expressions, then audio and line options.
    data = b"\x01"
    for code in (point, "t=t+0.022;k=k*0.92;", "k=1;", "n=576;t=0;k=0;"):
        text = code.encode("ascii") + b"\0"
        data += pack("<I", len(text)) + text
    data += pack("<4I", 6 if spectrum else 2, 1, color, 1)
    return pack("<II", 36, len(data)) + data


def presets():
    orbit = "a=i*6.283185+t;r=0.53+0.22*v+0.09*k;"
    yield "Halo", scope(orbit + "x=r*cos(a);y=r*sin(a);", CYAN) + scope(
        orbit + "x=0.72*r*cos(a);y=0.72*r*sin(a);", PINK)
    yield "Twin Tides", b"".join(scope(
        f"x=2*i-1;y={sign}(0.25+0.2*sin(12*i+t)+0.42*v+0.08*k);", color)
        for sign, color in (("", CYAN), ("-", VIOLET)))
    yield "Solar Flare", scope(
        "a=i*6.283185;r=0.4+0.38*v+0.09*sin(9*a+t)+0.1*k;x=r*cos(a);y=r*sin(a);",
        GOLD, True)
    yield "Knot", scope(
        "a=i*6.283185;x=0.76*sin(3*a+t);y=(0.65+0.2*v+0.12*k)*sin(4*a);", PINK)
    yield "Night Drive", b"".join(scope(
        f"x=i*2-1;y={offset}-0.52*v+0.06*sin(16*i-t);", color, True)
        for offset, color in ((0.02, VIOLET), (0.32, PINK), (0.62, CYAN)))
    sparks = pack("<I32sIII", 0x4000, b"FunkyFX FyrewurX v1", 8, 1, GOLD)
    yield "Firefly", scope("x=2*i-1;y=0.6+0.24*v+0.06*sin(15*i+t);", CYAN) + sparks


if __name__ == "__main__":
    ROOT.mkdir(parents=True, exist_ok=True)
    for name, effects in presets():
        (ROOT / f"{name}.avs").write_bytes(HEADER + effects)
