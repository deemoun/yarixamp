#define GL_SILENCE_DEPRECATION
#import <AppKit/AppKit.h>
#import <OpenGL/gl3.h>
#import <QuartzCore/QuartzCore.h>

extern void desktop_action(const char *, double);
@interface StudioWindow : NSWindow
@end
@implementation StudioWindow
- (void)keyDown:(NSEvent *)event {
    switch (event.keyCode) {
        case 18: desktop_action("avs",0); break;
        case 19: desktop_action("milk",0); break;
        case 20: desktop_action("goom",0); break;
        case 123: desktop_action("studio-prev",0); break;
        case 124: desktop_action("studio-next",0); break;
        case 49: desktop_action("studio-auto",0); break;
        case 3: [self toggleFullScreen:nil]; break;
        case 53: [self performClose:nil]; break;
        default: [super keyDown:event];
    }
}
- (void)close {
    [super close];
    desktop_action("studio-closed",0);
}
@end

static StudioWindow *studio;
static NSOpenGLContext *context;
static bool probe, lit;
void studio_probe(void) { probe = true; lit = false; }
bool studio_lit(void) { probe = false; return lit; }

bool studio_open(bool gpu) {
    if (!studio) {
        studio = [[StudioWindow alloc] initWithContentRect:NSMakeRect(0,0,640,480)
            styleMask:NSWindowStyleMaskTitled|NSWindowStyleMaskClosable|NSWindowStyleMaskResizable|NSWindowStyleMaskMiniaturizable
            backing:NSBackingStoreBuffered defer:NO];
        studio.releasedWhenClosed = NO;
        studio.backgroundColor = NSColor.blackColor;
        studio.contentMinSize = NSMakeSize(300,200);
        [studio center];
    }
    if (gpu) {
        NSOpenGLPixelFormatAttribute attrs[] = {NSOpenGLPFAOpenGLProfile,NSOpenGLProfileVersion4_1Core,
            NSOpenGLPFAColorSize,24,NSOpenGLPFAAlphaSize,8,NSOpenGLPFADoubleBuffer,NSOpenGLPFAAccelerated,0};
        NSOpenGLPixelFormat *format = [[NSOpenGLPixelFormat alloc] initWithAttributes:attrs];
        if (!format) return false;
        NSOpenGLView *view = [[NSOpenGLView alloc] initWithFrame:studio.contentView.bounds pixelFormat:format];
        context = view.openGLContext;
        if (!context) return false;
        studio.contentView = view;
    } else {
        studio.contentView = [[NSView alloc] initWithFrame:studio.contentView.bounds];
        studio.contentView.wantsLayer = YES;
    }
    [studio makeKeyAndOrderFront:nil];
    [context makeCurrentContext];
    [context update];
    return true;
}
void studio_auto(bool enabled) {
    NSString *base = [studio.title componentsSeparatedByString:@"  ·  "].firstObject;
    studio.title = [base stringByAppendingString:enabled ? @"  ·  Auto" : @"  ·  Manual"];
}
void studio_title(const char *name) { studio.title = @(name); }
bool studio_visible(void) { return (studio.occlusionState & NSWindowOcclusionStateVisible) != 0 && !studio.miniaturized; }
bool studio_key(void) { return studio.keyWindow; }
void studio_current(size_t *width, size_t *height) {
    [context makeCurrentContext];
    [context update];
    NSSize size = studio.contentView.bounds.size;
    *width = MAX(1,size.width);
    *height = MAX(1,size.height);
}
void studio_present(const uint32_t *pixels, size_t width, size_t height) {
    if (probe && !lit) {
        uint32_t sample[64 * 64];
        if (context) {
            glReadPixels((GLint)width / 2 - 32, (GLint)height / 2 - 32, 64, 64, GL_RGBA, GL_UNSIGNED_BYTE, sample);
            pixels = sample;
        }
        for (size_t i = 0; i < (context ? 4096 : width * height); ++i) {
            if (pixels[i] & 0xffffff) { lit = true; break; }
        }
    }
    if (context) {
        [context flushBuffer];
        [NSOpenGLContext clearCurrentContext];
        return;
    }
    NSData *data = [NSData dataWithBytes:pixels length:width*height*4];
    CGDataProviderRef provider = CGDataProviderCreateWithCFData((__bridge CFDataRef)data);
    CGColorSpaceRef space = CGColorSpaceCreateDeviceRGB();
    CGImageRef image = CGImageCreate(width,height,8,32,width*4,space,kCGBitmapByteOrder32Little|kCGImageAlphaNoneSkipFirst,
        provider,NULL,false,kCGRenderingIntentDefault);
    [CATransaction begin];
    [CATransaction setDisableActions:YES];
    studio.contentView.layer.contents = (__bridge id)image;
    [CATransaction commit];
    CGImageRelease(image);
    CGColorSpaceRelease(space);
    CGDataProviderRelease(provider);
}
void studio_end(void) {
    [NSOpenGLContext clearCurrentContext];
    [context clearDrawable];
    context = nil;
    [studio orderOut:nil];
    studio = nil;
}
