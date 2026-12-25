// System AAC only. Extract local descriptors here, never pass a URL to Android.
#include <media/NdkMediaCodec.h>
#include <media/NdkMediaExtractor.h>
#include <stdlib.h>
#include <string.h>

#define MIME "audio/mp4a-latm"
typedef struct {
    AMediaExtractor *extractor;
    AMediaCodec *codec;
    bool draining, ended;
    int32_t hz, channels, input_hz;
    int64_t seek_us, pts;
} Decoder;

void radio_aac_close(Decoder *d) {
    if (d->codec) AMediaCodec_delete(d->codec);
    if (d->extractor) AMediaExtractor_delete(d->extractor);
    free(d);
}

static bool start(Decoder *d, AMediaFormat *format) {
    d->codec = AMediaCodec_createDecoderByType(MIME);
    return d->codec && AMediaCodec_configure(d->codec, format, NULL, NULL, 0) == AMEDIA_OK
        && AMediaCodec_start(d->codec) == AMEDIA_OK;
}

Decoder *android_aac_open(int fd, int64_t length, int64_t *duration) {
    Decoder *d = calloc(1, sizeof(*d));
    if (!d) return NULL;
    d->extractor = AMediaExtractor_new();
    if (!d->extractor ||
        AMediaExtractor_setDataSourceFd(d->extractor, fd, 0, length) != AMEDIA_OK) goto fail;
    size_t count = AMediaExtractor_getTrackCount(d->extractor);
    for (size_t i = 0; i < count; ++i) {
        AMediaFormat *f = AMediaExtractor_getTrackFormat(d->extractor, i);
        if (!f) continue;
        const char *mime = NULL;
        if (AMediaFormat_getString(f, "mime", &mime) && mime && !strcmp(mime, MIME)) {
            AMediaFormat_getInt64(f, "durationUs", duration);
            bool ok = AMediaExtractor_selectTrack(d->extractor, i) == AMEDIA_OK && start(d, f);
            AMediaFormat_delete(f);
            if (ok) return d;
            break;
        }
        AMediaFormat_delete(f);
    }
fail:
    radio_aac_close(d);
    return NULL;
}

Decoder *radio_aac_open(uint32_t hz, uint32_t channels, uint16_t config) {
    Decoder *d = calloc(1, sizeof(*d));
    if (!d) return NULL;
    AMediaFormat *f = AMediaFormat_new();
    if (f) {
        uint8_t csd[] = {config >> 8, config & 255};
        AMediaFormat_setString(f, "mime", MIME);
        AMediaFormat_setInt32(f, "sample-rate", hz);
        AMediaFormat_setInt32(f, "channel-count", channels);
        AMediaFormat_setBuffer(f, "csd-0", csd, sizeof(csd));
        d->input_hz = hz;
        bool ok = start(d, f);
        AMediaFormat_delete(f);
        if (ok) return d;
    }
    radio_aac_close(d);
    return NULL;
}

bool android_aac_seek(Decoder *d, int64_t us) {
    if (AMediaExtractor_seekTo(d->extractor, us, AMEDIAEXTRACTOR_SEEK_PREVIOUS_SYNC) != AMEDIA_OK
        || AMediaCodec_flush(d->codec) != AMEDIA_OK) return false;
    d->draining = d->ended = false;
    d->seek_us = us;
    return true;
}

static int output(Decoder *d, float *pcm, int capacity, int timeout) {
    AMediaCodecBufferInfo info = {0};
    ssize_t i = AMediaCodec_dequeueOutputBuffer(d->codec, &info, timeout);
    if (i == AMEDIACODEC_INFO_OUTPUT_FORMAT_CHANGED || (i >= 0 && !d->channels)) {
        AMediaFormat *f = AMediaCodec_getOutputFormat(d->codec);
        if (!f) return -1;
        int32_t encoding = 2;
        AMediaFormat_getInt32(f, "pcm-encoding", &encoding);
        bool valid = encoding == 2 && AMediaFormat_getInt32(f, "sample-rate", &d->hz)
            && AMediaFormat_getInt32(f, "channel-count", &d->channels)
            && d->hz >= 8000 && d->hz <= 192000 && d->channels >= 1 && d->channels <= 8;
        AMediaFormat_delete(f);
        if (!valid) return -1;
    }
    if (i < 0) return i < AMEDIACODEC_INFO_OUTPUT_BUFFERS_CHANGED ? -1 : 0;
    d->ended = (info.flags & AMEDIACODEC_BUFFER_FLAG_END_OF_STREAM) != 0;
    size_t size = 0;
    uint8_t *buf = AMediaCodec_getOutputBuffer(d->codec, i, &size);
    int n = info.size / 2;
    if (info.size < 0 || info.size % (2 * d->channels) || n > capacity || info.offset < 0 ||
        (n && (!buf || (size_t)info.offset + info.size > size))) n = -1;
    if (n > 0) {
        int skip = 0;
        if (d->seek_us > 0 && info.presentationTimeUs < d->seek_us) {
            double frames = (d->seek_us - (double)info.presentationTimeUs) * d->hz / 1000000.;
            skip = frames >= n / d->channels ? n : (int)frames * d->channels;
        }
        n -= skip;
        if (n) d->seek_us = 0;
        for (int k = 0; k < n; k++) {
            int16_t sample;
            memcpy(&sample, buf + info.offset + 2 * (k + skip), 2);
            pcm[k] = sample / 32768.f;
        }
    }
    AMediaCodec_releaseOutputBuffer(d->codec, i, false);
    return n;
}

// One ADTS access unit per call for radio. Local playback pumps the extractor until PCM arrives.
int radio_aac_decode(Decoder *d, const uint8_t *packet, int len, float *pcm, int capacity,
                     uint32_t *rate, uint32_t *channels) {
    int written = 0;
    for (int attempt = 0; attempt < 100 && !d->ended; attempt++) {
        bool sent = false;
        if (!d->draining) {
            ssize_t i = AMediaCodec_dequeueInputBuffer(d->codec, 1000);
            if (i >= 0) {
                size_t size = 0;
                uint8_t *buf = AMediaCodec_getInputBuffer(d->codec, i, &size);
                if (!buf) return -1;
                int64_t pts = d->pts;
                if (d->extractor) {
                    ssize_t bytes = AMediaExtractor_getSampleSize(d->extractor);
                    if (bytes > 0) {
                        if ((size_t)bytes > size || bytes > 1048576 ||
                            AMediaExtractor_readSampleData(d->extractor, buf, size) != bytes) return -1;
                        pts = AMediaExtractor_getSampleTime(d->extractor);
                        AMediaExtractor_advance(d->extractor);
                        len = (int)bytes;
                    } else len = 0;
                } else if (len) {
                    int header = packet[1] & 1 ? 7 : 9;
                    if (len <= header || (size_t)(len - header) > size) return -1;
                    len -= header;
                    memcpy(buf, packet + header, len);
                    d->pts += 1024000000LL / d->input_hz;
                }
                d->draining = len == 0;
                if (AMediaCodec_queueInputBuffer(d->codec, i, 0, len, pts,
                    len ? 0 : AMEDIACODEC_BUFFER_FLAG_END_OF_STREAM) != AMEDIA_OK) return -1;
                sent = true;
            } else if (i != AMEDIACODEC_INFO_TRY_AGAIN_LATER) return -1;
        }
        int n = output(d, pcm + written, capacity - written, sent && !d->draining ? 1000 : 10000);
        if (n < 0) return -1;
        written += n;
        *rate = d->hz;
        *channels = d->channels;
        if (d->extractor || d->draining) {
            if (written) return written;
        } else if (sent) return written;
    }
    return d->ended ? written : -1;
}
