// SDK entry points only. Rust receives commands on the winit event loop.
#import "theme.h"
#import <Carbon/Carbon.h>
#import <MediaPlayer/MediaPlayer.h>
#import <CoreAudio/CoreAudio.h>
#import <objc/runtime.h>

extern void desktop_action(const char *name, double value);
extern void desktop_file(const char *url, int mode);

static NSColor *faceColor, *fieldColor, *inkColor, *accentColor, *buttonColor, *buttonInk;
static NSAppearance *panelAppearance;
static NSHashTable<NSWindow *> *panels;

static NSColor *rgbColor(uint32_t rgb) {
    return [NSColor colorWithSRGBRed:(rgb >> 16) / 255.0
        green:((rgb >> 8) & 255) / 255.0 blue:(rgb & 255) / 255.0 alpha:1];
}

@implementation YarixButton
- (void)drawRect:(NSRect)dirty {
    BOOL primary = self.window.defaultButtonCell == self.cell || self.highlighted;
    NSColor *fill = primary ? accentColor : buttonColor;
    NSColor *ink = primary ? fieldColor : buttonInk;
    NSRect frame = NSInsetRect(self.bounds, 2, 3);
    [fieldColor setFill];
    NSRectFill(frame);
    [[fill blendedColorWithFraction:0.35 ofColor:ink] setFill];
    NSRectFill(NSInsetRect(frame,1,1));
    [fill setFill];
    NSRectFill(NSOffsetRect(NSInsetRect(frame,1.5,1.5),0.5,0.5));
    if (!self.enabled) ink = [ink blendedColorWithFraction:0.5 ofColor:fill];
    NSMutableParagraphStyle *style = [NSMutableParagraphStyle new];
    style.alignment = NSTextAlignmentCenter;
    style.lineBreakMode = NSLineBreakByTruncatingTail;
    NSDictionary *attributes = @{NSFontAttributeName:self.font, NSForegroundColorAttributeName:ink,
                                 NSParagraphStyleAttributeName:style};
    CGFloat height = [self.title sizeWithAttributes:attributes].height;
    [self.title drawInRect:NSMakeRect(3,round((self.bounds.size.height-height)/2),self.bounds.size.width-6,height)
            withAttributes:attributes];
}
@end

static void styleWindow(NSWindow *window) {
    window.appearance = panelAppearance;
    window.titlebarAppearsTransparent = YES;
    window.backgroundColor = faceColor;
}

void desktop_titlebar(void *view) {
    styleWindow(((__bridge NSView *)view).window);
}

// Only descend through app-owned containers. AppKit owns control internals.
static void styleControls(NSView *view) {
    if ([view isKindOfClass:YarixButton.class]) {
        view.needsDisplay = YES;
    } else if ([view isKindOfClass:NSTextField.class]) {
        NSTextField *field = (NSTextField *)view;
        if (field.editable || field.isBezeled || field.isBordered) {
            if (![field isKindOfClass:NSSearchField.class]) {
                field.bezeled = NO;
                field.bordered = NO;
                field.wantsLayer = YES;
                field.layer.borderWidth = 1;
                field.layer.borderColor = buttonColor.CGColor;
            }
            field.drawsBackground = YES;
            field.backgroundColor = fieldColor;
            field.textColor = inkColor;
        } else {
            field.textColor = accentColor;
        }
    } else if ([view isKindOfClass:NSButton.class]) {
        NSButton *button = (NSButton *)view;
        if (button.isBordered) button.bezelColor = button.window.defaultButtonCell == button.cell ? accentColor : buttonColor;
        else button.contentTintColor = inkColor;
    } else if ([view isKindOfClass:NSScrollView.class]) {
        NSScrollView *scroll = (NSScrollView *)view;
        scroll.backgroundColor = fieldColor;
        styleControls(scroll.documentView);
    } else if ([view isKindOfClass:NSTableView.class]) {
        NSTableView *table = (NSTableView *)view;
        table.usesAlternatingRowBackgroundColors = NO;
        table.backgroundColor = fieldColor;
        for (NSTableColumn *column in table.tableColumns) {
            if ([column.dataCell isKindOfClass:NSTextFieldCell.class])
                [(NSTextFieldCell *)column.dataCell setTextColor:inkColor];
        }
    } else if ([view isKindOfClass:NSTextView.class]) {
        NSTextView *text = (NSTextView *)view;
        text.backgroundColor = fieldColor;
        text.textColor = inkColor;
        text.insertionPointColor = accentColor;
    } else if (![view isKindOfClass:NSControl.class]) {
        for (NSView *child in view.subviews) styleControls(child);
    }
}

void desktop_panel(NSWindow *window) {
    if (!panels) panels = [NSHashTable weakObjectsHashTable];
    [panels addObject:window];
    styleWindow(window);
    if ([window isKindOfClass:NSPanel.class] && [window.contentView isMemberOfClass:NSView.class]) {
        window.contentView.wantsLayer = YES;
        window.contentView.layer.backgroundColor = faceColor.CGColor;
    }
    styleControls(window.contentView);
}

void desktop_theme(uint32_t face, uint32_t bg, uint32_t ink, uint32_t accent, uint32_t button, uint32_t buttonText, bool dark) {
    faceColor = rgbColor(face);
    fieldColor = rgbColor(bg);
    inkColor = rgbColor(ink);
    accentColor = rgbColor(accent);
    buttonColor = rgbColor(button);
    buttonInk = rgbColor(buttonText);
    panelAppearance = [NSAppearance appearanceNamed:dark ? NSAppearanceNameDarkAqua : NSAppearanceNameAqua];
    NSApp.appearance = panelAppearance;
    for (NSWindow *window in panels.allObjects) desktop_panel(window);
}

NSModalResponse desktop_modal(NSAlert *alert) {
    if (!panelAppearance) return [alert runModal];
    styleWindow(alert.window);
    NSView *body = alert.accessoryView;
    if ([body isMemberOfClass:NSView.class]) {
        body.wantsLayer = YES;
        body.layer.backgroundColor = faceColor.CGColor;
    }
    styleControls(body);
    for (NSButton *button in alert.buttons)
        button.bezelColor = button == alert.buttons.firstObject ? accentColor : buttonColor;
    return [alert runModal];
}

void desktop_stack_panel(void *activeView, void *panelView) {
    NSWindow *active = ((__bridge NSView *)activeView).window;
    NSWindow *panel = ((__bridge NSView *)panelView).window;
    if (!active.visible || !panel.visible || panel.miniaturized || active.level != panel.level) return;
    // Keep the selected panel in front without changing keyboard focus or pinning the group.
    [panel orderWindow:NSWindowBelow relativeTo:active.windowNumber];
}

static void openURLs(id __unused self, SEL __unused cmd, NSApplication *__unused app, NSArray<NSURL *> *urls) {
    for (NSURL *url in urls) {
        if (url.isFileURL) desktop_file(url.absoluteString.UTF8String, -1);
    }
}

static BOOL reopen(id __unused self, SEL __unused cmd, NSApplication *__unused app, BOOL __unused visible) {
    desktop_action("front", 0);
    return NO;
}

void desktop_install(void) {
    // winit requires its own delegate. Add missing callbacks before launch events arrive.
    id delegate = NSApp.delegate;
    Class cls = [delegate class];
    class_addMethod(cls, @selector(application:openURLs:), (IMP)openURLs, "v@:@@");
    SEL selector = @selector(applicationShouldHandleReopen:hasVisibleWindows:);
    struct objc_method_description method = protocol_getMethodDescription(
        @protocol(NSApplicationDelegate), selector, NO, YES);
    class_addMethod(cls, selector, (IMP)reopen, method.types);
    NSApp.delegate = nil;
    NSApp.delegate = delegate;
}

@interface YarixActions : NSObject
@end
@implementation YarixActions
- (void)readFiles:(NSPasteboard *)board mode:(int)mode {
    for (NSURL *url in [board readObjectsForClasses:@[NSURL.class] options:@{NSPasteboardURLReadingFileURLsOnlyKey:@YES}])
        if (url.isFileURL) desktop_file(url.absoluteString.UTF8String, mode);
}
- (void)playFiles:(NSPasteboard *)board userData:(NSString *)data error:(NSString **)error {
    [self readFiles:board mode:0];
}
- (void)enqueueFiles:(NSPasteboard *)board userData:(NSString *)data error:(NSString **)error {
    [self readFiles:board mode:1];
}
- (void)invoke:(NSMenuItem *)sender {
    desktop_action([sender.representedObject UTF8String], 0);
}
@end

static YarixActions *actions;
static NSMenuItem *globalItem, *cdAuto;
extern void cd_watch(bool);
void desktop_cd_auto(bool enabled) {
    cdAuto.state = enabled;
    cd_watch(enabled);
}
static NSMenu *audioTracks, *subtitles, *videoMenu, *outputs;

static void watchOutputs(void) {
    for (NSNumber *selector in @[@(kAudioHardwarePropertyDevices), @(kAudioHardwarePropertyDefaultOutputDevice)]) {
        AudioObjectPropertyAddress property = {selector.unsignedIntValue, kAudioObjectPropertyScopeGlobal, kAudioObjectPropertyElementMain};
        OSStatus status = AudioObjectAddPropertyListenerBlock(kAudioObjectSystemObject, &property, dispatch_get_main_queue(),
            ^(UInt32 __unused count, const AudioObjectPropertyAddress *__unused changes) {
                desktop_action("outputs", selector.unsignedIntValue == kAudioHardwarePropertyDefaultOutputDevice);
            });
        if (status) NSLog(@"Could not watch audio outputs (%d)", (int)status);
    }
    NSNotificationCenter *workspace = NSWorkspace.sharedWorkspace.notificationCenter;
    [workspace addObserverForName:NSWorkspaceDidWakeNotification object:nil queue:NSOperationQueue.mainQueue
        usingBlock:^(NSNotification *__unused note) { desktop_action("outputs", 2); }];
    [workspace addObserverForName:NSWorkspaceScreensDidWakeNotification object:nil queue:NSOperationQueue.mainQueue
        usingBlock:^(NSNotification *__unused note) { desktop_action("screens", 0); }];
    [NSNotificationCenter.defaultCenter addObserverForName:NSApplicationDidBecomeActiveNotification object:NSApp
        queue:NSOperationQueue.mainQueue usingBlock:^(NSNotification *__unused note) { desktop_action("active",0); }];
}

static NSMenu *menu(NSMenu *bar, NSString *title) {
    NSMenu *sub = [[NSMenu alloc] initWithTitle:title];
    [bar addItemWithTitle:title action:NULL keyEquivalent:@""].submenu = sub;
    return sub;
}

static NSMenuItem *item(NSMenu *menu, NSString *title, NSString *key, NSString *command) {
    NSMenuItem *item = [menu addItemWithTitle:title action:@selector(invoke:) keyEquivalent:key];
    item.target = actions;
    item.representedObject = command;
    return item;
}

void desktop_outputs(const char *json, const char *selected) {
    NSArray *devices = [NSJSONSerialization JSONObjectWithData:[NSData dataWithBytes:json length:strlen(json)] options:0 error:nil];
    [outputs removeAllItems];
    item(outputs, @"System Default", @"", @"output:").state = !selected;
    BOOL found = !selected;
    for (NSArray *device in devices) {
        NSString *uid = device[0];
        NSMenuItem *row = item(outputs, [device[1] length] ? device[1] : uid, @"", [@"output:" stringByAppendingString:uid]);
        if (selected && [uid isEqualToString:@(selected)]) { row.state = NSControlStateValueOn; found = YES; }
    }
    if (!found) [outputs addItemWithTitle:@"Selected output unavailable" action:nil keyEquivalent:@""];
    [outputs addItem:NSMenuItem.separatorItem];
    item(outputs, @"Audio Settings…", @"", @"audio");
}

static void remote(MPRemoteCommand *command, const char *name) {
    command.enabled = YES;
    [command addTargetWithHandler:^MPRemoteCommandHandlerStatus(MPRemoteCommandEvent *event) {
        double seconds = [event isKindOfClass:MPChangePlaybackPositionCommandEvent.class]
            ? ((MPChangePlaybackPositionCommandEvent *)event).positionTime : 0;
        desktop_action(name, seconds);
        return MPRemoteCommandHandlerStatusSuccess;
    }];
}

static const struct { UInt32 key; const char *name; } shortcuts[] = {
    {kVK_ANSI_Z, "previous"}, {kVK_ANSI_X, "play"}, {kVK_ANSI_C, "toggle"},
    {kVK_ANSI_V, "stop"}, {kVK_ANSI_B, "next"}, {kVK_Space, "toggle"},
    {kVK_LeftArrow, "previous"}, {kVK_RightArrow, "next"},
    {kVK_UpArrow, "louder"}, {kVK_DownArrow, "quieter"}, {kVK_ANSI_M, "mute"}
};
#define COUNT (sizeof(shortcuts) / sizeof(shortcuts[0]))
static EventHotKeyRef keys[COUNT];

static OSStatus hotkey(EventHandlerCallRef __unused handler, EventRef event, void *__unused context) {
    EventHotKeyID key;
    if (GetEventParameter(event, kEventParamDirectObject, typeEventHotKeyID, NULL,
                          sizeof(key), NULL, &key) || key.signature != 'YrAm' || key.id >= COUNT)
        return eventNotHandledErr;
    desktop_action(shortcuts[key.id].name, 0);
    return noErr;
}

unsigned desktop_shortcuts(bool enabled) {
    static EventHandlerRef handler;
    if (enabled && !handler) {
        EventTypeSpec type = {kEventClassKeyboard, kEventHotKeyPressed};
        if (InstallApplicationEventHandler(hotkey, 1, &type, NULL, &handler)) return COUNT;
    }
    unsigned failed = 0;
    for (UInt32 i = 0; i < COUNT; ++i) {
        if (enabled && !keys[i]) {
            EventHotKeyID key = {'YrAm', i};
            if (RegisterEventHotKey(shortcuts[i].key, controlKey | optionKey, key,
                                    GetApplicationEventTarget(), 0, &keys[i])) ++failed;
        } else if (!enabled && keys[i]) {
            UnregisterEventHotKey(keys[i]);
            keys[i] = NULL;
        }
    }
    globalItem.state = enabled ? NSControlStateValueOn : NSControlStateValueOff;
    return failed;
}

void desktop_menu(bool smoke) {
    if (actions) return;
    // Reload the bundled artwork even when the Dock has cached an older build.
    NSURL *url = [NSBundle.mainBundle URLForResource:@"AppIcon" withExtension:@"icns"];
    NSImage *icon = url ? [[NSImage alloc] initWithContentsOfURL:url] : nil;
    if (icon.isValid) NSApp.applicationIconImage = icon;
    actions = [YarixActions new];
    if (!smoke) NSApp.servicesProvider = actions;
    NSMenu *bar = [NSMenu new];
    NSMenu *app = menu(bar, @"YarixAmp");
    item(app, @"About YarixAmp", @"", @"about");
    item(app, @"Check for Updates…", @"", @"updates");
    item(app, @"Support YarixAmp", @"", @"support");
    item(app, @"Settings…", @",", @"settings");
    item(app, @"Library Settings…", @"", @"library-settings");
    item(app, @"Plug-ins…", @"", @"plugins");
    item(app, @"File Types…", @"", @"types");
    [app addItem:NSMenuItem.separatorItem];
    NSApp.servicesMenu = menu(app, @"Services");
    [app addItem:NSMenuItem.separatorItem];
    [app addItemWithTitle:@"Hide YarixAmp" action:@selector(hide:) keyEquivalent:@"h"];
    [app addItemWithTitle:@"Hide Others" action:@selector(hideOtherApplications:) keyEquivalent:@"h"]
        .keyEquivalentModifierMask = NSEventModifierFlagCommand | NSEventModifierFlagOption;
    [app addItemWithTitle:@"Show All" action:@selector(unhideAllApplications:) keyEquivalent:@""];
    [app addItem:NSMenuItem.separatorItem];
    item(app, @"Quit YarixAmp", @"q", @"quit");

    NSMenu *file = menu(bar, @"File");
    item(file, @"Open Audio or Playlist…", @"o", @"open");
    item(file, @"Media Servers…", @"", @"servers");
    item(file, @"Audio CD…", @"", @"cd");
    cdAuto = item(file, @"Play Inserted Audio CDs", @"", @"cd-auto");
    item(file, @"Disk Writer…", @"", @"writer");
    item(file, @"File Info…", @"i", @"info");
    item(file, @"Open Radio Stream…", @"u", @"radio");
    item(file, @"Radio Directory…", @"", @"directory");
    item(file, @"Open Folder…", @"O", @"folder");
    NSMenu *skins = menu(file, @"Skins");
    item(skins, @"Skin Museum…", @"", @"skin-museum");
    item(skins, @"Afterglow", @"", @"skin-afterglow");
    item(skins, @"Get Classic from Skin Museum", @"", @"skin-classic");
    [skins addItem:NSMenuItem.separatorItem];
    item(skins, @"Load Skin…", @"k", @"skin");
    item(file, @"Close Window", @"w", @"close");

    NSMenu *edit = menu(bar, @"Edit");
    [edit addItemWithTitle:@"Cut" action:@selector(cut:) keyEquivalent:@"x"];
    [edit addItemWithTitle:@"Copy" action:@selector(copy:) keyEquivalent:@"c"];
    [edit addItemWithTitle:@"Paste" action:@selector(paste:) keyEquivalent:@"v"];
    [edit addItemWithTitle:@"Select All" action:@selector(selectAll:) keyEquivalent:@"a"];

    NSMenu *play = menu(bar, @"Playback");
    item(play, @"Play / Pause", @" ", @"toggle").keyEquivalentModifierMask =
        NSEventModifierFlagCommand | NSEventModifierFlagShift;
    item(play, @"Stop", @".", @"stop");
    item(play, @"Previous Track", @"[", @"previous");
    item(play, @"Next Track", @"]", @"next");
    item(play, @"Volume Up", @"=", @"louder");
    item(play, @"Volume Down", @"-", @"quieter");
    item(play, @"Mute / Unmute", @"M", @"mute");
    item(play, @"Shuffle", @"", @"shuffle");
    item(play, @"Repeat", @"R", @"repeat");
    [play addItem:NSMenuItem.separatorItem];
    outputs = menu(play, @"Audio Output");
    if (!smoke) watchOutputs();
    globalItem = item(play, @"Global Shortcuts (⌃⌥)", @"", @"global");

    NSMenu *video = videoMenu = menu(bar, @"Video");
    item(video, @"Show Video or Open File…", @"4", @"video-show");
    item(video, @"Toggle Full Screen", @"", @"video-full");
    item(video, @"Half Size", @"", @"video-half");
    item(video, @"Actual Size", @"", @"video-normal");
    item(video, @"Double Size", @"", @"video-double");
    [video addItem:NSMenuItem.separatorItem];
    audioTracks = menu(video, @"Audio Track");
    subtitles = menu(video, @"Subtitles");

    NSMenu *marks = menu(bar, @"Bookmarks");
    item(marks, @"Bookmark Current Track", @"b", @"bookmark");
    item(marks, @"Bookmark Playlist Selection", @"B", @"bookmark-selection");
    item(marks, @"Show Bookmarks", @"n", @"bookmarks");

    NSMenu *studioMenu = menu(bar, @"Visualizers");
    item(studioMenu, @"AVS", @"4", @"avs").keyEquivalentModifierMask = NSEventModifierFlagCommand | NSEventModifierFlagOption;
    item(studioMenu, @"MilkDrop", @"6", @"milk");
    item(studioMenu, @"GOOM", @"7", @"goom");
    [studioMenu addItem:NSMenuItem.separatorItem];
    item(studioMenu, @"Previous Preset", @"", @"studio-prev");
    item(studioMenu, @"Next Preset", @"", @"studio-next");
    item(studioMenu, @"Toggle Automatic Rotation", @"", @"studio-auto");
    item(studioMenu, @"Select Preset…", @"", @"studio-pick");
    item(studioMenu, @"Toggle Favorite", @"", @"studio-favorite");
    item(studioMenu, @"Open Presets Folder", @"", @"studio-folder");
    [studioMenu addItem:NSMenuItem.separatorItem];
    item(studioMenu, @"AVS Editor…", @"", @"studio-editor");
    item(studioMenu, @"Toggle GOOM Cube", @"", @"studio-cube");
    for (int zoom=1;zoom<=4;zoom*=2)
        item(studioMenu,[NSString stringWithFormat:@"GOOM Zoom %d×",zoom],@"",[NSString stringWithFormat:@"studio-zoom:%d",zoom]);
    item(studioMenu, @"Dock / Undock Studio", @"", @"studio-dock");
    item(studioMenu, @"Import Presets…", @"", @"studio-import");
    item(studioMenu, @"Visualizer Settings…", @"", @"studio-settings");
    NSMenu *window = menu(bar, @"Window");
    item(window, @"Show Player", @"1", @"front");
    item(window, @"Toggle Equalizer", @"g", @"eq");
    item(window, @"Toggle Playlist", @"e", @"playlist");
    item(window, @"Media Library", @"2", @"library");
    item(window, @"Album Art", @"5", @"art");
    item(window, @"Audio Settings…", @"3", @"audio");
    [window addItem:NSMenuItem.separatorItem];
    item(window, @"Cycle Scale", @"D", @"scale");
    item(window, @"Windowshade", @"W", @"shade");
    item(window, @"Always on Top", @"T", @"pin");
    item(window, @"Minimize Player", @"m", @"minimize");
    [window addItemWithTitle:@"Bring All to Front" action:@selector(arrangeInFront:) keyEquivalent:@""];
    NSApp.mainMenu = bar;
    if (smoke) {
        NSEvent *key = [NSEvent keyEventWithType:NSEventTypeKeyDown location:NSZeroPoint
            modifierFlags:NSEventModifierFlagCommand | NSEventModifierFlagShift
            timestamp:0 windowNumber:0 context:nil characters:@"R"
            charactersIgnoringModifiers:@"R" isARepeat:NO keyCode:kVK_ANSI_R];
        [bar performKeyEquivalent:key];
        return;
    }

    MPRemoteCommandCenter *center = MPRemoteCommandCenter.sharedCommandCenter;
    remote(center.playCommand, "play");
    remote(center.pauseCommand, "pause");
    remote(center.stopCommand, "stop");
    remote(center.togglePlayPauseCommand, "toggle");
    remote(center.previousTrackCommand, "previous");
    remote(center.nextTrackCommand, "next");
    remote(center.changePlaybackPositionCommand, "seek");
    center.changePlaybackPositionCommand.enabled = NO;
}

void desktop_playing(const char *title, const char *artist, double duration, double position, double rate, bool live) {
    MPRemoteCommandCenter.sharedCommandCenter.changePlaybackPositionCommand.enabled = title && !live && duration > 0;
    MPNowPlayingInfoCenter *center = MPNowPlayingInfoCenter.defaultCenter;
    if (!title) {
        center.playbackState = MPNowPlayingPlaybackStateStopped;
        center.nowPlayingInfo = nil;
        return;
    }
    NSMutableDictionary *info = [@{
        MPMediaItemPropertyTitle: @(title),
        MPNowPlayingInfoPropertyIsLiveStream: [NSNumber numberWithBool:live],
        MPNowPlayingInfoPropertyPlaybackRate: @(rate)
    } mutableCopy];
    if (artist && *artist) info[MPMediaItemPropertyArtist] = @(artist);
    if (!live && duration > 0) {
        info[MPMediaItemPropertyPlaybackDuration] = @(duration);
        info[MPNowPlayingInfoPropertyElapsedPlaybackTime] = @(position);
    }
    center.nowPlayingInfo = info;
    center.playbackState = rate ? MPNowPlayingPlaybackStatePlaying : MPNowPlayingPlaybackStatePaused;
}

// Match winit's top-left desktop origin regardless of which screen has focus.
void desktop_pointer(double *x, double *y) {
    NSPoint point = NSEvent.mouseLocation;
    *x = point.x;
    *y = CGDisplayBounds(CGMainDisplayID()).size.height - point.y;
}

void desktop_work_area(NSScreen *screen, int32_t *bounds) {
    NSRect frame = screen.visibleFrame;
    bounds[0] = NSMinX(frame);
    bounds[1] = CGDisplayBounds(CGMainDisplayID()).size.height - NSMaxY(frame);
    bounds[2] = NSWidth(frame);
    bounds[3] = NSHeight(frame);
}

int desktop_radio(const char *initial, char *out, size_t capacity, bool directory) {
    NSAlert *alert = [NSAlert new];
    alert.messageText = directory ? @"Custom Radio Directory" : @"Internet Radio";
    alert.informativeText = directory
        ? @"Download an HTTP(S) M3U or PLS once and replace the saved custom list. Station URLs will be stored in your local library."
        : @"Enter an HTTP(S) audio or HLS URL. Connect Once allows redirects, linked playlists and segments on other hosts until Stop. No automatic reconnect.";
    NSTextField *field = [[NSTextField alloc] initWithFrame:NSMakeRect(0, 0, 400, 24)];
    field.placeholderString = @"https://…";
    field.stringValue = [NSString stringWithUTF8String:initial];
    alert.accessoryView = field;
    [alert addButtonWithTitle:directory ? @"Download Once" : @"Connect Once"];
    [alert addButtonWithTitle:@"Cancel"];
    alert.window.initialFirstResponder = field;
    if (desktop_modal(alert) != NSAlertFirstButtonReturn) return 0;
    return [field.stringValue getCString:out maxLength:capacity encoding:NSUTF8StringEncoding] ? 1 : -1;
}

void desktop_movie_choices(bool audio, const char *json, int selected) {
    NSMenu *sub = audio ? audioTracks : subtitles;
    [sub removeAllItems];
    if (!json) return;
    NSArray *labels = [NSJSONSerialization JSONObjectWithData:[NSData dataWithBytes:json length:strlen(json)] options:0 error:nil];
    for (NSUInteger i=0; i<labels.count; i++) {
        NSString *command = [NSString stringWithFormat:@"video-%@-%lu",audio ? @"audio" : @"subtitle",(unsigned long)i];
        NSMenuItem *entry = item(sub,labels[i],@"",command);
        entry.state = (int)i == selected ? NSControlStateValueOn : NSControlStateValueOff;
    }
}
NSMenu *desktop_video_menu(void) { return videoMenu; }

static NSPanel *writerPanel;
static NSTextField *writerLabel;

@interface WriterButtons : NSObject
@end
@implementation WriterButtons
- (void)cancel:(id)sender { desktop_action("writer-cancel",0); }
- (void)format:(NSPopUpButton *)button {
    [button.superview viewWithTag:201].hidden = button.indexOfSelectedItem < 4;
    [button.superview viewWithTag:202].hidden = button.indexOfSelectedItem < 4;
}
@end
static WriterButtons *writerButtons;

bool desktop_export_options(size_t count, size_t selected, size_t *scope, size_t *codec, uint32_t *kbps, void *rip) {
    if (!writerButtons) writerButtons = [WriterButtons new];
    NSAlert *alert = [NSAlert new];
    alert.messageText = rip ? @"Rip Audio CD" : @"Disk Writer";
    alert.informativeText = @"Write local audio without playback. Existing files keep their names. MP3 and Ogg require the offline FFmpeg plug-in.";
    NSView *body = [[NSView alloc] initWithFrame:NSMakeRect(0,0,390,106)];
    alert.accessoryView = body;
    NSArray *names = @[@"Source", @"Format", @"Bitrate"];
    NSArray *choices = @[
        @[@"From focused track to end", @"Selected tracks", @"Entire playlist", @"Choose audio files…", @"From next Play to end"],
        @[@"WAV (PCM)", @"AIFF (PCM)", @"FLAC", @"Apple Lossless (.m4a)", @"AAC (.m4a)", @"Ogg Vorbis", @"MP3"],
        @[@"128 kbps",@"160 kbps",@"192 kbps",@"256 kbps",@"320 kbps"]];
    NSMutableArray<NSPopUpButton *> *menus = [NSMutableArray array];
    for (NSInteger i=0;i<3;i++) {
        NSTextField *label = [NSTextField labelWithString:names[i]];
        label.frame = NSMakeRect(0,75-i*34,83,21);
        NSPopUpButton *menu = [[NSPopUpButton alloc] initWithFrame:NSMakeRect(82,72-i*34,306,28) pullsDown:NO];
        menu.accessibilityLabel = names[i];
        [menu addItemsWithTitles:choices[i]];
        [body addSubview:label];
        [body addSubview:menu];
        [menus addObject:menu];
        if (i==2) { label.tag=201; menu.tag=202; }
    }
    menus[0].autoenablesItems = NO;
    for (NSMenuItem *item in menus[0].itemArray) {
        NSInteger i = [menus[0] indexOfItem:item];
        item.enabled = i==3 || (i==1 ? selected>0 : count>0);
    }
    [menus[0] selectItemAtIndex:count ? 0 : 3];
    [menus[2] selectItemAtIndex:3];
    menus[1].target = writerButtons;
    menus[1].action = @selector(format:);
    [writerButtons format:menus[1]];
    NSTextField *pattern = nil, *playlist = nil;
    NSMutableArray *checks = [NSMutableArray array];
    if (rip) {
        body.subviews.firstObject.hidden = YES;
        menus[0].hidden = YES;
        [menus[1] selectItemAtIndex:2];
        [body setFrameSize:NSMakeSize(445,256)];
        NSArray *labels = @[@"Track name", @"Playlist"];
        for (int i=0;i<2;i++) {
            NSTextField *label = [NSTextField labelWithString:labels[i]];
            label.frame = NSMakeRect(0,221-i*30,82,23);
            [body addSubview:label];
            NSTextField *field = [NSTextField textFieldWithString:i ? @"<Artist> - <Album>" : @"<Artist> - <Album>/<#> - <Title>"];
            field.accessibilityLabel = labels[i];
            field.frame = NSMakeRect(84,221-i*30,358,24);
            [body addSubview:field];
            if (i) playlist = field; else pattern = field;
        }
        NSArray *options = @[@"Write tags", @"Add to library", @"Library playlist", @"M3U", @"Extended M3U", @"PLS"];
        for (int i=0;i<6;i++) {
            NSButton *b = [NSButton checkboxWithTitle:options[i] target:nil action:nil];
            b.state = i!=5;
            if (i==2 || i==4) [b bind:NSEnabledBinding toObject:checks[i-1] withKeyPath:@"state" options:nil];
            b.frame = NSMakeRect((i%3)*148, i<3 ? 152 : 122, 148, 24);
            [checks addObject:b];
            [body addSubview:b];
        }
        alert.informativeText = @"Use <Artist>, <Album>, <Year>, <#>, <Title> and / for folders. Playlists are saved alongside the tracks after a complete rip. MP3 and Ogg require the offline FFmpeg plug-in.";
    }
    [alert addButtonWithTitle:@"Continue…"];
    [alert addButtonWithTitle:@"Cancel"];
    if (desktop_modal(alert)!=NSAlertFirstButtonReturn) return false;
    if (rip) {
        extern void desktop_cd_result(const char *, void *);
        NSMutableDictionary *fields = [@{@"pattern":pattern.stringValue, @"playlist":playlist.stringValue} mutableCopy];
        NSArray *keys = @[@"tags", @"library", @"collection", @"m3u", @"extended", @"pls"];
        for (int i=0;i<6;i++) fields[keys[i]] = @([(NSButton *)checks[i] state] == NSControlStateValueOn);
        NSData *data = [NSJSONSerialization dataWithJSONObject:fields options:0 error:nil];
        desktop_cd_result([[NSString alloc] initWithData:data encoding:NSUTF8StringEncoding].UTF8String,rip);
    }
    *scope = menus[0].indexOfSelectedItem;
    *codec = menus[1].indexOfSelectedItem;
    *kbps = menus[2].titleOfSelectedItem.intValue;
    return true;
}

void desktop_export_status(const char *text) {
    if (!*text) { [writerPanel orderOut:nil]; return; }
    if (!writerPanel) {
        writerPanel = [[NSPanel alloc] initWithContentRect:NSMakeRect(0,0,430,102)
            styleMask:NSWindowStyleMaskTitled|NSWindowStyleMaskMiniaturizable backing:NSBackingStoreBuffered defer:NO];
        writerPanel.title = @"Disk Writer";
        [writerPanel center];
        writerLabel = [NSTextField labelWithString:@""];
        writerLabel.lineBreakMode = NSLineBreakByTruncatingMiddle;
        writerLabel.frame = NSMakeRect(18,58,394,23);
        [writerPanel.contentView addSubview:writerLabel];
        NSButton *cancel = [YarixButton buttonWithTitle:@"Cancel" target:writerButtons action:@selector(cancel:)];
        cancel.frame = NSMakeRect(312,12,102,32);
        [writerPanel.contentView addSubview:cancel];
        desktop_panel(writerPanel);
    }
    writerLabel.stringValue = [NSString stringWithUTF8String:text];
    if (!writerPanel.visible) [writerPanel orderFront:nil];
}

void desktop_visibility(bool menuBar, bool hideDock) {
    static NSStatusItem *status;
    if ((menuBar || hideDock) && !status) {
        status = [NSStatusBar.systemStatusBar statusItemWithLength:NSSquareStatusItemLength];
        NSImage *mark = [NSImage imageNamed:@"YarixMenu"];
        mark.template = YES;
        mark.size = NSMakeSize(18,18);
        status.button.image = mark;
        if (!mark) status.button.title = @"♫";
        status.button.accessibilityLabel = @"YarixAmp";
        NSMenu *menu = [NSMenu new];
        item(menu, @"Show Player", @"", @"front");
        item(menu, @"Play / Pause", @"", @"toggle");
        item(menu, @"Next Track", @"", @"next");
        item(menu, @"Settings…", @"", @"settings");
        item(menu, @"Quit YarixAmp", @"", @"quit");
        status.menu = menu;
    } else if (!menuBar && !hideDock && status) {
        [NSStatusBar.systemStatusBar removeStatusItem:status];
        status = nil;
    }
    NSApplicationActivationPolicy policy = hideDock && status ? NSApplicationActivationPolicyAccessory : NSApplicationActivationPolicyRegular;
    if (NSApp.activationPolicy != policy) [NSApp setActivationPolicy:policy];
}

void desktop_extension_menu(const char *json,bool popup){
    static NSString *last;
    NSString *text=@(json);
    if(!popup && [last isEqual:text])return;
    NSMenu *bar=NSApp.mainMenu;
    if(!bar)return;
    NSMenu *sub;
    if(popup)sub=[[NSMenu alloc] initWithTitle:@"Plug-in Actions"];
    else{
        last=text;
        sub=[bar itemWithTitle:@"Plug-ins"].submenu ?: menu(bar,@"Plug-ins");
        [sub removeAllItems];
    }
    NSArray *rows=[NSJSONSerialization JSONObjectWithData:[text dataUsingEncoding:NSUTF8StringEncoding] options:0 error:nil];
    for(NSArray *row in rows)item(sub,row[0],@"",row[1]);
    if(!popup||!rows.count)item(sub,@"Manage Plug-ins…",@"",@"plugins");
    if(popup)[sub popUpMenuPositioningItem:nil atLocation:NSEvent.mouseLocation inView:nil];
}
