// AppKit presentation only. Rust owns the draft, file access and commit.
#import <AppKit/AppKit.h>
#import <ImageIO/ImageIO.h>

static NSImage *thumbnail(const void *bytes, size_t length) {
    if (!length) return nil;
    NSData *data = [NSData dataWithBytes:bytes length:length];
    CGImageSourceRef source = CGImageSourceCreateWithData((__bridge CFDataRef)data, NULL);
    if (!source) return nil;
    NSDictionary *options = @{(id)kCGImageSourceCreateThumbnailFromImageAlways:@YES,
                              (id)kCGImageSourceCreateThumbnailWithTransform:@YES,
                              (id)kCGImageSourceThumbnailMaxPixelSize:@1400};
    CGImageRef image = CGImageSourceCreateThumbnailAtIndex(source, 0, (__bridge CFDictionaryRef)options);
    CFRelease(source);
    if (!image) return nil;
    NSImage *result = [[NSImage alloc] initWithCGImage:image size:NSZeroSize];
    CGImageRelease(image);
    return result;
}

bool desktop_valid_image(const void *bytes, size_t length) {
    @autoreleasepool { return thumbnail(bytes,length) != nil; }
}

static NSPanel *album;
bool desktop_art_visible(void) { return album.visible; }
void desktop_art(bool show, const void *bytes, size_t length) {
    if (show && album.visible) { [album orderOut:nil]; return; }
    if (!show && !album.visible) return;
    if (!album) {
        album = [[NSPanel alloc] initWithContentRect:NSMakeRect(0,0,310,310)
            styleMask:NSWindowStyleMaskTitled|NSWindowStyleMaskClosable|NSWindowStyleMaskResizable
            backing:NSBackingStoreBuffered defer:NO];
        album.title = @"Album Art";
        album.releasedWhenClosed = NO;
        album.floatingPanel = NO;
        album.hidesOnDeactivate = NO;
        album.minSize = NSMakeSize(150,150);
        [album center];
        [album setFrameAutosaveName:@"YarixAmpDesktopAlbumArt"];
    }
    NSImage *image = thumbnail(bytes,length);
    NSImageView *view = [[NSImageView alloc] initWithFrame:album.contentView.bounds];
    view.image = image;
    if (!image) {
        NSTextField *label = [NSTextField labelWithString:@"No album art"];
        [label sizeToFit];
        label.frameOrigin = NSMakePoint((view.bounds.size.width-label.frame.size.width)/2,
                                        (view.bounds.size.height-label.frame.size.height)/2);
        label.autoresizingMask = NSViewMinXMargin|NSViewMaxXMargin|NSViewMinYMargin|NSViewMaxYMargin;
        [view addSubview:label];
    }
    view.imageScaling = image ? NSImageScaleProportionallyUpOrDown : NSImageScaleProportionallyDown;
    view.accessibilityLabel = image ? @"Album cover" : @"No album art";
    album.contentView = view;
    if (show) [album orderFront:nil];
}

@interface InfoAction : NSObject
@property NSInteger code;
@end
@implementation InfoAction
- (void)choose:(NSButton *)button {
    self.code = button.tag;
    [NSApp stopModalWithCode:NSModalResponseOK];
}
@end

void desktop_info(const char *json, const void *bytes, size_t length,
                  void *context, void (*reply)(void *,const char *)) {
    NSDictionary *input = [NSJSONSerialization JSONObjectWithData:
        [NSData dataWithBytes:json length:strlen(json)] options:0 error:nil];
    NSAlert *dialog = [NSAlert new];
    dialog.messageText = @"File Info";
    dialog.informativeText = input[@"file"];
    BOOL writable = [input[@"write"] boolValue];
    BOOL playlist = [input[@"playlist"] boolValue];
    [dialog addButtonWithTitle:writable ? @"Write Tags…" : @"Close"];
    if (writable || playlist) [dialog addButtonWithTitle:@"Cancel"];
    if (playlist) [dialog addButtonWithTitle:@"List Only"];
    NSView *body = [[NSView alloc] initWithFrame:NSMakeRect(0,0,576,380)];
    dialog.accessoryView = body;
    NSImage *image = thumbnail(bytes,length);
    NSImageView *cover = [[NSImageView alloc] initWithFrame:NSMakeRect(0,244,132,132)];
    cover.image = image;
    cover.imageScaling = NSImageScaleProportionallyUpOrDown;
    cover.accessibilityLabel = @"Album cover";
    [body addSubview:cover];
    NSTextField *details = [NSTextField wrappingLabelWithString:input[@"details"]];
    details.frame = NSMakeRect(146,292,424,78);
    [body addSubview:details];
    InfoAction *target = [InfoAction new];
    NSArray *actions = @[@"Choose…",@"Remove",@"Export…"];
    for (NSInteger i=0;i<3;i++) {
        NSButton *button = [NSButton buttonWithTitle:actions[i] target:target action:@selector(choose:)];
        button.frame = NSMakeRect(143+i*108,250,106,34);
        button.tag = i+1;
        button.enabled = i==2 ? image!=nil : writable && (!i || [input[@"embedded"] boolValue]);
        [body addSubview:button];
    }
    NSMutableArray<NSTextField *> *fields = [NSMutableArray array];
    NSArray *names = input[@"names"];
    const NSUInteger positions[] = {0,1,2,3,4,8,9,10,11,5,6,7,12,13,14,15};
    if (names.count != sizeof(positions)/sizeof(*positions)) return;
    for (NSUInteger i=0;i<names.count;i++) {
        NSUInteger slot = positions[i];
        CGFloat x = (slot/8)*289, y = 208-(slot%8)*29;
        NSTextField *label = [NSTextField labelWithString:names[i]];
        label.frame = NSMakeRect(x,y+3,92,20);
        label.alignment = NSTextAlignmentRight;
        [body addSubview:label];
        NSTextField *field = [NSTextField textFieldWithString:input[@"values"][i]];
        field.frame = NSMakeRect(x+98,y,185,24);
        field.accessibilityLabel = names[i];
        field.editable = writable || (playlist && i<2);
        field.selectable = YES;
        [body addSubview:field];
        [fields addObject:field];
    }
    dialog.window.initialFirstResponder = fields.firstObject;
    NSModalResponse result = [dialog runModal];
    [dialog.window orderOut:nil];
    if (!target.code && (result==NSAlertSecondButtonReturn || (result==NSAlertFirstButtonReturn && !writable))) return;
    if (!target.code && result!=NSAlertFirstButtonReturn && result!=NSAlertThirdButtonReturn) return;
    NSInteger code = target.code ?: (result==NSAlertThirdButtonReturn ? 4 : 5);
    NSArray *output = @[@(code),[fields valueForKey:@"stringValue"]];
    NSData *data = [NSJSONSerialization dataWithJSONObject:output options:0 error:nil];
    if (data) reply(context,[[NSString alloc] initWithData:data encoding:NSUTF8StringEncoding].UTF8String);
}
