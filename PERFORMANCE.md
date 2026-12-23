# Desktop performance on macOS

## Phase 5.7 results

Apple M5, 16 GiB, macOS 27.2.1. Native arm64 Release builds. The reference
is the Swift app in this checkout. The baseline is the Rust GUI before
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

- Each sample uses a fresh temporary profile, the classic skin and only the
  main window. Playback uses a locally generated 44.1 kHz stereo PCM WAV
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
The script rejects stalled playback and retries up to twice.

```sh
mkdir -p build/perf
cargo build --locked -p yarixamp-desktop --release --features benchmark
cp target/release/yarixamp-desktop build/perf/rust
xcodebuild -quiet -scheme YarixAmp -configuration Release \
  -destination "platform=macOS,arch=$(uname -m)" -derivedDataPath build/perf/swift \
  SWIFT_ACTIVE_COMPILATION_CONDITIONS=YARIXAMP_BENCHMARK \
  ONLY_ACTIVE_ARCH=YES CODE_SIGN_IDENTITY=- build
caffeinate -di python3 scripts/benchmark_desktop.py rust swift \
  --rounds 2 --seconds 3 > build/perf/results.jsonl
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
latency, high-resolution decoding and uninterrupted two-hour playback
remain unmeasured.
