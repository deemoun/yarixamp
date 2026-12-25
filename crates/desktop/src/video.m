// AVFoundation handles codecs and presentation. Rust owns timing and transport.
#import "theme.h"
#import <AVFoundation/AVFoundation.h>
#import <QuartzCore/QuartzCore.h>

extern void desktop_action(const char *, double);
#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Wdeprecated-declarations"
static AVURLAsset *localAsset(const char *path) {
    NSURL *url = [NSURL fileURLWithPath:[NSString stringWithUTF8String:path]];
    AVURLAsset *asset = [AVURLAsset URLAssetWithURL:url options:@{
        AVURLAssetReferenceRestrictionsKey: @(AVAssetReferenceRestrictionForbidAll),
        AVURLAssetAllowsCellularAccessKey: @NO
    }];
    // Check every selectable format before giving this asset to a reader or player.
    for (AVAssetTrack *track in asset.tracks) {
        BOOL video = [track.mediaType isEqual:AVMediaTypeVideo];
        if (!video && ![track.mediaType isEqual:AVMediaTypeAudio]) continue;
        if (!track.formatDescriptions.count) return nil;
        for (id item in track.formatDescriptions) {
            FourCharCode code = CMFormatDescriptionGetMediaSubType((__bridge CMFormatDescriptionRef)item);
            if (video ? (code != kCMVideoCodecType_JPEG && code != kCMVideoCodecType_H264 &&
                         code != kCMVideoCodecType_HEVC && code != 'hev1') :
                (code != kAudioFormatMPEG4AAC && code != kAudioFormatMPEG4AAC_HE &&
                 code != kAudioFormatMPEG4AAC_HE_V2 &&
                 code != kAudioFormatLinearPCM && code != kAudioFormatAppleLossless &&
                 code != kAudioFormatFLAC && code != kAudioFormatMPEGLayer3)) return nil;
        }
    }
    return asset;
}
@interface MovieAudio : NSObject
@property AVAsset *asset;
@property AVAssetTrack *track;
@property NSArray<AVAssetTrack *> *tracks;
@property NSData *choices;
@property AVAssetReader *reader;
@property AVAssetReaderTrackOutput *output;
@property NSData *pending;
@property NSUInteger offset;
@end
@implementation MovieAudio
@end

static NSDictionary *choice(NSString *tag, NSString *title, unsigned track) {
    NSCharacterSet *valid = [NSCharacterSet characterSetWithCharactersInString:
        @"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789-_"];
    NSString *code = tag.length && tag.length <= 63 && ![tag isEqual:@"und"] &&
        [tag rangeOfCharacterFromSet:valid.invertedSet].location == NSNotFound ? tag : @"";
    NSString *name = [NSLocale.currentLocale localizedStringForLanguageCode:code] ?: code;
    return @{@"id":@(track),@"language":code, @"title":title ?: @"", @"name":name};
}

void *movie_open(const char *path, double *duration, const char **choices) {
    @autoreleasepool {
        MovieAudio *audio = [MovieAudio new];
        audio.asset = localAsset(path);
        if (![audio.asset tracksWithMediaType:AVMediaTypeVideo].firstObject.playable) {fprintf(stderr,"No playable video track\n");return NULL;}
        *duration = CMTimeGetSeconds(audio.asset.duration);
        audio.tracks = [audio.asset tracksWithMediaType:AVMediaTypeAudio];
        NSMutableArray *sound = [NSMutableArray array], *subs = [NSMutableArray array];
        for (AVAssetTrack *track in audio.tracks) {
            NSString *title = [AVMetadataItem metadataItemsFromArray:track.commonMetadata
                withKey:AVMetadataCommonKeyTitle keySpace:AVMetadataKeySpaceCommon].firstObject.stringValue;
            if (!title.length) title = [AVMetadataItem metadataItemsFromArray:track.metadata
                withKey:@"name" keySpace:AVMetadataKeySpaceQuickTimeUserData].firstObject.stringValue;
            [sound addObject:choice(track.extendedLanguageTag ?: track.languageCode, title, track.trackID)];
        }
        AVMediaSelectionGroup *group = [audio.asset mediaSelectionGroupForMediaCharacteristic:AVMediaCharacteristicLegible];
        for (AVMediaSelectionOption *option in group.options) {
            NSDictionary *properties = [option.propertyList isKindOfClass:NSDictionary.class] ? option.propertyList : nil;
            unsigned track = [properties[@"MediaSelectionOptionsPersistentID"] unsignedIntValue];
            [subs addObject:choice(option.extendedLanguageTag ?: option.locale.languageCode, option.displayName, track)];
        }
        NSData *data = [NSJSONSerialization dataWithJSONObject:@{@"audio":sound,@"subtitles":subs} options:0 error:nil];
        NSMutableData *json = data.mutableCopy;
        [json appendBytes:"" length:1];
        audio.choices = json;
        *choices = audio.choices.bytes;
        return (__bridge_retained void *)audio;
    }
}

bool movie_seek(void *ptr, unsigned index, double seconds) {
    @autoreleasepool {
        MovieAudio *a = (__bridge MovieAudio *)ptr;
        if (!a.tracks.count) return true;
        if (index >= a.tracks.count) return false;
        a.track = a.tracks[index];
        [a.reader cancelReading];
        a.pending = nil;
        a.reader = [[AVAssetReader alloc] initWithAsset:a.asset error:nil];
        a.output = [AVAssetReaderTrackOutput assetReaderTrackOutputWithTrack:a.track outputSettings:@{
            AVFormatIDKey:@(kAudioFormatLinearPCM), AVSampleRateKey:@48000, AVNumberOfChannelsKey:@2,
            AVLinearPCMBitDepthKey:@32, AVLinearPCMIsFloatKey:@YES, AVLinearPCMIsNonInterleaved:@NO
        }];
        if (![a.reader canAddOutput:a.output]) return false;
        [a.reader addOutput:a.output];
        a.reader.timeRange = CMTimeRangeMake(CMTimeMakeWithSeconds(seconds,48000), kCMTimePositiveInfinity);
        if ([a.reader startReading]) return true;
        fprintf(stderr,"Movie reader failed to start (%ld)\n",(long)a.reader.error.code);
        return false;
    }
}
#pragma clang diagnostic pop

int movie_read(void *ptr, float *samples, int capacity) {
    @autoreleasepool {
        MovieAudio *a = (__bridge MovieAudio *)ptr;
        if (!a.track) return 0;
        if (!a.pending) {
            CMSampleBufferRef sample = [a.output copyNextSampleBuffer];
            if (!sample) {
                if (a.reader.status == AVAssetReaderStatusCompleted) return 0;
                fprintf(stderr,"Movie read failed (%ld)\n",(long)a.reader.error.code);
                return -1;
            }
            CMBlockBufferRef block = CMSampleBufferGetDataBuffer(sample);
            size_t size = block ? CMBlockBufferGetDataLength(block) : 0;
            NSMutableData *data = size && size <= (8 << 20) ? [NSMutableData dataWithLength:size] : nil;
            if (data && CMBlockBufferCopyDataBytes(block, 0, size, data.mutableBytes) == noErr) a.pending = data;
            CFRelease(sample);
            if (!a.pending || size % 8) return -1;
            a.offset = 0;
        }
        NSUInteger n = MIN(a.pending.length - a.offset, capacity * sizeof(float));
        [a.pending getBytes:samples range:NSMakeRange(a.offset,n)];
        a.offset += n;
        if (a.offset == a.pending.length) a.pending = nil;
        return (int)(n / sizeof(float));
    }
}
void movie_release(void *ptr) {
    @autoreleasepool {
        MovieAudio *audio = CFBridgingRelease(ptr);
        [audio.reader cancelReading];
    }
}

#import "movie_view.m"
extern NSMenu *desktop_video_menu(void);
@interface MovieWindow : NSWindow
@end
@implementation MovieWindow
- (BOOL)canBecomeKeyWindow { return YES; }
- (BOOL)canBecomeMainWindow { return YES; }
@end

static NSWindow *window;
static MovieView *view;
static AVPlayer *player;
static AVPlayerLayer *standby;

static AVPlayer *mutedPlayer(void) {
    AVPlayer *p = [AVPlayer new];
    p.muted = YES;
    p.automaticallyWaitsToMinimizeStalling = NO;
    p.preventsDisplaySleepDuringVideoPlayback = NO;
    return p;
}
static AVPlayerLayer *picture;

void movie_show(const char *path, const char *title) {
    if (!window) {
        window = [[MovieWindow alloc] initWithContentRect:NSMakeRect(0,0,640,360)
            styleMask:NSWindowStyleMaskResizable|NSWindowStyleMaskMiniaturizable
            backing:NSBackingStoreBuffered defer:NO];
        window.minSize = NSMakeSize(275,116);
        window.releasedWhenClosed = NO;
        player = mutedPlayer();
        movie_attach((__bridge void *)window,(__bridge void *)player,^(int i){
            static const char *commands[] = {"video-full","video-normal","video-double","library",NULL,
                "video-close",NULL,"toggle","video-back","video-forward"};
            if (i == 4) {
                NSMenu *menu = desktop_video_menu();
                [menu popUpMenuPositioningItem:nil atLocation:NSMakePoint(69,29+menu.size.height) inView:view];
            } else if (commands[i]) desktop_action(commands[i],0);
        });
        view = content((__bridge void *)window);
        picture = view.picture;
        [window center];
        desktop_track_window(window, @"video");
    }
    view.needsDisplay = YES;
    window.title = [NSString stringWithUTF8String:title];
    standby = nil;
    AVURLAsset *asset = localAsset(path);
    if (!asset) { [player replaceCurrentItemWithPlayerItem:nil]; return; }
    [player replaceCurrentItemWithPlayerItem:[AVPlayerItem playerItemWithAsset:asset]];
    [window makeKeyAndOrderFront:nil];
    [window makeFirstResponder:view];
}
// Prepare a muted first frame while the current part is still playing.
void movie_part(const char *path, bool advance) {
    AVURLAsset *asset = localAsset(path);
    if (!asset) return;
    if (!advance) {
        AVPlayer *next = mutedPlayer();
        [next replaceCurrentItemWithPlayerItem:[AVPlayerItem playerItemWithAsset:asset]];
        // An edit list can otherwise cue the next keyframe several seconds into a long GOP.
        [next seekToTime:kCMTimeZero toleranceBefore:kCMTimeZero toleranceAfter:kCMTimeZero];
        standby = [AVPlayerLayer playerLayerWithPlayer:next];
        standby.frame = picture.frame;
        return;
    }
    [player pause];
    if ([((AVURLAsset *)standby.player.currentItem.asset).URL isEqual:asset.URL]) {
        [CATransaction begin];
        [CATransaction setDisableActions:YES];
        standby.frame = picture.frame;
        standby.videoGravity = picture.videoGravity;
        [view.layer replaceSublayer:picture with:standby];
        view.picture = picture = standby;
        player = picture.player;
        [CATransaction commit];
    } else {
        [player replaceCurrentItemWithPlayerItem:[AVPlayerItem playerItemWithAsset:asset]];
    }
    standby = nil;
}
void movie_hide(bool close, bool exitFull) {
    [player pause];
    standby = nil;
    [player replaceCurrentItemWithPlayerItem:nil];
    view.caption.stringValue = @"";
    if (exitFull && (window.styleMask & NSWindowStyleMaskFullScreen)) [window toggleFullScreen:nil];
    if (close) [window orderOut:nil];
}
bool movie_fullscreen(void){ return (window.styleMask & NSWindowStyleMaskFullScreen) != 0; }
void movie_toggle(void){ if (window.visible) [window toggleFullScreen:nil]; }
bool movie_close(void){ if (!window.keyWindow) return false; desktop_action("video-close",0); return true; }
void movie_options(bool aspect, bool awake, bool pinned){
    AVLayerVideoGravity gravity = aspect ? AVLayerVideoGravityResizeAspect : AVLayerVideoGravityResize;
    if (![picture.videoGravity isEqual:gravity]) picture.videoGravity = gravity;
    if (player.preventsDisplaySleepDuringVideoPlayback != awake) player.preventsDisplaySleepDuringVideoPlayback = awake;
    NSWindowLevel level = pinned ? NSFloatingWindowLevel : NSNormalWindowLevel;
    if (window.level != level) window.level = level;
}
int movie_state(double *time, double *bounds){
    if (player.currentItem.status == AVPlayerItemStatusFailed) return -1;
    *time = CMTimeGetSeconds(player.currentTime);
    NSSize size = player.currentItem.presentationSize;
    NSSize screen = (window.screen ?: NSScreen.mainScreen).visibleFrame.size;
    bounds[0]=size.width; bounds[1]=size.height; bounds[2]=screen.width; bounds[3]=screen.height;
    return player.currentItem.status == AVPlayerItemStatusReadyToPlay && picture.readyForDisplay && (view.painted || movie_fullscreen()) ? 1 : 0;
}
void movie_size(double w, double h){
    [window setContentSize:NSMakeSize(w,h)];
    [window setFrame:[window constrainFrameRect:window.frame toScreen:window.screen] display:YES];
}
void movie_sync(double time, float rate, bool seek){
    movie_follow((__bridge void *)player,time,rate,seek);
}
void movie_caption(const char *text){ view.caption.stringValue = [NSString stringWithUTF8String:text]; }
#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Wdeprecated-declarations"
unsigned movie_subtitle(unsigned index){
    AVMediaSelectionGroup *group = [player.currentItem.asset mediaSelectionGroupForMediaCharacteristic:AVMediaCharacteristicLegible];
    if (!group) return 0;
    NSArray *options = group.options;
    [player.currentItem selectMediaOption:index && index<=options.count ? options[index-1] : nil inMediaSelectionGroup:group];
    return (unsigned)options.count;
}
#pragma clang diagnostic pop

void movie_skin(const uint8_t *pixels, unsigned w, unsigned h, unsigned d, unsigned fg, unsigned bg) {
    if (!window) return;
    CFDataRef data = CFDataCreate(NULL,pixels,(CFIndex)w*h*4);
    CGDataProviderRef provider = CGDataProviderCreateWithCFData(data);
    CGColorSpaceRef space = CGColorSpaceCreateDeviceRGB();
    CGImageRef image = CGImageCreate(w,h,8,32,w*4,space,(CGBitmapInfo)kCGImageAlphaLast,provider,NULL,false,kCGRenderingIntentDefault);
    movie_style((__bridge void *)window,image,d,fg,bg);
    CGImageRelease(image);
    CGColorSpaceRelease(space);
    CGDataProviderRelease(provider);
    CFRelease(data);
}

// Inspect the manifest without loading any code from the plug-in.
bool desktop_converter(bool audio, const char *bundle, const char *extension, bool *descriptor) {
    @autoreleasepool {
        NSString *path = [[NSString stringWithUTF8String:bundle] stringByAppendingPathComponent:@"Contents/Info.plist"];
        NSData *data = [NSData dataWithContentsOfFile:path options:NSDataReadingMappedIfSafe error:nil];
        if (!data || data.length > 1024*1024) return false;
        id info = [NSPropertyListSerialization propertyListWithData:data options:NSPropertyListImmutable format:nil error:nil];
        if (![info isKindOfClass:NSDictionary.class] || ![info[@"MacAmpPluginKind"] isEqual:@"converter"]
            || ![info[@"YarixAmpOpenCodecs"] isEqual:@YES] || info[@"MacAmpPluginRenderer"]) return false;
        *descriptor = [info[@"MacAmpPluginFileDescriptor"] isEqual:@YES];
        id formats = info[audio ? @"MacAmpPluginEncoders" : @"MacAmpPluginVideoExtensions"];
        if (![formats isKindOfClass:NSArray.class]) return false;
        NSString *ext = [NSString stringWithUTF8String:extension];
        for (id name in formats)
            if ([name isKindOfClass:NSString.class] && [name caseInsensitiveCompare:ext] == NSOrderedSame) return true;
        return false;
    }
}
