// SDK entry points only. Rust receives commands on the winit event loop.
#import <AppKit/AppKit.h>
#import <Carbon/Carbon.h>
#import <MediaPlayer/MediaPlayer.h>
#import <objc/runtime.h>

extern void desktop_action(const char *name, double value);
extern void desktop_file(const char *url);

static void openURLs(id __unused self, SEL __unused cmd, NSApplication *__unused app, NSArray<NSURL *> *urls) {
    for (NSURL *url in urls) {
        if (url.isFileURL) desktop_file(url.absoluteString.UTF8String);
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
- (void)invoke:(NSMenuItem *)sender {
    desktop_action([sender.representedObject UTF8String], 0);
}
@end

static YarixActions *actions;
static NSMenuItem *globalItem;
static NSMenu *audioTracks, *subtitles, *videoMenu;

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
    actions = [YarixActions new];
    NSMenu *bar = [NSMenu new];
    NSMenu *app = menu(bar, @"YarixAmp");
    [app addItemWithTitle:@"About YarixAmp" action:@selector(orderFrontStandardAboutPanel:) keyEquivalent:@""];
    item(app, @"Settings…", @",", @"settings");
    [app addItem:NSMenuItem.separatorItem];
    [app addItemWithTitle:@"Hide YarixAmp" action:@selector(hide:) keyEquivalent:@"h"];
    [app addItemWithTitle:@"Hide Others" action:@selector(hideOtherApplications:) keyEquivalent:@"h"]
        .keyEquivalentModifierMask = NSEventModifierFlagCommand | NSEventModifierFlagOption;
    [app addItemWithTitle:@"Show All" action:@selector(unhideAllApplications:) keyEquivalent:@""];
    [app addItem:NSMenuItem.separatorItem];
    item(app, @"Quit YarixAmp", @"q", @"quit");

    NSMenu *file = menu(bar, @"File");
    item(file, @"Open Audio or Playlist…", @"o", @"open");
    item(file, @"File Info…", @"i", @"info");
    item(file, @"Open Radio Stream…", @"u", @"radio");
    item(file, @"Radio Directory…", @"", @"directory");
    item(file, @"Open Folder…", @"O", @"folder");
    item(file, @"Load Skin…", @"k", @"skin");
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

    NSMenu *window = menu(bar, @"Window");
    item(window, @"Show Player", @"1", @"front");
    item(window, @"Toggle Equalizer", @"g", @"eq");
    item(window, @"Toggle Playlist", @"e", @"playlist");
    item(window, @"Media Library", @"2", @"library");
    item(window, @"Album Art", @"5", @"art");
    item(window, @"Audio Setup", @"3", @"audio");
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
    }

    MPRemoteCommandCenter *center = MPRemoteCommandCenter.sharedCommandCenter;
    remote(center.playCommand, "play");
    remote(center.pauseCommand, "pause");
    remote(center.stopCommand, "stop");
    remote(center.togglePlayPauseCommand, "toggle");
    remote(center.previousTrackCommand, "previous");
    remote(center.nextTrackCommand, "next");
    remote(center.changePlaybackPositionCommand, "seek");
}

void desktop_playing(const char *title, double duration, double position, double rate) {
    MPNowPlayingInfoCenter *center = MPNowPlayingInfoCenter.defaultCenter;
    if (!title) {
        center.playbackState = MPNowPlayingPlaybackStateStopped;
        center.nowPlayingInfo = nil;
        return;
    }
    center.nowPlayingInfo = @{
        MPMediaItemPropertyTitle: [NSString stringWithUTF8String:title],
        MPMediaItemPropertyPlaybackDuration: @(duration),
        MPNowPlayingInfoPropertyElapsedPlaybackTime: @(position),
        MPNowPlayingInfoPropertyPlaybackRate: @(rate)
    };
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
    if (alert.runModal != NSAlertFirstButtonReturn) return 0;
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
