#!/usr/bin/env bash
# Only the fixture generator uses an external encoder. No input files or network.
set -euo pipefail
mkdir -p build
ffmpeg -nostdin -hide_banner -v error -y \
  -f lavfi -i 'testsrc2=size=3840x2160:rate=30:duration=4' \
  -f lavfi -i 'sine=frequency=880:sample_rate=48000:duration=4' \
  -vf "drawbox=w=128:h=128:color=black:t=fill,drawbox=w=128:h=128:color=white:t=fill:enable='lt(mod(n,30),3)',format=yuv420p" \
  -af "volume='if(lt(mod(t,1),0.10),1,0)':eval=frame" \
  -c:v libvpx -deadline realtime -cpu-used 6 -threads 4 -g 30 \
  -b:v 40M -c:a flac build/uhd-pulse.mkv
ffmpeg -nostdin -hide_banner -v error -y -stream_loop 150 -i build/uhd-pulse.mkv -c copy build/uhd-soak.mkv
ffprobe -v error -select_streams v:0 -show_entries stream=codec_name,profile,width,height,pix_fmt,avg_frame_rate:format=duration,bit_rate -of json build/uhd-soak.mkv > build/movie-fixture.log
cat build/movie-fixture.log
python=python3
if [[ "${RUNNER_OS:-}" == Windows ]]; then python=python; fi
"$python" - <<'PYTHON'
import json
with open("build/movie-fixture.log") as f:
    movie = json.load(f)
v, = movie["streams"]
assert (v["codec_name"], v["pix_fmt"]) == ("vp8", "yuv420p")
assert (v["width"], v["height"], v["avg_frame_rate"]) == (3840, 2160, "30/1")
assert 603.9 <= float(movie["format"]["duration"]) <= 604.1
assert int(movie["format"]["bit_rate"]) >= 30_000_000
PYTHON
