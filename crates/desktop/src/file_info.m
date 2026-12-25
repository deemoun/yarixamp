// AppKit presentation only. Rust owns the draft, file access and commit.
#import "theme.h"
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
        desktop_track_window(album, @"artwork");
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
    desktop_panel(album);
    if (show) [album orderFront:nil];
}

@interface InfoAction : NSObject <NSWindowDelegate, NSTextFieldDelegate>
@property NSArray<NSButton *> *apply;
@property NSArray<NSTextField *> *modern;
@property NSArray<NSTextField *> *legacy;
@property NSPopUpButton *genre;
@end
@implementation InfoAction
- (void)controlTextDidChange:(NSNotification *)note {
    NSTextField *field = note.object;
    self.apply[field.tag].state = NSControlStateValueOn;
}
- (void)toggle:(NSButton *)button {
    BOOL enabled = button.state == NSControlStateValueOn;
    for (NSTextField *field in (button.tag == 1 ? self.legacy : self.modern)) field.enabled = enabled;
    if (button.tag == 1) self.genre.enabled = enabled;
}
- (void)choose:(NSButton *)button {
    [NSApp stopModalWithCode:button.tag];
}
- (BOOL)windowShouldClose:(NSWindow *)window {
    [NSApp stopModalWithCode:0];
    return NO;
}
@end

void desktop_info(const char *json, const void *bytes, size_t length,
                  void *context, void (*reply)(void *,const char *)) {
    NSDictionary *input = [NSJSONSerialization JSONObjectWithData:
        [NSData dataWithBytes:json length:strlen(json)] options:0 error:nil];
    NSArray *batch = [input[@"batch"] isKindOfClass:NSArray.class] ? input[@"batch"] : nil;
    NSMutableArray<NSButton *> *checks = [NSMutableArray array];
    BOOL writable = [input[@"write"] boolValue];
    BOOL playlist = [input[@"playlist"] boolValue];
    NSDictionary *draft = [input[@"id3"] isKindOfClass:NSDictionary.class] ? input[@"id3"] : nil;
    CGFloat height = draft ? 536 : 380;
    __attribute__((objc_precise_lifetime)) InfoAction *target = [InfoAction new];
    NSPanel *dialog = [[NSPanel alloc] initWithContentRect:NSMakeRect(0,0,608,height+66)
        styleMask:NSWindowStyleMaskTitled|NSWindowStyleMaskClosable backing:NSBackingStoreBuffered defer:NO];
    dialog.title = @"File Info";
    dialog.delegate = target;
    dialog.releasedWhenClosed = NO;
    NSView *body = [[NSView alloc] initWithFrame:NSMakeRect(16,52,576,height)];
    [dialog.contentView addSubview:body];
    NSArray *choices = @[writable ? @"Write Tags…" : @"Close", @"Cancel", @"List Only"];
    for (NSInteger i=0; i<3; i++) {
        if ((i==1 && !writable) || (i==2 && !playlist)) continue;
        NSButton *button = [YarixButton buttonWithTitle:choices[i] target:target action:@selector(choose:)];
        button.tag = i==2 ? 4 : (i==0 && writable ? 5 : 0);
        button.frame = NSMakeRect(i==2 ? 16 : 460-i*138,10,132,32);
        if (!button.tag) button.keyEquivalent = @"\e";
        [dialog.contentView addSubview:button];
        if (i==0 && writable) dialog.defaultButtonCell = button.cell;
    }
    NSTextField *filename = [NSTextField labelWithString:input[@"file"]];
    filename.font = [NSFont boldSystemFontOfSize:15];
    filename.lineBreakMode = NSLineBreakByTruncatingMiddle;
    filename.toolTip = input[@"file"];
    filename.frame = batch ? NSMakeRect(0,349,570,23) : NSMakeRect(146,349,424,23);
    [body addSubview:filename];
    NSImage *image = thumbnail(bytes,length);
    NSImageView *cover = [[NSImageView alloc] initWithFrame:NSMakeRect(0,244,132,132)];
    cover.image = image;
    cover.imageScaling = NSImageScaleProportionallyUpOrDown;
    cover.accessibilityLabel = @"Album cover";
    if (!batch) [body addSubview:cover];
    if (!image && !batch) {
        NSTextField *empty = [NSTextField labelWithString:@"No album art"];
        empty.alignment = NSTextAlignmentCenter;
        empty.frame = NSMakeRect(0,300,132,20);
        [body addSubview:empty];
    }
    NSTextField *details = [NSTextField wrappingLabelWithString:input[@"details"]];
    details.font = [NSFont systemFontOfSize:12];
    details.frame = batch ? NSMakeRect(0,286,570,61) : NSMakeRect(146,286,424,61);
    [body addSubview:details];
    NSBox *rule = [[NSBox alloc] initWithFrame:NSMakeRect(0,238,576,1)];
    rule.boxType = NSBoxSeparator;
    [body addSubview:rule];
    NSArray *actions = @[@"Choose…",@"Remove",@"Export…"];
    for (NSInteger i=0;!batch && i<3;i++) {
        NSButton *button = [YarixButton buttonWithTitle:actions[i] target:target action:@selector(choose:)];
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
        if (batch) {
            NSButton *check = [YarixCheck checkboxWithTitle:@"" target:nil action:NULL];
            check.frame = NSMakeRect(x+96,y,22,24);
            check.state = [batch[i] boolValue] ? NSControlStateValueOn : NSControlStateValueOff;
            check.accessibilityLabel = [@"Apply " stringByAppendingString:names[i]];
            [body addSubview:check];
            [checks addObject:check];
            field.frame = NSMakeRect(x+120,y,163,24);
            field.tag = i;
            field.delegate = target;
        }
        field.accessibilityLabel = names[i];
        field.editable = writable || (playlist && i<2);
        field.selectable = YES;
        [body addSubview:field];
        [fields addObject:field];
    }
    target.apply = checks;
    NSButton *v1, *v2;
    NSArray *keys = @[@"title",@"artist",@"album",@"year",@"comment",@"trackNumber"];
    NSMutableArray<NSTextField *> *legacy = [NSMutableArray array];
    NSPopUpButton *genre;
    if (draft) {
        for (NSView *view in body.subviews) view.frame = NSOffsetRect(view.frame,0,156);
        NSDictionary *tag = draft[@"tag"];
        NSArray *labels = @[@"Title",@"Artist",@"Album",@"Year",@"Comment",@"Track"];
        for (NSInteger i=0; i<6; i++) {
            CGFloat x=(i/3)*289, y=63-(i%3)*29;
            NSTextField *label = [NSTextField labelWithString:labels[i]];
            label.frame=NSMakeRect(x,y+3,92,20);
            label.alignment=NSTextAlignmentRight;
            [body addSubview:label];
            NSTextField *field=[NSTextField textFieldWithString:[tag[keys[i]] description]];
            field.frame=NSMakeRect(x+98,y,185,24);
            field.accessibilityLabel=[@"ID3v1 " stringByAppendingString:labels[i]];
            [legacy addObject:field];
            [body addSubview:field];
        }
        genre=[[YarixPopup alloc] initWithFrame:NSMakeRect(94,89,190,26) pullsDown:NO];
        genre.accessibilityLabel=@"ID3v1 genre";
        for (NSString *name in input[@"genres"]) {
            [genre addItemWithTitle:[NSString stringWithFormat:@"%ld · %@",(long)genre.numberOfItems,name]];
            genre.lastItem.tag=genre.numberOfItems-1;
        }
        NSInteger index=[tag[@"genreIndex"] integerValue];
        if (index>=genre.numberOfItems && index!=255) {
            [genre addItemWithTitle:[NSString stringWithFormat:@"Unknown (%ld)",(long)index]];
            genre.lastItem.tag=index;
        }
        [genre addItemWithTitle:@"None"];
        genre.lastItem.tag=255;
        [genre selectItemWithTag:index];
        [body addSubview:genre];
        target.legacy=legacy;
        target.modern=fields;
        target.genre=genre;
        v1=[YarixCheck checkboxWithTitle:@"ID3v1" target:target action:@selector(toggle:)];
        v2=[YarixCheck checkboxWithTitle:@"ID3v2" target:target action:@selector(toggle:)];
        v1.frame=NSMakeRect(12,91,80,22);
        v2.frame=NSMakeRect(480,412,86,22);
        v1.tag=1;
        v1.state=[draft[@"v1"] boolValue];
        v2.state=[draft[@"v2"] boolValue];
        for (NSButton *button in @[v1,v2]) { [body addSubview:button]; [target toggle:button]; }
        NSArray *titles=@[@"Copy to ID3v1",@"Copy to ID3v2",@"Undo Changes"];
        for (NSInteger i=0;i<3;i++) {
            NSButton *button=[YarixButton buttonWithTitle:titles[i] target:target action:@selector(choose:)];
            button.tag=6+i;
            button.frame=NSMakeRect(100+i*158,119,154,32);
            [body addSubview:button];
        }
        NSTextField *hint=[NSTextField labelWithString:@"ID3v1 limits · 30 bytes per field, 4 for year, 28 for comment with track"];
        hint.frame=NSMakeRect(292,89,282,28);
        hint.font=[NSFont systemFontOfSize:10];
        hint.maximumNumberOfLines=2;
        hint.lineBreakMode=NSLineBreakByWordWrapping;
        [body addSubview:hint];
    }
    dialog.initialFirstResponder = fields.firstObject.enabled ? fields.firstObject : legacy.firstObject;
    desktop_panel(dialog);
    [dialog center];
    desktop_track_window(dialog, @"file-info");
    NSInteger code;
retry:
    code = [NSApp runModalForWindow:dialog];
    [dialog orderOut:nil];
    if (code < 1 || code > 8 || (code==4 && !playlist) ||
        (code!=3 && code!=4 && !writable) || (code>=6 && !draft)) return;
    NSArray *values=[fields valueForKey:@"stringValue"];
    NSDictionary *updated=nil;
    if (draft) {
        NSMutableDictionary *tag=[NSMutableDictionary dictionary];
        for (NSInteger i=0;i<5;i++) tag[keys[i]]=legacy[i].stringValue;
        NSString *track=legacy.lastObject.stringValue;
        if (track.integerValue<0 || track.integerValue>255 || [track rangeOfCharacterFromSet:NSCharacterSet.decimalDigitCharacterSet.invertedSet].location!=NSNotFound) {
            if (code!=8) {
                NSAlert *warning=[NSAlert new];
                warning.messageText=@"Enter an ID3v1 track number from 0 to 255.";
                desktop_modal(warning);
                [dialog makeFirstResponder:legacy.lastObject];
                goto retry;
            }
        }
        tag[@"trackNumber"]=@(legacy.lastObject.integerValue & 255);
        tag[@"genreIndex"]=@(genre.selectedTag);
        updated=@{@"v1":[NSNumber numberWithBool:v1.state==NSControlStateValueOn],@"v2":[NSNumber numberWithBool:v2.state==NSControlStateValueOn],@"tag":tag,@"values":values};
    }
    NSMutableArray *apply = [NSMutableArray array];
    for (NSButton *check in checks) [apply addObject:[NSNumber numberWithBool:check.state == NSControlStateValueOn]];
    NSArray *output = @[@(code),values,updated ?: NSNull.null,batch ? apply : NSNull.null];
    NSData *data = [NSJSONSerialization dataWithJSONObject:output options:0 error:nil];
    if (data) reply(context,[[NSString alloc] initWithData:data encoding:NSUTF8StringEncoding].UTF8String);
}
