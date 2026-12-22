#import <AVFoundation/AVFoundation.h>

NS_ASSUME_NONNULL_BEGIN

/// Ring layout shared with DSP/Effect plug-ins (`audio.process`, plugins/SDK.md). Offsets in bytes.
enum {
    YarixAmpDSPRingMagic = 0x5244414D, // "MADR" read as little-endian bytes
    YarixAmpDSPRingVersion = 1,
    YarixAmpDSPRingWrittenOffset = 64,
    YarixAmpDSPRingProcessedOffset = 128,
    YarixAmpDSPRingDataOffset = 4096,
};

/// A DSP/Effect plug-in in the engine's chain. Every block goes into the ring's `in` half; what comes out is the
/// plug-in's `out` half `latency` frames later, or the same frames unprocessed when the plug-in hasn't done them in
/// time (slow, crashed, not started): the sound never stops or shifts. The render path takes no locks and allocates
/// nothing; the plug-in process is never waited for.
@interface YarixAmpDSPUnit : AUAudioUnit

@property (class, readonly) AudioComponentDescription sumDescription;
@property (nonatomic, readonly) void *mixHandle;
/// Once, before `AVAudioUnit instantiateWithComponentDescription:`
+ (void)registerUnit;

/// Refresh only while rendering is stopped.
- (void)refreshRing;

/// Where ring files are made (the plug-in's cache folder); none: the unit passes sound through
@property (nonatomic, copy, nullable) NSURL *ringFolder;
/// Frames in each half of the ring and the delay the plug-in gets
@property (nonatomic) uint32_t ringFrames;
@property (nonatomic) double latencySeconds;
/// Called when render resources are allocated with a new ring (the format may have changed): path, rate, channels,
/// frames, latency. On the thread that started the engine.
@property (nonatomic, copy, nullable) void (^ringReady)(NSString *path, double rate, uint32_t channels, uint32_t frames, uint32_t latency);

/// Frames before this moment are dropped from the output (a seek): `latency` of silence instead of the old position
- (void)flush;

/// For tests and the log: frames sent processed / unprocessed since the ring was made
@property (nonatomic, readonly) uint64_t wetFrames;
@property (nonatomic, readonly) uint64_t dryFrames;

@end

NS_ASSUME_NONNULL_END
