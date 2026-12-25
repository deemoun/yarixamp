#!/usr/bin/env bash
# Build the local reader only. No URL protocols, programs, devices or encoders.
set -euo pipefail
cd "$(dirname "$0")/.."
version=9.0.2
sha=8c3850283eb25fa026482078a04051e0be17347b09ef81a0849bec15a96e002e
archive="vendor/FFmpeg/ffmpeg-$version.tar.xz"
mkdir -p build/video-codecs
if command -v sha256sum >/dev/null; then
    echo "$sha  $archive" | sha256sum -c -
else
    echo "$sha  $archive" | shasum -a 256 -c -
fi
cd build/video-codecs
if [[ "${1:-}" == --verify-cache ]]; then
    test -f complete
    cmp video-codecs.txt ../../scripts/video-codecs.txt
    for lib in avcodec avformat avutil swscale swresample; do
        [[ -s "lib$lib/lib$lib.a" || -s "lib$lib/$lib.lib" || -s "lib$lib/lib$lib.lib" ]]
    done
else
    if [[ -e complete ]]; then unlink complete; fi
    # Do not let removed decoder objects survive a change to the allowlist.
    if [[ -e ffbuild/config.mak ]]; then make clean > clean.log; fi
    tar -xJf "../../$archive" --strip-components=1
    flags=()
    case "$(uname -s)" in
        MINGW*|MSYS*)
            export PATH="$(dirname "$(command -v cl.exe)"):$PATH"
            flags=(--toolchain=msvc --arch=x86_64 --extra-cflags=-MT) ;;
        Darwin) flags=(--disable-videotoolbox --disable-audiotoolbox) ;;
    esac
    ./configure "${flags[@]}" --disable-autodetect --disable-network --disable-everything \
        --disable-programs --disable-doc --disable-debug --disable-shared --enable-static \
        --disable-avdevice --disable-avfilter --disable-encoders --disable-muxers --disable-protocols \
        --enable-swscale --enable-swresample --enable-demuxer=matroska,avi,mov,aac \
        --enable-decoder=mjpeg,vp8,ffv1,mp3float,opus,vorbis,flac,alac,pcm_s16le,pcm_s24le,pcm_f32le,pcm_u8 \
        --enable-parser=aac,mjpeg,vp8,mpegaudio,opus,vorbis,flac >configure.log
fi
if grep -Fxq '#define ARCH_X86_64 1' config.h; then
    grep -Fx '#define HAVE_X86ASM 1' config.h
fi
cmp COPYING.LGPLv2.1 ../../vendor/FFmpeg/COPYING.LGPLv2.1
grep -Fx '#define FFMPEG_LICENSE "LGPL version 2.1 or later"' config.h
if grep -E '^#define (CONFIG_(GPL|NONFREE|NETWORK|VERSION3|.*_PROTOCOL|.*_ENCODER|.*_MUXER)) 1$' config*.h; then exit 1; fi
sed -nE 's/^#define CONFIG_([A-Z0-9_]+_(DECODER|DEMUXER)) 1$/\1/p' config_components.h | LC_ALL=C sort > video-codecs.txt
diff -u ../../scripts/video-codecs.txt video-codecs.txt
if [[ "${1:-}" == --verify-cache ]]; then exit 0; fi
make -j4 >make.log 2>&1 || { tail -50 make.log; exit 1; }
touch complete
