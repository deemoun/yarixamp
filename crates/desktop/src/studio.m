#define GL_SILENCE_DEPRECATION
#import "theme.h"
#import <OpenGL/gl3.h>
#import <QuartzCore/QuartzCore.h>

extern void desktop_action(const char *, double);
static bool avsMode;
void studio_mode(bool avs) { avsMode=avs; }
@interface StudioWindow : NSWindow
@end
@implementation StudioWindow
- (void)rightMouseDown:(NSEvent *)event {
    NSMenu *menu=[NSApp.mainMenu itemWithTitle:@"Visualizers"].submenu;
    if (menu) [NSMenu popUpContextMenu:menu withEvent:event forView:self.contentView];
}
- (void)keyDown:(NSEvent *)event {
    unichar key=event.charactersIgnoringModifiers.length ? [event.charactersIgnoringModifiers characterAtIndex:0] : 0;
    if (avsMode) {
        int slot=-1;
        if (key>=NSF1FunctionKey && key<=NSF12FunctionKey) slot=key-NSF1FunctionKey;
        const unsigned short digits[]={29,18,19,20,21,23,22,26,28,25};
        for (int n=0;n<10;n++) if (event.keyCode==digits[n] && (n==0 || n>3 || (event.modifierFlags & (NSEventModifierFlagOption|NSEventModifierFlagControl|NSEventModifierFlagShift)))) slot=(event.modifierFlags & NSEventModifierFlagShift ? 22 : 12)+n;
        if (slot>=0) {
            desktop_action([NSString stringWithFormat:@"studio-slot:%d",slot+(event.modifierFlags & NSEventModifierFlagControl ? 32:0)].UTF8String,0);
            return;
        }
    }
    if (key>=NSF1FunctionKey && key<=NSF8FunctionKey) { desktop_action([NSString stringWithFormat:@"studio-effect:%d",key-NSF1FunctionKey].UTF8String,0); return; }
    switch (event.keyCode) {
        case 37: desktop_action("studio-pick",0); break;
        case 40: desktop_action("studio-settings",0); break;
        case 46: desktop_action("studio-cube",0); break;
        case 69: case 24: desktop_action("studio-in",0); break;
        case 78: case 27: desktop_action("studio-out",0); break;
        case 14: desktop_action("studio-editor",0); break;
        case 18: desktop_action("avs",0); break;
        case 19: desktop_action("milk",0); break;
        case 20: desktop_action("goom",0); break;
        case 15: desktop_action("studio-auto",0); break;
        case 16: case 43: case 123: desktop_action("studio-prev",0); break;
        case 32: case 47: case 124: desktop_action("studio-next",0); break;
        case 49: desktop_action("studio-auto",0); break;
        case 3: [self toggleFullScreen:nil]; break;
        case 53: [self performClose:nil]; break;
        default: [super keyDown:event];
    }
}
- (void)close {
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
        studio.contentMinSize = NSMakeSize(240,160);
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
    desktop_panel(studio); desktop_track_window(studio, @"studio");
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
    if (((NSOpenGLView *)studio.contentView).wantsBestResolutionOpenGLSurface) size=[studio.contentView convertSizeToBacking:size];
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
void studio_zoom(size_t width,size_t height) {
    if (!(studio.styleMask & NSWindowStyleMaskFullScreen))
        [studio setContentSize:NSMakeSize(width,height)];
}
void studio_dock(void *parent,bool dock) {
    if (studio.styleMask & NSWindowStyleMaskFullScreen) return;
    [studio.parentWindow removeChildWindow:studio];
    if (!dock) return;
    NSWindow *player=((__bridge NSView *)parent).window;
    NSRect r=player.frame, visible=player.screen.visibleFrame;
    CGFloat x=NSMaxX(r);
    if (x+studio.frame.size.width>NSMaxX(visible)) x=NSMinX(r)-studio.frame.size.width;
    [studio setFrameTopLeftPoint:NSMakePoint(MAX(x,NSMinX(visible)),NSMaxY(r))];
    [player addChildWindow:studio ordered:NSWindowAbove];
}
void studio_end(void) {
    [NSOpenGLContext clearCurrentContext];
    [context clearDrawable];
    context = nil;
    [studio.parentWindow removeChildWindow:studio];
    [studio orderOut:nil];
    studio = nil;
}

void studio_sync(void) {
    if (!context) return;
    [context makeCurrentContext];
    glFinish();
    [NSOpenGLContext clearCurrentContext];
}

void studio_retina(bool enabled) {
    ((NSOpenGLView *)studio.contentView).wantsBestResolutionOpenGLSurface=enabled;
    [context update];
}
