# Desktop performance on macOS

## Playlist double-click checks

A local arm64 Release probe used a disposable profile and three six-minute
silent files (MP3, FLAC, M4A). It exercised the playlist double-click handler
18 times per run and explicitly drew the playlist and player. Times below
are milliseconds from simulated input to CPU-side draw completion. They
exclude compositor presentation and do not measure audible latency.

| Run | Requested title median / max | Both panels after playback progress median / max |
| --- | --- | --- |
| Before | No preview | 45.97 / 84.22 |
| After | 2.61 / 5.51 | 42.84 / 90.24 |
| After, 500 ms injected worker delay | 5.01 / 6.07 | 552.39 / 592.91 |

The original half-second stall did not reproduce on these local files.
The delay was injected only in a diagnostic build.

### Immediate playlist highlighting

A temporary arm64 Release probe at 1.5× used the same silent local files
and simulated 18 double-clicks. Each press submitted the playlist surface
before returning to the event loop. Median time through panel stacking and
the row handler was 0.80 ms for the first press and 0.80 ms for the second,
with maxima of 0.89 and 0.86 ms. These timings exclude OS input delivery
and physical display refresh. The first run failed the saved-position check
when the probe exited at zero immediately after switching. The rerun waited
for playback progress after the final selection and passed at 0.044 s.

### Library and search selection

An arm64 Release probe at 1.5× simulated 18 double-clicks per window state
using 60 silent WAV files. In the unfiltered catalog, first presses took
1.15 ms median and 2.18 ms maximum. With 30 search hits and whole-query
playback enabled, they took 5.63 ms median and 6.57 ms maximum. Second
presses took 0.19 and 0.84 ms median respectively. Each run checked that
the final playing row matched the last selection after format details
arrived. These are handler times, excluding display refresh and audio
startup. The first run before deferring format reads had first-press
medians of 5.38 and 1.10 ms, so the timings do not establish a speed
difference between filtered and unfiltered lists.

### Local switching to first mixer progress

On Linux, interactive output requests 512 frames per period and retries with
device defaults if rejected. At 48 kHz one requested period spans 10.67 ms.
This is a buffer request, not a measured end-to-end latency. The mixer test
`manual_switch_replaces_old_audio_within_one_linux_period` alternates sample
polarity and checks the last sample of each period.

On Wayland, select rows during playback and double-click successive tracks
in both the playlist and library. Check that the highlight follows the first
press and the title follows the second. Compare with the device probe below
to separate UI delays from time to first mixer progress. Check audible output
separately on PipeWire.

On an arm64 Mac at 44.1 kHz, the Release worker selected the three silent
files above every 45–81 ms. Each run measured the initial device open and
30 subsequent switches in milliseconds, polling the new source clock every
100 µs. This excludes GUI dispatch and downstream hardware or Bluetooth latency.

| Output and decoder | Cold | Warm median | Warm p95 | Warm max |
| --- | ---: | ---: | ---: | ---: |
| Fixed 2048 frames, serial | 180.86 | 24.35 | 40.92 | 42.09 |
| Device default, serial | 141.26 | 7.81 | 14.79 | 17.69 |
| Device default, two concurrent opens allowed | 141.36 | 8.51 | 15.62 | 16.81 |

The buffer change accounts for most of the measured improvement. A follow-up
run with cancellation enabled measured 6.96 ms median, 14.07 ms p95 and
14.13 ms maximum across 30 switches.

With four reusable workers, a run using four silent files (MP3, FLAC,
M4A and a second FLAC) measured 7.08 ms median, 15.26 ms p95 and 15.68 ms
maximum across 30 switches. The probe then held three consecutive loads
inside the gain callback. From the first selection to mixer progress on
the fourth track took 11.47 ms. All three blocked loads observed cancellation
after the probe released them.

### Saturated local decoder pool

The device probe now blocks all four workers inside the gain callback.
The fifth selection uses one replaceable instance of the desktop binary
in decoder mode. It runs before UI initialization and sends bounded PCM
blocks through a private pipe. The host relays samples to the mixer, requests
gain asynchronously and skips gapless preloading during fallback playback.
New selections and Stop terminate the child. The pool remains capped at four.
This does not make an unreadable file playable or guarantee OS startup time.

On a freshly signed copy the first five-selection sequence took 266.92 ms
to mixer progress, then 23.10 ms on repeat. In the final run after launching
the signed app with a silent FLAC, the sequence took 34.73 ms, followed by
three replacements at 13.03, 23.24 and 11.52 ms. Seeking and Stop completed
before the four blocked loads were released. The 30 normal switches in that
run measured 7.45 ms median, 11.85 ms p95 and 12.64 ms maximum.
The local_decoder integration test compares a FLAC segment and a seek
byte for byte with the in-process decoder.

Build the desktop first. On macOS set YARIXAMP_TEST_APP to the freshly
built bundle if it is outside build/. Use silent tracks longer than two seconds
and a local audio output.

```sh
YARIXAMP_SWITCH_AUDIO="/tmp/test.mp3:/tmp/test.flac:/tmp/test.m4a:/tmp/second.flac" cargo test --release --locked -p yarixamp-desktop switch_on_device -- --ignored --nocapture
```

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
over 500 ms. A pause, stop or static log for 500 ms during playback
also fails the probe. Each sample can run for up to 7200 seconds.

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

## Historical macOS movie clock check

These measurements and the following MKV conversion measurements predate
the current system-only H.264, HEVC and AAC paths.
Use MJPEG with PCM in MOV and the current converter for new measurements.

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
  "build/YarixAmp.app/Contents/MacOS/YarixAmp" \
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

## Windows and Linux 4K VP8 decoder check

Use manual dispatch with `video_only` selected for Windows x64, Linux x64
and Linux ARM64 without publishing or making a draft. The regular release
requires the short sync checks only. Download the Video-checks artifacts for the
fixture metadata, codec configuration, seek and timing logs.

Run from the repository root after building the local codecs. Use Bash
(Git Bash on Windows), Python 3, ffprobe and FFmpeg with libvpx.
Allow about 4 GB of temporary space. The external tools only create the
synthetic fixture, which must stay under build/.

```sh
bash scripts/tests/movie_soak.sh
YARIXAMP_PACE_VIDEO=1 cargo test --locked --release -p yarixamp-core --features local-playback --lib movie_uhd_soak -- --ignored --nocapture
```

The script repeats a four-second moving pattern into one indexed 604-second
MKV with continuous timestamps. It requires VP8 at 3840x2160,
30 fps and at least 30 Mbit/s. The decoder converts every frame to BGR0
and reads stereo audio from FLAC. A white patch and tone repeat once per
second. Check 18,000 frames against the sample clock, require at most
80 ms between markers and less than 500 ms peak deadline overrun. Then
seek to 599, 61 and 301 seconds and recheck the markers.

Omit YARIXAMP_PACE_VIDEO to benchmark throughput. This estimates backlog
by accumulating time beyond each frame budget and draining it on faster frames. YARIXAMP_VIDEO_SOAK_SECONDS shortens the continuous
interval for diagnostics. These are software decoder measurements. They
exclude window painting, audio device queues and physical display latency.
Repeat with a real film and a physical output on each target before
claiming end-to-end real-time playback.

### Apple Silicon reference for the open codec build

The restricted decoder read 180 frames of a 38.61 Mbit/s 4K30 VP8 file
in 6.01 seconds at playback pace. The 95th percentile was 4.4 ms per frame,
maximum 23.4 ms. The largest marker delta was 8 ms. Seeks to 599, 61
and 301 seconds took 15.9, 14.4 and 15.5 ms. The full 600-second native
VP8 checks on Windows and Linux remain pending. These samples exclude
presentation and output.

A separate unpaced run on the same Mac processed all 18,000 frames of
600 seconds of video in 62.84 seconds. The 95th percentile was 8.4 ms,
the slowest frame took 20.7 ms and the maximum marker delta was 8 ms.
The seeks to 599, 61 and 301 seconds took 20.3, 16.4 and 16.3 ms.
This measures decoder throughput, not ten minutes of wall-clock playback.

### Historical HEVC reference before removal

Do not use these results for the current codec set.

The Mac test override used the restricted FFmpeg build with the Rust test
profile, not the shipping AVFoundation player. The synthetic MKV averaged
42.96 Mbit/s. On an eight-second throughput sample, raising the UHD
thread limit from two to four reduced elapsed time from 3.47 s to 2.65 s
and p95 frame time from 18.8 to 11.1 ms. These are single runs.

| 600 s interval, 18,000 frames | Elapsed | p95 frame | Max frame | Peak backlog | Worst marker delta |
| --- | ---: | ---: | ---: | ---: | ---: |
| Unpaced, other builds running, failed | 235.78 s | 16.4 ms | 111.3 ms | 1085.5 ms estimated | 8 ms |
| Paced, no parallel builds, passed | 600.01 s | 13.1 ms | 63.3 ms | 29.9 ms at startup | 8 ms |

The unpaced failure has no confirmed cause. The paced run kept the same
500 ms threshold. Seeks to 599, 61 and 301 s took 43.2, 45.4 and 46.0 ms
to read the test samples and picture. Corresponding deltas were 8, 3 and
3 ms. Windows and Linux native runs are pending.

## Phase 15.0 — Direct output and rapid selection

Use a dedicated output and lower the amplifier volume first. The ignored test
uses unity gain and temporarily requests exclusive access. Supply two local
silent stereo WAVs with different supported rates. The test decodes both
inputs to verify silence before selecting either device mode. On Windows
use the platform path separator in YARIXAMP_SWITCH_AUDIO.

```sh
YARIXAMP_TEST_OUTPUT="coreaudio:BuiltInSpeakerDevice" \
YARIXAMP_SWITCH_AUDIO="/tmp/silent44100.wav:/tmp/silent48000.wav" \
cargo test --offline --locked -p yarixamp-desktop direct_rate_switches -- --ignored --nocapture
```

On Apple Silicon with the built-in speakers, the debug build processed 30
warm switches per case. Each selection included seven queued replacements.
The test checks the last row and the opened stream rate. Times measure the
interval from submitting a burst to first observed mixer progress. They do
not measure speaker latency or establish uninterrupted digital delivery.

| Output mode | Rates (kHz) | Median (ms) | p95 (ms) | Max (ms) |
| --- | --- | ---: | ---: | ---: |
| Match | 44.1 | 4.93 | 10.44 | 10.45 |
| Match | 44.1 / 48 | 268.79 | 277.94 | 284.86 |
| Bit-perfect | 44.1 | 8.91 | 19.22 | 21.56 |
| Bit-perfect | 44.1 / 48 | 275.42 | 282.44 | 283.22 |

The first cold open took 1.05 s. Earlier alternating-rate medians were
317 ms and 527 ms respectively. The earlier probe included an extra WAV
decoder lookup inside the timed section. The revised probe reads rates in
advance. The Mac now retains the device lease across rate changes and
uses the device buffer size. The CLI also passed a separate run with
nominal rates observed in macOS at 44.1 → 48 → 44.1 → 48 kHz and 44.1
after exit. A competing exclusive open and an absent endpoint both failed.

For the decode-to-mixer check, set YARIXAMP_TEST_FFMPEG to a local ffmpeg
executable to include generated FLAC copies, then run
`cargo test --locked -p yarixamp-core --features playback --test player direct_wav`.
Use `--lib playback::output` instead of `--test player direct_wav` for
disconnect injection and mid-frame switch tests. Before claiming hardware
bit accuracy, capture a digital loopback at each source rate, align on the
first nonzero frame and compare all integer samples including the final
frame. Check physical unplug while playing and paused with other outputs
muted. Playback must stop without rerouting. Repeat after reconnect.

### Mixed-rate bit-perfect transitions

The desktop app can prepare one local decoder in the last second. The CLI
and desktop poll every 10 ms during the final 120 ms of direct playback.
On the same built-in Mac output, 11 CLI transitions between alternating
200 ms silent stereo 24-bit WAVs at 44.1 and 48 kHz had a median interval
between track announcements of 502.67 ms before and 471.82 ms after.
This includes the track itself and measures control timing only.

Repeating the desktop burst test above gave a mixed-rate median of
270.66 ms, p95 of 276.03 ms and maximum of 277.10 ms. Same-rate results
were 7.63, 11.33 and 12.17 ms. The small manual change is within run
variation. Keeping the Mac stream running during clock changes took
333 ms and polling the device every millisecond took 278 ms. Neither
experiment shipped.

Silent fixtures bypass the manual quiet-frame search. With active audio,
the old track may play up to 3 ms of additional source frames while the
player looks for both channels at or below 0.005 full scale. The worker
waits at most 25 ms for the callback before proceeding. Verify audible
clicks and final hardware frames separately on each DAC.

### Android USB handoff

PlaybackCheck on the Android 17 ARM64 emulator exercises 12 streaming
AudioTracks with stereo float silence, a simulated route and a forced
disconnect. The production selector also rejects the missing USB device.

A separate local probe substituted only the device selection callbacks
and ran the Rust writer through JNI with silent 500 ms stereo 24-bit WAVs.
Two automatic changes (44.1 → 48 → 96 kHz) and seven manual selections
(96 → 44.1 → 48 → 44.1 → 96 → 48 → 48 kHz) used eight tracks and one
final restore. For the four consecutive manual changes after the first
44.1 kHz selection, intervals between stream creations fell from 180–187 ms
with the default queue to 110–114 ms with a 40 ms target. Each interval
includes a deliberate 40 ms wait. Underrun counts were zero before draining
and one after the writer stopped. The player requests the full buffer
again if starvation occurs during writes.

These timings exclude physical USB clock lock. Verify the digital tail,
startup, rate readout, unplug and restoration on a physical DAC before
making claims about audible gaps or clicks.

## Phase 16.1 — Playback stability and upgrades

Generate a disposable stereo FLAC with exact opposite channel values.
The ignored test checks all 317,520,000 frames, checks position every
second and expects completion at the end. It uses an in-memory mixer.

```sh
mkdir -p build
ffmpeg -nostdin -f lavfi -i 'aevalsrc=0.125|-0.125:s=44100:d=7200' -sample_fmt s16 -c:a flac build/long.flac
YARIXAMP_LONG_FLAC="$PWD/build/long.flac" cargo test --release --locked -p yarixamp-core --features playback --test player long_flac_playback -- --ignored
```

The first harness omitted the stereo output configuration and failed
before playback. With stereo output and unity volume, the macOS arm64
Release probe passed twice in 8.78 and 8.74 seconds. This is accelerated
decode time, not two hours of device playback.

Set `YARIXAMP_SWITCH_ROUNDS=20` for the silent switch_on_device probe above.
With MP3, FLAC, M4A and 96 kHz WAV, 20 groups of 30 timed switches plus
one warm-up per group took 44.69 seconds including decoder recovery.
Group medians ranged from 0.51 to 2.62 ms, group p95 from 9.52 to 19.29 ms
and the slowest switch took 20.74 ms. First progress with four blocked
workers took 162.56 ms, then isolated replacements took 9–23 ms.
These measure mixer progress, not acoustic latency. Physical footprint
sampled every 500 ms peaked at 7.77 MiB in the test process, excluding
children. The early and final five-second medians were 6.98 and 6.81 MiB.

A muted Afterglow 1.5× GUI probe sampled footprint once per second.
The 300.4 s run peaked at 30.39 MiB. The first and final 30 s medians
were 29.31 and 28.42 MiB. macOS leaks reported zero leaked bytes in
one snapshot with restricted process inspection. Progress lagged by
about 1.4 s during inspection and the window reported occlusion at the
end. Discard this run for timing. Another run stopped reporting frames
at 2.10 s until interrupted at 54 s. The macOS log for that process
shows a remote Pause handled successfully and a Playing to Paused
transition 3 ms after delivery. The audio control thread was waiting
for a command and AppKit was waiting for events. Four overlapping launch
checks alone did not reproduce the pause. The sender is unknown.

The benchmark build now skips macOS remote command registration and
Now Playing publication. Normal builds retain both. Benchmark transport
transitions record the command category and position without media paths.
A pause or stop is reported separately from a stalled frame trace.
For a two-hour real-time run with the instrumented executable above:

```sh
caffeinate -di python3 scripts/benchmark_desktop.py rust --play-only --scale 1.5 --rounds 1 --seconds 7200
```

A separate live sampler initially stopped after 39 s when it read a
partial frame line. It was restarted with incomplete lines buffered.
The requested early quit at 38 min 37 s triggered the external sampler's
two-hour liveness assertion. The app saved its session normally. A
separate check of the complete trace and saved JSON gave the following
results for the shortened run (silent stereo WAV, macOS arm64, Afterglow
1.5×, Release with benchmark instrumentation):

- 60,808 frame records, no reported occlusion or playback interruption.
- Maximum observed interval between frame batches 74.3 ms with 50 ms
  polling. Largest position step 55.1 ms. The final frame and saved
  position both reported 2317.467596 s.
- Physical footprint peaked at 29.38 MiB. The first and last 290 samples
  had medians of 26.16 and 27.97 MiB. Median RSS was 74.78 MiB.
- No two-hour real-time or audible continuity claim. The accelerated
  FLAC test above is separate.

An isolated 90.81 s rerun without inspection recorded 2,298 frames,
a maximum reported position step of 46.44 ms, peak footprint of
29.47 MiB and a saved position of 90.94 s on normal exit. The device
resume test passed from 42 s. The benchmark now also checks for a static
frame log during playback. At 1.5× it passed a normal run and detected
740 ms without log growth during an injected 850 ms suspension.
These short measurements cannot rule out slow leaks or audible gaps.

A disposable 1.0.3 portable profile retained its M3U8 bytes, duplicate
Unicode entries, shuffle order, EQ, balance and position after two
1.0.4 launches. Legacy bitmap ID 0 maps to 1. The original upgrade
reset size 11 to 13. Only the old default pair (0, 9) now gets size 13.
