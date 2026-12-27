"""Compare instrumented macOS Release builds in fresh, muted, offline profiles."""
import argparse
import ctypes as c
import json
import math
import os
from pathlib import Path
import statistics as stats
import struct
import subprocess
import sys
import tempfile
import time
import wave

if sys.platform != "darwin":
    sys.exit("This benchmark requires macOS.")

ROOT = Path(__file__).resolve().parents[1]
BUILD = ROOT / "build/perf"
SYSTEM = c.CDLL(None, use_errno=True)
TIMEBASE = (c.c_uint32 * 2)()
if SYSTEM.mach_timebase_info(TIMEBASE):
    raise RuntimeError("Cannot read the Mach timebase")


def usage(pid):
    # Darwin rusage_info_v0 starts with a 16-byte UUID and ten uint64_t fields.
    r = (c.c_uint64 * 12)()
    if SYSTEM.proc_pid_rusage(pid, 0, r):
        raise OSError(c.get_errno(), "proc_pid_rusage")
    cpu = (r[2] + r[3]) * TIMEBASE[0] / TIMEBASE[1] / 1e9
    return cpu, r[8] / 2**20, r[9] / 2**20


def frames(log):
    rows = []
    for line in log.read_bytes().split(b"\n")[:-1]:
        if line.startswith((b"TRANSPORT Paused ", b"TRANSPORT Stopped ")):
            raise RuntimeError(f"Playback interrupted: {line.decode(errors='replace')}")
        if line.startswith(b"FRAME ") and len(line.split()) == 3:
            _, position, ns = line.split()
            rows.append((float(position), int(ns) / 1e6))
    return rows


def measure(name, scale, playing, seconds, home, skin):
    env = dict(os.environ, HOME=str(home), CFFIXED_USER_HOME=str(home),
               YARIXAMP_TEST_HOME=str(home), YARIXAMP_BENCH_SCALE=str(scale))
    env.pop("YARIXAMP_BENCH_FILE", None)
    env.pop("YARIXAMP_BENCH_SKIN", None)
    if skin != "afterglow":
        env["YARIXAMP_BENCH_SKIN"] = str(Path(skin).resolve(strict=True))
    binary = home / "player"
    os.link(BUILD / name, binary)
    args = [binary, "--portable"]
    if playing:
        path = home / "tone.wav"
        with wave.open(str(path), "wb") as audio:
            audio.setparams((2, 2, 44100, 0, "NONE", ""))
            samples = (int(4096 * math.sin(i * math.tau * 440 / 44100)) for i in range(44100))
            tone = b"".join(struct.pack("<hh", x, x) for x in samples)
            for _ in range(math.ceil(seconds) + 12):
                audio.writeframesraw(tone)
        args.append(path)

    log = home / "stderr"
    with log.open("wb") as output:
        start = time.monotonic()
        process = subprocess.Popen(args, cwd=ROOT, env=env, stderr=output, stdout=subprocess.DEVNULL)
    try:
        while not frames(log):
            if process.poll() is not None or time.monotonic() - start > 10:
                raise RuntimeError(f"{name} did not draw: {log.read_text(errors='replace')[-700:]}")
            time.sleep(0.002)
        launch = time.monotonic() - start
        time.sleep(1.5)
        offset = len(frames(log))
        begin = time.monotonic()

        def sample():
            code = process.poll()
            if code is not None:
                tail = log.read_text(errors="replace")[-700:]
                raise RuntimeError(f"{name} exited during measurement ({code}): {tail}")
            counters = usage(process.pid)
            if counters[2] <= 0:
                raise RuntimeError(f"{name} has no physical footprint, status {process.poll()}")
            return counters

        cpu, *_ = sample()
        samples = []
        # Position deltas alone miss a suspended player and a frozen final frame.
        last_change, size, stale = begin, log.stat().st_size, 0.
        while time.monotonic() - begin < seconds:
            time.sleep(0.1)
            samples.append(sample())
            now, current = time.monotonic(), log.stat().st_size
            if current != size:
                last_change, size = now, current
            else:
                stale = max(stale, now - last_change)
        elapsed = time.monotonic() - begin
        data = frames(log)
        if b"OCCLUDED true " in log.read_bytes():
            raise RuntimeError(f"{name} window obscured during measurement")
        positions = [position for position, _ in data[offset - 1:]]
        progress = positions[-1] - positions[0]
        step = max((b - a for a, b in zip(positions, positions[1:])), default=0)
        if playing and (progress < elapsed * 0.9 or step > 0.5 or stale >= 0.5):
            raise RuntimeError(f"{name} playback stalled: {progress=}, {step=}, {stale=}, {elapsed=}")
        if not playing and any(pos > 0 for pos, _ in data):
            raise RuntimeError("Unexpected playback in idle test")
        draws = data[offset:]
        return dict(player=name, skin=skin, scale=scale, mode="play" if playing else "idle",
                    elapsed_s=round(elapsed, 3),
                    peak_footprint_mib=round(max(x[2] for x in samples), 2),
                    progress_s=round(progress, 3), max_step_s=round(step, 3),
                    footprint_delta_mib=round(samples[-1][2] - samples[0][2], 2),
                    launch_ms=round(launch * 1000, 1),
                    cpu_pct=round(100 * (samples[-1][0] - cpu) / elapsed, 2),
                    rss_mib=round(stats.median(x[1] for x in samples), 2),
                    footprint_mib=round(stats.median(x[2] for x in samples), 2),
                    draws_s=round(len(draws) / elapsed, 2),
                    draw_ms=round(stats.mean(x[1] for x in draws), 4) if draws else None)
    finally:
        if process.poll() is None:
            process.terminate()
            try:
                process.wait(timeout=4)
            except subprocess.TimeoutExpired:
                process.kill()
                process.wait()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("players", choices=["rust", "baseline"], nargs="+")
    parser.add_argument("--seconds", type=float, default=4)
    parser.add_argument("--rounds", type=int, default=3)
    parser.add_argument("--play-only", action="store_true", help="Skip idle measurements for playback soaks")
    parser.add_argument("--skin", default="afterglow", help="afterglow or a local WSZ/MSZ/WAL path")
    parser.add_argument("--scale", type=float, choices=[1, 1.25, 1.5, 1.75, 2, 2.5, 3, 4])
    args = parser.parse_args()
    if args.rounds < 1 or not 1 <= args.seconds <= 7200:
        parser.error("Use at least one round and 1 to 7200 seconds per sample")
    for name in args.players:
        binary = BUILD / name
        marker = b"YARIXAMP_BENCH_SKIN"
        if not binary.is_file() or marker not in binary.read_bytes():
            parser.error(f"Missing instrumented build at {binary}. See PERFORMANCE.md")
    for trial in range(args.rounds):
        for scale in ([args.scale] if args.scale else range(1, 5)):
            for playing in ([True] if args.play_only else [False, True]):
                for name in (args.players if trial % 2 == 0 else reversed(args.players)):
                    for attempt in range(3):
                        try:
                            with tempfile.TemporaryDirectory(dir=BUILD) as home:
                                result = measure(name, scale, playing, args.seconds, Path(home), args.skin)
                            print(json.dumps(dict(trial=trial + 1, **result)), flush=True)
                            break
                        except RuntimeError as error:
                            if attempt == 2 or "window obscured" not in str(error):
                                raise
                            print(f"Discarding invalid sample: {error}", file=sys.stderr)
