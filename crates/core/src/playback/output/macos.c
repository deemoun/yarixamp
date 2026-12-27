#include <CoreAudio/CoreAudio.h>
#include <CoreFoundation/CoreFoundation.h>
#include <stdbool.h>
#include <stdlib.h>
#include <unistd.h>

typedef struct {
    AudioDeviceID id;
    double prior, requested;
    bool owned;
} Lease;

static const AudioObjectPropertyAddress rate = {kAudioDevicePropertyNominalSampleRate, kAudioObjectPropertyScopeGlobal, 0};
static const AudioObjectPropertyAddress hog = {kAudioDevicePropertyHogMode, kAudioObjectPropertyScopeGlobal, 0};

static bool read_rate(Lease *l, double *value) {
    UInt32 size = sizeof(*value);
    return !AudioObjectGetPropertyData(l->id, &rate, 0, NULL, &size, value);
}

void yarix_release(Lease *l) {
    double current;
    if (l->prior != l->requested && read_rate(l, &current) && current == l->requested &&
        !AudioObjectSetPropertyData(l->id, &rate, 0, NULL, sizeof(double), &l->prior)) {
        // Nominal rate changes are asynchronous. Avoid racing the next track's lease.
        for (int i = 0; i < 100 && read_rate(l, &current) && current == l->requested; ++i)
            usleep(5000);
    }
    if (l->owned) {
        pid_t owner = -1;
        UInt32 size = sizeof(owner);
        if (!AudioObjectGetPropertyData(l->id, &hog, 0, NULL, &size, &owner) && owner == getpid()) {
            owner = -1;
            AudioObjectSetPropertyData(l->id, &hog, 0, NULL, sizeof(owner), &owner);
        }
    }
    free(l);
}

static bool stereo_pcm(Lease *l) {
    AudioObjectPropertyAddress addr = {kAudioDevicePropertyStreams, kAudioObjectPropertyScopeOutput, 0};
    AudioStreamID stream;
    UInt32 size = sizeof(stream);
    if (AudioObjectGetPropertyData(l->id, &addr, 0, NULL, &size, &stream) || size != sizeof(stream)) return false;
    addr = (AudioObjectPropertyAddress){kAudioStreamPropertyPhysicalFormat, kAudioObjectPropertyScopeGlobal, 0};
    AudioStreamBasicDescription format;
    size = sizeof(format);
    return !AudioObjectGetPropertyData(stream, &addr, 0, NULL, &size, &format)
        && format.mFormatID == kAudioFormatLinearPCM && format.mSampleRate == l->requested
        && format.mChannelsPerFrame == 2 && format.mBitsPerChannel >= 24;
}

bool yarix_rate_valid(Lease *l) {
    double current;
    AudioObjectPropertyAddress alive = {kAudioDevicePropertyDeviceIsAlive, kAudioObjectPropertyScopeGlobal, 0};
    UInt32 connected = 0, bytes = sizeof(connected);
    if (AudioObjectGetPropertyData(l->id, &alive, 0, NULL, &bytes, &connected) || !connected ||
        !read_rate(l, &current) || current != l->requested) return false;
    if (!l->owned) return true;
    pid_t owner = -1;
    UInt32 size = sizeof(owner);
    return !AudioObjectGetPropertyData(l->id, &hog, 0, NULL, &size, &owner)
        && owner == getpid() && stereo_pcm(l);
}

bool yarix_set_rate(Lease *l, UInt32 hz) {
    double current;
    if (!read_rate(l, &current) || current != l->requested) return false;
    if (l->requested != hz) {
        double target = hz;
        if (AudioObjectSetPropertyData(l->id, &rate, 0, NULL, sizeof(target), &target)) return false;
        l->requested = target;
    }
    for (int i = 0; i < 100; ++i) {
        if (yarix_rate_valid(l)) return true;
        usleep(10000);
    }
    return false;
}

Lease *yarix_acquire(const char *uid, bool exclusive) {
    CFStringRef name = CFStringCreateWithCString(NULL, uid, kCFStringEncodingUTF8);
    if (!name) return NULL;
    AudioObjectPropertyAddress addr = {kAudioHardwarePropertyTranslateUIDToDevice, kAudioObjectPropertyScopeGlobal, 0};
    AudioDeviceID id = 0;
    UInt32 size = sizeof(id);
    OSStatus result = AudioObjectGetPropertyData(kAudioObjectSystemObject, &addr, sizeof(name), &name, &size, &id);
    CFRelease(name);
    if (result || !id) return NULL;
    Lease *l = calloc(1, sizeof(*l));
    if (!l) return NULL;
    l->id = id;
    if (!read_rate(l, &l->prior) || l->prior <= 0) { free(l); return NULL; }
    l->requested = l->prior;
    if (exclusive) {
        // A wireless device can expose a PCM stream before lossy encoding.
        addr = (AudioObjectPropertyAddress){kAudioDevicePropertyTransportType, kAudioObjectPropertyScopeGlobal, 0};
        UInt32 transport = 0;
        size = sizeof(transport);
        if (AudioObjectGetPropertyData(id, &addr, 0, NULL, &size, &transport) ||
            transport == kAudioDeviceTransportTypeBluetooth || transport == kAudioDeviceTransportTypeBluetoothLE ||
            transport == kAudioDeviceTransportTypeAirPlay) goto fail;
        pid_t owner = -1;
        size = sizeof(owner);
        if (AudioObjectGetPropertyData(id, &hog, 0, NULL, &size, &owner) || owner != -1) goto fail;
        owner = getpid();
        if (AudioObjectSetPropertyData(id, &hog, 0, NULL, size, &owner)) goto fail;
        l->owned = true;
        if (AudioObjectGetPropertyData(id, &hog, 0, NULL, &size, &owner) || owner != getpid()) goto fail;
    }
    return l;
fail:
    yarix_release(l);
    return NULL;
}
