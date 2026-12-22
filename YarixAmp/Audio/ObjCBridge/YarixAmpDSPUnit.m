#import "YarixAmpDSPUnit.h"
#include "../../../crates/core/include/yarixamp.h"
#import <stdatomic.h>
#import <sys/mman.h>
#import <fcntl.h>
#import <unistd.h>

enum { YarixAmpDSPMaxChannels = 8 };

/// Everything the render block touches: plain memory, set while render resources are (de)allocated
typedef struct {
    YarixAmpMix *mix;
    YarixAmpGraph *graph;
    AudioBufferList *extra[2];
    void *planes[2][YarixAmpDSPMaxChannels];
    _Atomic int resetPending;
    uint8_t *base;
    size_t size;
    float *in;
    float *out;
    _Atomic uint64_t *written;
    _Atomic uint64_t *processed;
    uint32_t channels;
    uint32_t frames;
    uint32_t latency;
    uint64_t silentUntil;
    _Atomic int flushPending;
    uint64_t wet;
    uint64_t dry;
    AudioBufferList *input;
    void *inputData[YarixAmpDSPMaxChannels];
    uint32_t maxFrames;
} YarixAmpDSPState;

/// One block: into `in`, and out of `out` (or `in`, unprocessed) `latency` frames back
static void YarixAmpDSPProcess(void *context, void *output, uint32_t n) {
    YarixAmpDSPState *s = context;
    AudioBufferList *abl = output;
    if (!s->base || abl->mNumberBuffers != s->channels) return;
    const uint32_t ch = s->channels;
    const uint64_t mask = s->frames - 1;
    uint64_t w = atomic_load_explicit(s->written, memory_order_relaxed);
    if (atomic_exchange_explicit(&s->flushPending, 0, memory_order_acq_rel)) s->silentUntil = w;
    for (uint32_t c = 0; c < ch; c++) {
        const float *src = abl->mBuffers[c].mData;
        for (uint32_t f = 0; f < n; f++) s->in[((w + f) & mask) * ch + c] = src[f];
    }
    uint64_t p = atomic_load_explicit(s->processed, memory_order_acquire);
    int64_t start = (int64_t)w - (int64_t)s->latency;
    // Processed up to the end of this block, and not a counter from nowhere
    bool wet = p <= w + n && (int64_t)p >= start + (int64_t)n;
    const float *ring = wet ? s->out : s->in;
    for (uint32_t c = 0; c < ch; c++) {
        float *dst = abl->mBuffers[c].mData;
        for (uint32_t f = 0; f < n; f++) {
            int64_t k = start + f;
            dst[f] = (k < 0 || (uint64_t)k < s->silentUntil) ? 0 : ring[((uint64_t)k & mask) * ch + c];
        }
    }
    if (wet) s->wet += n; else s->dry += n;
    atomic_store_explicit(s->written, w + n, memory_order_release);
}

@implementation YarixAmpDSPUnit {
    AUAudioUnitBus *_inputBus;
    AUAudioUnitBus *_outputBus;
    AUAudioUnitBusArray *_inputBusArray;
    AUAudioUnitBusArray *_outputBusArray;
    AVAudioPCMBuffer *_inputBuffer;
    AVAudioPCMBuffer *_extraBuffers[2];
    YarixAmpDSPState _state;
    NSString *_ringPath;
    uint32_t _ringNumber;
}

+ (AudioComponentDescription)sumDescription {
    AudioComponentDescription d = {0};
    d.componentType = kAudioUnitType_Effect;
    d.componentSubType = 'ySum';
    d.componentManufacturer = 'MAmp';
    return d;
}

- (void *)mixHandle { return _state.mix; }

+ (void)registerUnit {
    static dispatch_once_t once;
    dispatch_once(&once, ^{
        [AUAudioUnit registerSubclass:self asComponentDescription:self.sumDescription name:@"YarixAmp: Sum" version:1];
    });
}

- (instancetype)initWithComponentDescription:(AudioComponentDescription)description
                                     options:(AudioComponentInstantiationOptions)options
                                       error:(NSError **)outError {
    self = [super initWithComponentDescription:description options:options error:outError];
    if (!self) return nil;
    AVAudioFormat *format = [[AVAudioFormat alloc] initStandardFormatWithSampleRate:44100 channels:2];
    _inputBus = [[AUAudioUnitBus alloc] initWithFormat:format error:outError];
    _outputBus = [[AUAudioUnitBus alloc] initWithFormat:format error:outError];
    if (!_inputBus || !_outputBus) return nil;
    _inputBus.maximumChannelCount = YarixAmpDSPMaxChannels;
    _outputBus.maximumChannelCount = YarixAmpDSPMaxChannels;
    NSMutableArray *inputs = [NSMutableArray arrayWithObject:_inputBus];
    _state.mix = yarixamp_mix_new();
    for (int i = 0; i < 2; i++) {
        AUAudioUnitBus *bus = [[AUAudioUnitBus alloc] initWithFormat:format error:outError];
        if (!bus) return nil;
        bus.maximumChannelCount = YarixAmpDSPMaxChannels;
        [inputs addObject:bus];
    }
    _inputBusArray = [[AUAudioUnitBusArray alloc] initWithAudioUnit:self busType:AUAudioUnitBusTypeInput busses:inputs];
    _outputBusArray = [[AUAudioUnitBusArray alloc] initWithAudioUnit:self busType:AUAudioUnitBusTypeOutput busses:@[_outputBus]];
    _ringFrames = 1 << 16;
    _latencySeconds = 0.1;
    self.maximumFramesToRender = 4096;
    return self;
}

- (AUAudioUnitBusArray *)inputBusses { return _inputBusArray; }
- (AUAudioUnitBusArray *)outputBusses { return _outputBusArray; }

- (BOOL)allocateRenderResourcesAndReturnError:(NSError **)outError {
    if (![super allocateRenderResourcesAndReturnError:outError]) return NO;
    AVAudioFormat *format = _inputBus.format;
    if (format.channelCount != 2 || ![format isEqual:_outputBus.format]
        || format.isInterleaved || format.commonFormat != AVAudioPCMFormatFloat32) {
        if (outError) *outError = [NSError errorWithDomain:NSOSStatusErrorDomain code:kAudioUnitErr_FormatNotSupported userInfo:nil];
        return NO;
    }
    _inputBuffer = [[AVAudioPCMBuffer alloc] initWithPCMFormat:format frameCapacity:self.maximumFramesToRender];
    _state.input = _inputBuffer.mutableAudioBufferList;
    for (UInt32 i = 0; i < _state.input->mNumberBuffers; i++) _state.inputData[i] = _state.input->mBuffers[i].mData;
    _state.maxFrames = self.maximumFramesToRender;
    for (int b = 0; b < 2; b++) {
        if (![_inputBusArray[b + 1].format isEqual:format]) {
            if (outError) *outError = [NSError errorWithDomain:NSOSStatusErrorDomain code:kAudioUnitErr_FormatNotSupported userInfo:nil];
            return NO;
        }
        _extraBuffers[b] = [[AVAudioPCMBuffer alloc] initWithPCMFormat:format frameCapacity:self.maximumFramesToRender];
        AudioBufferList *list = _extraBuffers[b].mutableAudioBufferList;
        if (!list) return NO;
        _state.extra[b] = list;
        for (UInt32 c = 0; c < list->mNumberBuffers; c++) _state.planes[b][c] = list->mBuffers[c].mData;
    }
    _state.graph = yarixamp_graph_new(_state.mix, format.sampleRate);
    if (!_state.graph) {
        if (outError) *outError = [NSError errorWithDomain:NSOSStatusErrorDomain code:kAudioUnitErr_FormatNotSupported userInfo:nil];
        return NO;
    }
    [self openRing:format];
    return YES;
}

- (void)deallocateRenderResources {
    [self closeRing];
    yarixamp_graph_free(_state.graph);
    _state.graph = NULL;
    _state.input = NULL;
    _inputBuffer = nil;
    _extraBuffers[0] = _extraBuffers[1] = nil;
    [super deallocateRenderResources];
}

- (void)dealloc {
    [self closeRing];
    yarixamp_graph_free(_state.graph);
    yarixamp_mix_free(_state.mix);
}

- (void)refreshRing { if (_state.graph) [self openRing:_inputBus.format]; }


- (void)openRing:(AVAudioFormat *)format {
    [self closeRing];
    if (!_ringFolder) return;
    uint32_t channels = format.channelCount;
    uint32_t frames = 1;
    while (frames < _ringFrames) frames <<= 1;
    uint32_t latency = (uint32_t)llround(format.sampleRate * _latencySeconds);
    // The ring holds the delay, a block, and room for the plug-in to be ahead
    if (latency + 2 * _state.maxFrames > frames) latency = frames > 2 * _state.maxFrames ? frames - 2 * _state.maxFrames : 0;
    size_t size = YarixAmpDSPRingDataOffset + 2 * (size_t)frames * channels * sizeof(float);
    [[NSFileManager defaultManager] createDirectoryAtURL:_ringFolder withIntermediateDirectories:YES attributes:nil error:nil];
    _ringNumber++;
    NSString *path = [_ringFolder.path stringByAppendingPathComponent:[NSString stringWithFormat:@"audio-%u.ring", _ringNumber]];
    int fd = open(path.fileSystemRepresentation, O_RDWR | O_CREAT | O_TRUNC, 0600);
    if (fd < 0) return;
    void *base = ftruncate(fd, (off_t)size) == 0 ? mmap(NULL, size, PROT_READ | PROT_WRITE, MAP_SHARED, fd, 0) : MAP_FAILED;
    close(fd);
    if (base == MAP_FAILED) { unlink(path.fileSystemRepresentation); return; }
    uint32_t *header = base;
    header[1] = YarixAmpDSPRingVersion;
    header[2] = (uint32_t)llround(format.sampleRate);
    header[3] = channels;
    header[4] = frames;
    header[5] = latency;
    header[0] = YarixAmpDSPRingMagic;
    _state.base = base;
    _state.size = size;
    _state.in = (float *)((uint8_t *)base + YarixAmpDSPRingDataOffset);
    _state.out = _state.in + (size_t)frames * channels;
    _state.written = (_Atomic uint64_t *)((uint8_t *)base + YarixAmpDSPRingWrittenOffset);
    _state.processed = (_Atomic uint64_t *)((uint8_t *)base + YarixAmpDSPRingProcessedOffset);
    _state.channels = channels;
    _state.frames = frames;
    _state.latency = latency;
    _state.silentUntil = 0;
    _state.wet = 0;
    _state.dry = 0;
    atomic_store(&_state.flushPending, 0);
    _ringPath = path;
    if (_ringReady) _ringReady(path, format.sampleRate, channels, frames, latency);
}

/// The plug-in keeps its own mapping of an unlinked file until it lets go
- (void)closeRing {
    if (_state.base) munmap(_state.base, _state.size);
    _state.base = NULL;
    if (_ringPath) unlink(_ringPath.fileSystemRepresentation);
    _ringPath = nil;
}

- (void)flush {
    atomic_store(&_state.flushPending, 1);
    atomic_store(&_state.resetPending, 1);
}
- (uint64_t)wetFrames { return _state.wet; }
- (uint64_t)dryFrames { return _state.dry; }

- (AUInternalRenderBlock)internalRenderBlock {
    YarixAmpDSPState *s = &_state;
    return ^AUAudioUnitStatus(AudioUnitRenderActionFlags *actionFlags, const AudioTimeStamp *timestamp,
                              AUAudioFrameCount frames, NSInteger outputBus, AudioBufferList *output,
                              const AURenderEvent *events, AURenderPullInputBlock pullInput) {
        AudioBufferList *input = s->input;
        if (!input || !pullInput) return kAudioUnitErr_NoConnection;
        if (frames > s->maxFrames) return kAudioUnitErr_TooManyFramesToProcess;
        for (UInt32 i = 0; i < input->mNumberBuffers; i++) {
            input->mBuffers[i].mData = s->inputData[i];
            input->mBuffers[i].mDataByteSize = frames * sizeof(float);
        }
        AudioUnitRenderActionFlags pullFlags = 0;
        AUAudioUnitStatus status = pullInput(&pullFlags, timestamp, frames, 0, input);
        if (status != noErr) return status;
        UInt32 count = MIN(input->mNumberBuffers, output->mNumberBuffers);
        if (count != 2 || !s->graph) return kAudioUnitErr_FormatNotSupported;
        for (UInt32 i = 0; i < count; i++) {
            if (output->mBuffers[i].mData == NULL) output->mBuffers[i].mData = input->mBuffers[i].mData;
            else if (output->mBuffers[i].mData != input->mBuffers[i].mData)
                memcpy(output->mBuffers[i].mData, input->mBuffers[i].mData, frames * sizeof(float));
            output->mBuffers[i].mDataByteSize = frames * sizeof(float);
        }
        float *planes[3][2];
        for (UInt32 c = 0; c < count; c++) planes[0][c] = output->mBuffers[c].mData;
        for (int b = 0; b < 2; b++) {
            AudioBufferList *list = s->extra[b];
            for (UInt32 c = 0; c < count; c++) {
                list->mBuffers[c].mData = s->planes[b][c];
                list->mBuffers[c].mDataByteSize = frames * sizeof(float);
            }
            AudioUnitRenderActionFlags flags = 0;
            status = pullInput(&flags, timestamp, frames, b + 1, list);
            if (status != noErr) return status;
            for (UInt32 c = 0; c < count; c++) planes[b + 1][c] = list->mBuffers[c].mData;
        }
        yarixamp_graph_render(s->graph, s->mix, planes, frames,
                              atomic_exchange_explicit(&s->resetPending, 0, memory_order_relaxed),
                              s->base ? YarixAmpDSPProcess : NULL, s, output);
        return noErr;
    };
}

@end
