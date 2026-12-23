// AppKit presentation for the Rust desktop. The tile layout lives in Rust.
#import <AppKit/AppKit.h>
#import <AVFoundation/AVFoundation.h>
#import "../../core/include/yarixamp.h"

@interface MovieView : NSView <NSWindowDelegate>
@property AVPlayerLayer *picture;
@property NSTextField *caption;
@property NSImage *sheet;
@property NSColor *fg, *bg;
@property(copy) void (^action)(int);
@property int pressed;
@property NSRect initial;
@property NSPoint anchor;
@property BOOL painted;
@end

static void tile(void *ctx, unsigned sx, unsigned sy, unsigned x, unsigned y, unsigned w, unsigned h) {
    MovieView *v = (__bridge MovieView *)ctx;
    [v.sheet drawInRect:NSMakeRect(x,v.bounds.size.height-y-h,w,h)
               fromRect:NSMakeRect(sx,v.sheet.size.height-sy-h,w,h)
              operation:NSCompositingOperationCopy fraction:1];
}

@implementation MovieView
- (BOOL)acceptsFirstResponder { return YES; }
- (BOOL)full { return (self.window.styleMask & NSWindowStyleMaskFullScreen) != 0; }
- (void)layout {
    [super layout];
    NSSize size = self.bounds.size;
    [CATransaction begin];
    [CATransaction setDisableActions:YES];
    self.picture.frame = self.full ? self.bounds : NSMakeRect(11,38,MAX(0,size.width-19),MAX(0,size.height-58));
    [CATransaction commit];
    NSRect r = self.picture.frame;
    self.caption.frame = NSMakeRect(NSMinX(r)+8,NSMinY(r)+8,MAX(0,r.size.width-16),MIN(80,MAX(0,r.size.height-8)));
    self.needsDisplay = YES;
}
- (void)drawRect:(NSRect)dirty {
    [NSColor.blackColor setFill];
    NSRectFill(self.bounds);
    if (self.full || !self.sheet) return;
    NSGraphicsContext.currentContext.imageInterpolation = NSImageInterpolationNone;
    NSSize s = self.bounds.size;
    yarixamp_video_tiles(s.width,s.height,self.window.keyWindow,self.pressed,(__bridge void *)self,tile);
    NSRect line = NSMakeRect(92,13,MAX(0,s.width-117),14);
    [self.bg setFill];
    NSRectFill(line);
    NSMutableParagraphStyle *style = [NSMutableParagraphStyle new];
    style.lineBreakMode = NSLineBreakByTruncatingTail;
    [self.window.title drawInRect:line withAttributes:@{NSFontAttributeName:[NSFont systemFontOfSize:10],
        NSForegroundColorAttributeName:self.fg, NSParagraphStyleAttributeName:style}];
    self.painted = YES;
}
- (int)button:(NSEvent *)e {
    if (self.full) return -1;
    NSPoint p = [self convertPoint:e.locationInWindow fromView:nil];
    NSSize s = self.bounds.size;
    if (NSPointInRect(p,NSMakeRect(s.width-11,s.height-12,9,9))) return 5;
    if (NSPointInRect(p,NSMakeRect(9,11,75,18))) return (int)(p.x-9)/15;
    if (p.x >= s.width-17 && p.y < 17) return 6;
    return -1;
}
- (void)mouseDown:(NSEvent *)e {
    self.pressed = [self button:e];
    self.needsDisplay = YES;
    if (self.pressed == 6) {
        self.initial = self.window.frame;
        self.anchor = NSEvent.mouseLocation;
    } else if (self.pressed < 0) {
        if (e.clickCount == 2) self.action(0);
        else if (!self.full) [self.window performWindowDragWithEvent:e];
    }
}
- (void)mouseDragged:(NSEvent *)e {
    if (self.pressed != 6) return;
    NSPoint p = NSEvent.mouseLocation;
    NSRect r = self.initial;
    CGFloat top = NSMaxY(r);
    CGFloat scale = r.size.width / self.bounds.size.width;
    r.size.width = MAX(275*scale,r.size.width+p.x-self.anchor.x);
    r.size.height = MAX(116*scale,r.size.height-p.y+self.anchor.y);
    r.origin.y = top-r.size.height;
    [self.window setFrame:r display:YES];
    self.boundsSize = NSMakeSize(r.size.width/scale,r.size.height/scale);
}
- (void)mouseUp:(NSEvent *)e {
    int button = self.pressed;
    self.pressed = -1;
    self.needsDisplay = YES;
    if (button >= 0 && (button == 6 || button == [self button:e])) self.action(button);
}
- (void)rightMouseDown:(NSEvent *)e { self.action(4); }
- (void)keyDown:(NSEvent *)e {
    switch(e.keyCode) {
        case 49: self.action(7); break;
        case 123: self.action(8); break;
        case 124: self.action(9); break;
        case 53: if (self.full) self.action(0); break;
        default: [super keyDown:e];
    }
}
- (void)windowDidBecomeKey:(NSNotification *)n { self.needsDisplay = YES; }
- (void)windowDidResignKey:(NSNotification *)n { self.needsDisplay = YES; }
- (void)windowDidEnterFullScreen:(NSNotification *)n { self.needsLayout = YES; }
- (void)windowDidExitFullScreen:(NSNotification *)n { self.needsLayout = YES; }
- (BOOL)windowShouldClose:(NSWindow *)sender { self.action(5); return NO; }
@end

static MovieView *content(void *ptr) { return (MovieView *)((__bridge NSWindow *)ptr).contentView; }
static void movie_attach(void *ptr, void *av, void (^action)(int)) {
    NSWindow *win = (__bridge NSWindow *)ptr;
    MovieView *v = [MovieView new];
    v.action = action;
    v.pressed = -1;
    win.contentView = v;
    win.delegate = v;
    win.collectionBehavior = NSWindowCollectionBehaviorFullScreenPrimary;
    v.wantsLayer = YES;
    v.layer.backgroundColor = NSColor.blackColor.CGColor;
    v.picture = [AVPlayerLayer playerLayerWithPlayer:(__bridge AVPlayer *)av];
    [v.layer addSublayer:v.picture];
    v.caption = [NSTextField wrappingLabelWithString:@""];
    v.caption.alignment = NSTextAlignmentCenter;
    v.caption.font = [NSFont boldSystemFontOfSize:19];
    v.caption.textColor = NSColor.whiteColor;
    v.caption.shadow = [NSShadow new];
    [v addSubview:v.caption];
}
static NSColor *rgb(unsigned color) {
    return [NSColor colorWithSRGBRed:(color>>16&255)/255. green:(color>>8&255)/255. blue:(color&255)/255. alpha:1];
}
static void movie_style(void *ptr, const void *image, unsigned d, unsigned fg, unsigned bg) {
    MovieView *v = content(ptr);
    CGImageRef sheet = (CGImageRef)image;
    if (!sheet || !d) return;
    v.sheet = [[NSImage alloc] initWithCGImage:sheet size:NSMakeSize(CGImageGetWidth(sheet)/d,CGImageGetHeight(sheet)/d)];
    v.fg = rgb(fg);
    v.bg = rgb(bg);
    v.needsDisplay = YES;
}
static void movie_follow(void *ptr,double time,float rate,bool seek) {
    AVPlayer *player = (__bridge AVPlayer *)ptr;
    if (player.currentItem.status != AVPlayerItemStatusReadyToPlay) return;
    if (rate == 0) {
        [player pause];
        if (seek) [player seekToTime:CMTimeMakeWithSeconds(time,600) toleranceBefore:kCMTimeZero toleranceAfter:kCMTimeZero];
    } else if (seek || player.rate != rate) {
        for (AVPlayerItemTrack *track in player.currentItem.tracks)
            if ([track.assetTrack.mediaType isEqual:AVMediaTypeAudio]) track.enabled = NO;
        [player setRate:rate time:CMTimeMakeWithSeconds(time,48000)
              atHostTime:CMClockGetTime(CMClockGetHostTimeClock())];
    }
}
