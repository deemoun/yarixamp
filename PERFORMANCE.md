# Desktop performance on macOS

## Phase 9.11 — arm64 package size

Compared with the 9.7 local candidate, the executable went from 15.74 to
13.26 MiB (−15.8%). The ZIP went from 11.32 to 10.91 MiB (−3.7%) with
the expanded notice inventory. These figures include the dependency and
interface changes as well as symbol stripping. The staged executable
keeps the exported `yarixamp_video_tiles` symbol. The separate Cargo
executable retains local symbols for diagnostics.

## Phase 9.7 — Startup and sustained playback

On macOS 27.2.1 arm64 with two displays, the idle five-window smoke test
could wait indefinitely after opening a skin file. A trace showed a first
frame, then a skin change while Settings or another window covered the
main panel. The change invalidated the frame. Normal redraws skip covered
panels, so the check could wait for a frame until the panel became visible.
The event loop was still running. Skin changes now request one frame from
each panel regardless of coverage. Routine redraws retain the idle policy.

We cycled through the three cases below 20 times each, using a fresh
profile per launch and a four-second process timeout. The diagnostic
Release build logged panel readiness before the fix. The patched column
uses the extracted arm64 package. All 38 timeouts showed the covered
main panel missing its new frame with the library and settings ready.

| Startup input | Diagnostic timeouts | Patched timeouts |
| --- | ---: | ---: |
| Classic, no file | 0/20 | 0/20 |
| Afterglow WSZ | 19/20 | 0/20 |
| Classic HD MSZ | 19/20 | 0/20 |

Patched runs took 250 ms median and 569 ms maximum from process start to
exit, including window movement, accessibility and profile checks. These
are smoke test timings, not normal launch times or a user failure rate.
A further 60 launches with frame logging enabled all passed. In all 40
file-based cases, the main window submitted another frame while covered.
The native packager runs both the default recovery case and an idle
`--smoke-test` with the absolute path to `resources/Afterglow.wsz`.

### 2× skin comparison

One valid 150 s sample per mode and skin, main window only, with the
benchmark build and a fresh portable profile each time. Both skins were
selected from their built-in assets before window creation. Three additional
samples were discarded for occlusion (Classic idle, Classic playback and
Afterglow playback). Physical footprint is in MiB. Delta is last minus first.

| Skin | Mode | CPU (% of one core) | Median | Peak | Delta | Draws/s | ms/draw |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Classic | Idle | 0.21 | 24.55 | 24.95 | +0.36 | 0.06 | 0.169 |
| Afterglow | Idle | 0.33 | 29.42 | 30.09 | +2.81 | 0.13 | 0.347 |
| Classic | Play | 3.83 | 24.11 | 24.88 | −0.41 | 27.34 | 0.817 |
| Afterglow | Play | 3.78 | 26.59 | 27.28 | −0.42 | 27.44 | 0.805 |

Classic advanced 150.047 s in 150.016 s and Afterglow advanced 150.094 s
in 150.049 s. The largest displayed position step was 46 ms in both.
Playback CPU was similar and Afterglow used 2.48 MiB more median physical
memory. These muted runs cannot establish audible continuity or rule out
slow memory growth over hours.

The initial Afterglow idle increase did not repeat. A second 150 s run
ended 0.88 MiB below its first sample. Median footprints in successive
30 s intervals were 29.28, 29.19, 28.31, 28.28 and 28.52 MiB.

## Phase 9 macOS candidate

Apple Silicon, macOS 27.2.1, arm64 Release with frame probes. Two rounds
of three seconds per mode after a 1.5 s warm-up, per-scale medians.
Launch combines idle and playback runs. CPU is percent of one core.

| Scale | Launch ms | Idle CPU % | Play CPU % | Idle footprint MiB | Play footprint MiB | Draws/s playing | ms/draw |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1× | 278 | 1.60 | 3.60 | 22.86 | 23.80 | 27.68 | 0.72 |
| 2× | 260 | 0.71 | 3.66 | 22.78 | 23.59 | 27.49 | 0.78 |
| 3× | 260 | 3.71 | 5.04 | 23.10 | 23.60 | 27.76 | 0.58 |
| 4× | 264 | 1.62 | 5.24 | 22.78 | 23.66 | 27.51 | 0.88 |

At 2× the 120 s muted WAV run advanced 120.001 s at 27.45 draws/s.
CPU averaged 3.78%. Median physical footprint was 23.80 MiB and the
last sample exceeded the first by 0.09 MiB. The largest change in the
displayed playback position was 46 ms. This measures UI updates only.
A separate 20 s idle sample used 1.07% CPU and 23.06 MiB. The short idle
samples varied widely. Startup and idle CPU need more profiling before
drawing a comparison with phase 5.7. Playback footprint at 2× increased
by about 2.4 MiB since that baseline.

A subsequent six-second 2× playback check reported a median 36.80 MiB
footprint and a 0.20 MiB increase within the run. Two five-second repeats
reported 23.27 and 23.30 MiB with idle CPU of 0.03% in both. The higher
reading remains unexplained. Recheck over hours with allocation profiling.

The first unpinned run failed after three playback retries. A longer
unpinned measurement jumped 51.5 s between successive draws. A covered
window can suppress redraws while playback continues. The cause of each
earlier gap is unknown. The instrumented player now pins the main window
and reports occlusion. All 16 short measurements then ran without retries.
The shipping app keeps the user's window preference.

The extracted standalone app is 22.19 MiB and the ZIP is 9.3 MiB.
These sizes include three visualizer engines, their packaged notices
and bundled source archives. Optional plug-ins are separate.

## Phase 5.7 results

Apple M5, 16 GiB, macOS 27.2.1. Native arm64 Release builds. The reference
was the Swift app before retirement. Use revision `d175926` for the legacy build. The baseline is the Rust GUI before
the rendering changes, with the same frame probes.

At 2× Rust process CPU fell by 43% and mean draw time by 68%. At 4×
CPU fell by 76% at essentially the same draw rate. At 1× the CPU change
is within run-to-run variation. Swift drew more often, so the small CPU
difference between the two clients at 2× is inconclusive. Rust used about
16 MiB less physical memory during playback at 2×.

Medians of two runs per mode and scale. Launch pools idle and playback.
The final Rust revision ran separately after a second sprite optimization.
Stalled trials were discarded and retried. Some runs stopped reporting progress,
particularly the 3× baseline. The cause was not established. These
measurements describe sustained playback only.

| Client | Scale | Launch ms | Idle CPU % | Play CPU % | Idle footprint MiB | Play footprint MiB | Play RSS MiB | Play draws/s | Rust ms/draw |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Rust before | 1× | 211 | 0.15 | 5.28 | 19.3 | 21.1 | 85.2 | 27.4 | 1.04 |
| Rust before | 2× | 200 | 0.97 | 9.15 | 21.8 | 23.5 | 88.8 | 27.3 | 2.53 |
| Rust before | 3× | 225 | 0.50 | 13.88 | 23.7 | 30.3 | 95.8 | 27.7 | 4.29 |
| Rust before | 4× | 220 | 0.02 | 19.32 | 31.0 | 30.5 | 100.3 | 27.5 | 6.54 |
| Rust | 1× | 201 | 0.70 | 5.03 | 20.0 | 20.9 | 85.2 | 27.4 | 0.90 |
| Rust | 2× | 214 | 0.68 | 5.20 | 20.3 | 21.2 | 85.7 | 27.4 | 0.81 |
| Rust | 3× | 181 | 0.70 | 4.32 | 20.2 | 20.9 | 85.2 | 27.5 | 0.87 |
| Rust | 4× | 219 | 0.32 | 4.73 | 20.1 | 21.2 | 85.4 | 27.4 | 0.87 |
| Swift | 1× | 230 | 0.51 | 6.00 | 35.8 | 36.6 | 107.1 | 30.3 | — |
| Swift | 2× | 218 | 0.22 | 5.95 | 36.5 | 37.4 | 108.9 | 30.1 | — |

A separate 15-second idle check at 2× recorded zero draws in both clients.
Rust used 0.01% CPU and 20.1 MiB footprint, Swift 0.28% and 35.8 MiB.

### Distribution sizes

Version 1.0.0 Release builds without probes, archived with
`ditto -c -k --keepParent`. App size sums uncompressed bundle files.
Native builds are the default. The Intel archives were cross-compiled on
Apple Silicon. Universal archives from the same version provide a baseline.

| Client | Architecture | Executable MiB | App MiB | ZIP MiB |
| --- | --- | ---: | ---: | ---: |
| Rust | arm64 | 8.13 | 8.72 | 3.51 |
| Rust | x86_64 | 9.04 | 9.62 | 3.88 |
| Rust | Universal | 17.19 | 17.78 | 6.85 |
| Swift | arm64 | 9.43 | 16.58 | 8.21 |
| Swift | x86_64 | 10.56 | 17.78 | 8.86 |
| Swift | Universal | 20.01 | 30.56 | 13.83 |

The Swift app ships additional functionality and resources, so the size
difference cannot be attributed to the implementation language alone.

## What changed

The Rust player used to expand the entire skin to the display's backing
resolution every frame. At integer enlargement on macOS it now submits
skin-resolution pixels to softbuffer's Core Animation image layer and
uses nearest-neighbor magnification. This depends on the softbuffer 0.4
layer layout. Unknown layouts and fractional ratios retain CPU scaling.
The portable path expands an integer row once and copies it vertically.
Sprite blits read contiguous RGBA rows and skip transparent pixels.

## Measurement limits

- Each sample uses a fresh temporary profile and only the main window.
  Afterglow is the default. Use `--skin /path/to/Classic.wsz` to benchmark a local Classic copy. Playback uses a locally generated 44.1 kHz stereo PCM WAV
  with a 440 Hz tone and muted output. Swift's analyzer is set to 30 Hz
  for this comparison. Rust uses its usual 33 ms worker timeout.
- Launch measures process creation through the first observed frame log
  (2 ms polling). This is a startup proxy with uncontrolled OS caches.
  Rust runs as a standalone executable and Swift inside its bundle.
- After 1.5 s of warm-up, the runner samples Darwin process counters every
  100 ms for 3 s. CPU is user plus system time as a percentage of one
  core. Physical footprint is the memory charged to the process. RSS can
  include shared pages. Each run reports median memory and mean draw time.
- Rust times main-window rendering through submission. Swift only logs
  analyzer draws. Draw rates count callbacks, not frames reaching the
  screen. Compare draw times only between Rust builds. Frame logging adds
  some overhead. WindowServer, GPU work and total energy are unmeasured.
- These short runs include scheduler and startup noise. The results cover
  neither feature parity nor physical Intel Macs, Windows or Linux.

## Reproduce

Run from the repository root on a Mac with Xcode, Python 3, Rust and the
normal build prerequisites installed. Keep the windows unobscured.
Only an explicitly obscured window gets up to two retries. Fail the run
on early exit, zero footprint, less than 90% progress or a position step
over 500 ms. Each sample can run for up to 3600 seconds.

```sh
mkdir -p build/perf
cargo build --locked -p yarixamp-desktop --release --features benchmark
cp target/release/yarixamp-desktop build/perf/rust
caffeinate -di python3 scripts/benchmark_desktop.py rust \
  --rounds 2 --seconds 3 > build/perf/results.jsonl
for skin in /path/to/Classic.wsz afterglow; do
  caffeinate -di python3 scripts/benchmark_desktop.py rust --skin "$skin" \
    --scale 2 --rounds 1 --seconds 150 > "build/perf/${skin##*/}.jsonl" || exit 1
done
```

For future before/after runs save the instrumented Rust executable as
`build/perf/baseline` before editing, rebuild and copy the new executable
as `build/perf/rust`, then include `baseline` in the player list.
The runner reverses player order on alternating rounds. Use longer
samples and more rounds for small differences. Never distribute benchmark
binaries. Rebuild without the benchmark flags for normal use.

## macOS movie clock check

Two Apple Silicon Release runs used a local two-hour, 24 fps, 160 × 90 H.264
MP4 with two silent AAC tracks and embedded captions. The second run also
opened a neighboring Russian SRT. Both switched audio tracks before sampling.
Use the video smoke procedure in AGENTS.md to repeat this check.

| Start | Interval | Run 1 p95 / max (ms) | Run 2 p95 / max (ms) |
| --- | ---: | ---: | ---: |
| 0:00:00 | 120 s | 70.1 / 73.4 | 27.5 / 30.9 |
| 1:00:00 | 10 s | 39.7 / 41.4 | 39.1 / 41.6 |
| 1:59:30 | 10 s | 39.2 / 41.7 | 40.5 / 44.2 |
| 0:01:00 | 10 s | 39.7 / 43.3 | 42.2 / 44.3 |

Neither run required a corrective seek during the measured intervals.
The absolute difference between AVPlayer time and the Rust source clock
excludes the first 1.5 seconds of each interval. Display scanout, speaker
latency and uninterrupted two-hour playback remain unmeasured.

## Apple Silicon 4K MKV checks

Run the Release desktop executable directly so the test process inherits
the interval setting. Use a disposable test directory, a synthetic silent
file and the offline FFmpeg plug-in. The example assumes a bundled plug-in.
The interval override applies only to the first stage of the sync smoke test.

```sh
YARIXAMP_VIDEO_SOAK_SECONDS=600 \
  "build/YarixAmp Desktop.app/Contents/MacOS/yarixamp-desktop" \
  --smoke-test --video-sync /path/to/silent-4k.mkv
```

The sustained load fixture was a 615-second, 5.86 GB file with 3840 × 2160
HEVC Main at 60 fps, 76.2 Mb/s and silent 48 kHz stereo AAC. A repeated
eight-second test pattern used two-second closed GOPs with B-frames.
Before the EBML check, one instrumented launch spent 20.9 s in the playlist
audio metadata reader and another 24.4 s reading metadata after starting
audio. The first frame check failed. With the fix and plug-in 1.4, the
packaged player reported a ready frame and track list 1.92 s after launch
in one run. File caching and concurrent workloads affect these timings.

### Decoded timing markers

The source and picture clocks alone cannot detect reordered frame timestamps.
A separate 16-second HEVC Main 10 fixture used 3840 × 2160 at 30 fps,
61.3 Mb/s, six-second closed GOPs, 48 kHz stereo AAC and four fragments.
Each second, a 100 ms white flash and an 880 Hz pulse started at 250 ms.
Inspect this file offline to avoid displaying flashes or playing tones.

Compare the first white frame timestamp in each second of the remuxed MP4
with the first decoded left-channel sample above 0.15 in absolute value
from the desktop PCM producer. Include its preloaded block. Allow one frame
for quantization. Across 16 pairs, the maximum difference was 116.9 ms with
plug-in 1.3 and 16.9 ms with 1.4. The latter preserves the distinction
between decode and presentation times during stream copy. These tests
exclude the latency of actual display and speaker hardware.

### Fragment handoff

The 60 fps fixture contains repeated sections with keyframes progressively
offset by 105, 210, 315 and 420 ms from the four-second boundaries. In a
600 s run using plug-in 1.3, p95 clock error was 37.9 ms, but the maximum
reached 420 ms and the player issued 62 corrective seeks. This failed the
400 ms limit. A separate 24 fps HEVC Main 10 fixture with six-second GOPs
reproduced the problem with plug-in 1.4. At source time 8.032 s, the
prepared player reported 4.000 s instead of 0.032 s into its fragment.
The standby player now seeks exactly to local zero before handoff.

Clock samples exclude the first 1.5 seconds of each interval. Progress gaps
include time between observations with a ready picture and advancing audio.
They do not count individual dropped frames or measure display refresh.

| 600 s run on the same 4K60 file | p95 / max clock difference | Corrective seeks | Longest progress gap |
| --- | ---: | ---: | ---: |
| 1.3, default standby position | 37.9 / 420.0 ms | 62 | 140.2 ms |
| 1.4, default standby position | 38.5 / 420.0 ms | 62 | 139.5 ms |
| 1.4, exact standby seek | 35.5 / 117.8 ms | 0 | 139.9 ms |

The final extracted build reported the first ready picture after 2.18 s,
collected 15,236 samples during the first interval, then passed seeks to
307.5, 585 and 60 s. Three consecutive paused seeks settled in 189 ms.
The runs overlapped on one machine. The startup numbers are single observations.

The two-hour 3840 × 2160 Main 10 timeline used a low-bitrate synthetic
pattern at 24 fps. Sampling the opening, 3600.1 s, 7170.2 s and 60 s
gave maxima of 85.4, 83.2, 80.3 and 72.0 ms with zero corrective seeks.
The paused seek sequence settled in 289 ms. Only those intervals were tested.
