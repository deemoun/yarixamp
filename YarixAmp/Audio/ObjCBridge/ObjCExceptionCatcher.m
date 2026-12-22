#import "ObjCExceptionCatcher.h"

static void logException(NSString *label, NSException *exception) {
    NSLog(@"AudioEngine: Caught Objective-C exception in %@: %@: %@", label, exception.name, exception.reason);
}

@implementation YarixAmpObjC

+ (BOOL)startEngine:(AVAudioEngine *)engine {
    NSError *error = nil;
    @try {
        return [engine startAndReturnError:&error] && error == nil && engine.isRunning;
    } @catch (NSException *exception) {
        logException(@"engine.start", exception);
        return NO;
    }
}

+ (void)pauseEngine:(AVAudioEngine *)engine {
    @try {
        [engine pause];
    } @catch (NSException *exception) {
        logException(@"engine.pause", exception);
    }
}

+ (void)stopEngine:(AVAudioEngine *)engine {
    @try {
        [engine stop];
    } @catch (NSException *exception) {
        logException(@"engine.stop", exception);
    }
}

+ (void)resetEngine:(AVAudioEngine *)engine {
    @try {
        [engine reset];
    } @catch (NSException *exception) {
        logException(@"engine.reset", exception);
    }
}

+ (void)prepareEngine:(AVAudioEngine *)engine {
    @try {
        [engine prepare];
    } @catch (NSException *exception) {
        logException(@"engine.prepare", exception);
    }
}

+ (BOOL)connectInEngine:(AVAudioEngine *)engine
                   from:(AVAudioNode *)fromNode
                     to:(AVAudioNode *)toNode
                fromBus:(NSInteger)fromBus
                  toBus:(NSInteger)toBus
                 format:(AVAudioFormat *)format {
    @try {
        [engine connect:fromNode to:toNode fromBus:(AVAudioNodeBus)fromBus toBus:(AVAudioNodeBus)toBus format:format];
        return YES;
    } @catch (NSException *exception) {
        logException(@"engine.connect", exception);
        return NO;
    }
}

+ (void)disconnectOutputInEngine:(AVAudioEngine *)engine node:(AVAudioNode *)node {
    @try {
        [engine disconnectNodeOutput:node];
    } @catch (NSException *exception) {
        logException(@"engine.disconnectNodeOutput", exception);
    }
}

+ (BOOL)playNode:(AVAudioPlayerNode *)player {
    @try {
        [player play];
        return player.isPlaying;
    } @catch (NSException *exception) {
        logException(@"playerNode.play", exception);
        return NO;
    }
}

+ (void)pauseNode:(AVAudioPlayerNode *)player {
    @try {
        [player pause];
    } @catch (NSException *exception) {
        logException(@"playerNode.pause", exception);
    }
}

+ (void)stopNode:(AVAudioPlayerNode *)player {
    @try {
        [player stop];
    } @catch (NSException *exception) {
        logException(@"playerNode.stop", exception);
    }
}

+ (BOOL)playbackTimeForNode:(AVAudioPlayerNode *)player
                 sampleTime:(double *)sampleTimeOut
                 sampleRate:(double *)sampleRateOut {
    @try {
        AVAudioTime *nodeTime = player.lastRenderTime;
        if (!nodeTime || (!nodeTime.isSampleTimeValid && !nodeTime.isHostTimeValid)) return NO;
        AVAudioTime *playerTime = [player playerTimeForNodeTime:nodeTime];
        if (!playerTime || playerTime.sampleRate <= 0) return NO;
        *sampleTimeOut = (double)playerTime.sampleTime;
        *sampleRateOut = playerTime.sampleRate;
        return YES;
    } @catch (NSException *exception) {
        logException(@"playerNode.playerTime", exception);
        return NO;
    }
}

+ (BOOL)scheduleSegmentOnNode:(AVAudioPlayerNode *)player
                         file:(AVAudioFile *)file
                startingFrame:(AVAudioFramePosition)startFrame
                   frameCount:(AVAudioFrameCount)frameCount
                   onComplete:(void (^)(void))onComplete {
    @try {
        [player scheduleSegment:file
                  startingFrame:startFrame
                     frameCount:frameCount
                         atTime:nil
         completionCallbackType:(player.engine.isInManualRenderingMode ? AVAudioPlayerNodeCompletionDataRendered : AVAudioPlayerNodeCompletionDataPlayedBack)
              completionHandler:^(AVAudioPlayerNodeCompletionCallbackType type) {
            (void)type;
            onComplete();
        }];
        return YES;
    } @catch (NSException *exception) {
        logException(@"playerNode.scheduleSegment", exception);
        return NO;
    }
}

+ (BOOL)scheduleBufferOnNode:(AVAudioPlayerNode *)player
                      buffer:(AVAudioPCMBuffer *)buffer
                  onComplete:(void (^)(void))onComplete {
    @try {
        [player scheduleBuffer:buffer
        completionCallbackType:(player.engine.isInManualRenderingMode ? AVAudioPlayerNodeCompletionDataRendered : AVAudioPlayerNodeCompletionDataPlayedBack)
             completionHandler:^(AVAudioPlayerNodeCompletionCallbackType type) {
            (void)type;
            onComplete();
        }];
        return YES;
    } @catch (NSException *exception) {
        logException(@"streamNode.scheduleBuffer", exception);
        return NO;
    }
}

#if DEBUG
+ (BOOL)raiseTestException:(NSString *)reason {
    @try {
        [NSException raise:NSInternalInconsistencyException format:@"%@", reason];
        return YES;
    } @catch (NSException *exception) {
        logException(@"test", exception);
        return NO;
    }
}
#endif

@end

#include "../../../crates/core/include/yarixamp.h"

@implementation YarixAmpOutput {
    AVAudioEngineManualRenderingBlock _render;
    BOOL _muted;
}

static OSStatus outputRender(void *context, AudioUnitRenderActionFlags *flags, const AudioTimeStamp *time,
                             UInt32 bus, UInt32 frames, AudioBufferList *data) {
    __unsafe_unretained YarixAmpOutput *output = (__bridge YarixAmpOutput *)context;
    if (!data) return kAudio_ParamError;
    if (output->_render(frames, data, NULL) != AVAudioEngineManualRenderingStatusSuccess || output->_muted) {
        for (UInt32 i = 0; i < data->mNumberBuffers; ++i) {
            AudioBuffer *buffer = &data->mBuffers[i];
            if (buffer->mData) memset(buffer->mData, 0, buffer->mDataByteSize);
        }
        *flags |= kAudioUnitRenderAction_OutputIsSilence;
    }
    return noErr;
}

- (instancetype)initWithEngine:(AVAudioEngine *)engine device:(uint32_t)device muted:(BOOL)muted {
    if (!(self = [super init])) return nil;
    _device = device;
    _muted = muted;
    _render = engine.manualRenderingBlock;
    _unit = yarixamp_output_open(device, engine.manualRenderingFormat.streamDescription, sizeof(AudioStreamBasicDescription), outputRender, (__bridge void *)self);
    return _unit ? self : nil;
}

- (BOOL)start { return yarixamp_output_run(_unit, true) == noErr; }
- (void)stop { yarixamp_output_run(_unit, false); }
- (void)dealloc { yarixamp_output_close(_unit); }
@end

@implementation YarixAmpRadio {
    YarixAmpRadioQueue *_queue;
}

- (AVAudioSourceNode *)sourceForFormat:(AVAudioFormat *)format {
    _queue = yarixamp_radio_new((uint32_t)format.sampleRate);
    return [[AVAudioSourceNode alloc] initWithFormat:format renderBlock:^OSStatus(
        BOOL *silent, const AudioTimeStamp *time, AVAudioFrameCount frames, AudioBufferList *audio) {
        if (audio->mNumberBuffers != 2 || !self->_queue) return kAudio_ParamError;
        *silent = !yarixamp_radio_read(self->_queue, audio->mBuffers[0].mData, audio->mBuffers[1].mData, frames);
        return noErr;
    }];
}

- (void)prepare { if (_queue) yarixamp_radio_prepare(_queue); }

- (BOOL)enqueue:(AVAudioPCMBuffer *)buffer {
    float *const *planes = buffer.floatChannelData;
    if (!_queue || !planes || !buffer.format.isStandard) return NO;
    return yarixamp_radio_write(_queue, planes[0], planes[buffer.format.channelCount > 1 ? 1 : 0], buffer.frameLength);
}

- (double)buffered { return _queue ? yarixamp_radio_buffered(_queue) : 0; }
- (BOOL)start { return _queue && yarixamp_radio_start(_queue); }
- (void)reset { if (_queue) yarixamp_radio_reset(_queue); }
- (void)dealloc { yarixamp_radio_free(_queue); }
@end
