// In-process checks need neither Accessibility permission nor the user's clipboard.
#import "../../crates/desktop/src/accessibility.m"
#import "../../crates/desktop/src/theme.m"
#import "../../crates/desktop/src/macos.m"
#import "../../crates/desktop/src/plugins/panel.m"
#include <assert.h>

static NSString *lastAction;
static double lastValue;
static int documents;
void desktop_action(const char *key, double value) {
    lastAction = @(key);
    lastValue = value;
}
void desktop_file(const char *url, int mode) {
    assert([@(url) isEqual:@"file:///tmp/Test%20Track.wav"]);
    assert(mode == documents);
    documents++;
}
void desktop_cd_result(const char *s, void *ctx) {}
void cd_watch(bool enabled) {}

static void checkPanelStack(void) {
    NSMutableArray<NSWindow *> *windows = [NSMutableArray array];
    for (int i = 0; i < 4; i++) {
        NSWindow *w = [[NSWindow alloc] initWithContentRect:NSMakeRect(20,20,32,32)
            styleMask:NSWindowStyleMaskBorderless backing:NSBackingStoreBuffered defer:NO];
        [windows addObject:w];
        [w orderFront:nil];
    }
    NSWindow *eq = windows[0], *playlist = windows[1], *other = windows[2], *player = windows[3];
    NSWindow *key = NSApp.keyWindow;
    desktop_stack_panel((__bridge void *)player.contentView, (__bridge void *)playlist.contentView);
    desktop_stack_panel((__bridge void *)player.contentView, (__bridge void *)eq.contentView);
    NSArray *order = [NSWindow windowNumbersWithOptions:0];
    assert([order indexOfObject:@(player.windowNumber)] < [order indexOfObject:@(eq.windowNumber)]);
    assert([order indexOfObject:@(eq.windowNumber)] < [order indexOfObject:@(playlist.windowNumber)]);
    assert([order indexOfObject:@(playlist.windowNumber)] < [order indexOfObject:@(other.windowNumber)]);
    assert([order containsObject:@(other.windowNumber)] && key == NSApp.keyWindow);
    [eq orderOut:nil];
    desktop_stack_panel((__bridge void *)player.contentView, (__bridge void *)eq.contentView);
    assert(!eq.visible);
    for (NSWindow *w in windows) [w orderOut:nil];
}

static const double zooms[] = {0.5, 0.625, 0.75, 0.875, 0.9, 1, 1.1, 1.125, 1.25, 1.5};

static void checkPluginLayout(void) {
    PluginLines *list = [PluginLines new];
    list.lines = @[@"One", @"Two"];
    NSArray *controls = @[
        @{@"id":@"input", @"type":@"edit", @"text":@""},
        @{@"id":@"add", @"type":@"button", @"text":@"Add"},
        @{@"id":@"all", @"type":@"check", @"text":@"All", @"bar":@"bottom"}
    ];
    for (size_t i = 0; i < sizeof(zooms)/sizeof(*zooms); ++i) {
        double scale = zooms[i] * 2;
        desktop_panel_scale(scale * 0.5);
        [list setContentSize:NSMakeSize(230 * scale, 150 * scale)];
        [list controls:controls];
        desktop_panel(list);
        [list.contentView layoutSubtreeIfNeeded];
        assert(list.fields[@"input"].frame.size.width > 100);
        assert(list.table.enclosingScrollView.frame.size.height > 80);
        assert(NSMinY(list.top.frame) >= NSMaxY(list.table.enclosingScrollView.frame));
        assert(NSMaxY(list.bottom.frame) <= NSMinY(list.table.enclosingScrollView.frame));
        [list controls:@[]];
        [list.contentView layoutSubtreeIfNeeded];
        assert(list.table.enclosingScrollView.frame.size.height >= 150 * scale - 12);
    }
}

int main(void) {
    @autoreleasepool {
        [NSApplication sharedApplication];
        [NSApp finishLaunching];
        checkPanelStack();
        desktop_theme(0x191e39, 0x070c1d, 0xbbc7ef, 0x4cfff2, 0x343b5b, 0xbbc7ef, true);
        checkPluginLayout();
        desktop_load_frames("{}");
        NSPanel *original = [[NSPanel alloc] initWithContentRect:NSMakeRect(0,0,462,278)
            styleMask:NSWindowStyleMaskTitled|NSWindowStyleMaskResizable backing:NSBackingStoreBuffered defer:NO];
        [original center];
        desktop_track_window(original, @"test");
        [original setContentSize:NSMakeSize(510,302)];
        [NSNotificationCenter.defaultCenter postNotificationName:NSWindowDidResizeNotification object:original];
        desktop_load_frames(desktop_saved_frames());
        NSPanel *restored = [[NSPanel alloc] initWithContentRect:NSMakeRect(0,0,250,240)
            styleMask:NSWindowStyleMaskTitled|NSWindowStyleMaskResizable backing:NSBackingStoreBuffered defer:NO];
        desktop_track_window(restored, @"test");
        assert(NSEqualRects(restored.frame, original.frame));
        NSPanel *panel = [[NSPanel alloc] initWithContentRect:NSMakeRect(0,0,400,200)
            styleMask:NSWindowStyleMaskTitled backing:NSBackingStoreBuffered defer:NO];
        YarixCheck *check = [YarixCheck checkboxWithTitle:@"Enabled" target:nil action:nil];
        check.frame = NSMakeRect(12,10,170,24);
        [panel.contentView addSubview:check];
        [check performClick:nil];
        assert(check.state == NSControlStateValueOn);
        YarixPopup *popup = [[YarixPopup alloc] initWithFrame:NSMakeRect(12,46,220,26) pullsDown:NO];
        [popup addItemsWithTitles:@[@"First", @"Second"]];
        [popup selectItemAtIndex:1];
        [panel.contentView addSubview:popup];
        NSTextField *field = [NSTextField textFieldWithString:@"Test title"];
        field.frame=NSMakeRect(12,120,196,24);
        [panel.contentView addSubview:field];
        desktop_panel(panel);
        if (getenv("YARIXAMP_SNAPSHOT_DIR")) {
            NSView *view = panel.contentView;
            NSBitmapImageRep *bitmap = [view bitmapImageRepForCachingDisplayInRect:view.bounds];
            [view cacheDisplayInRect:view.bounds toBitmapImageRep:bitmap];
            NSString *file=[@(getenv("YARIXAMP_SNAPSHOT_DIR")) stringByAppendingPathComponent:@"native-panel.png"];
            assert([[bitmap representationUsingType:NSBitmapImageFileTypePNG properties:@{}] writeToFile:file atomically:YES]);
        }
        for (size_t i = 0; i < sizeof(zooms)/sizeof(*zooms); ++i) {
            double scale = zooms[i];
            desktop_panel_scale(scale);
            assert(panel.contentView.bounds.size.width == 400 && panel.contentView.frame.size.width == round(400 * scale));
            NSPoint point=[check convertPoint:NSMakePoint(40,12) toView:panel.contentView.superview];
            assert([panel.contentView hitTest:point] == check);
        }
        desktop_panel_scale(1.);
        assert(panel.contentView.frame.size.width == 400 && check.frame.size.width == 170);
        assert([popup.titleOfSelectedItem isEqual:@"Second"]);
        assert([field.backgroundColor isEqual:rgbColor(0x070c1d)]);
        assert([field.textColor isEqual:rgbColor(0xbbc7ef)]);
        desktop_theme(0xeeeeee, 0xffffff, 0, 0x152048, 0xcccccc, 0, false);
        assert([field.backgroundColor isEqual:rgbColor(0xffffff)]);
        assert([field.textColor isEqual:rgbColor(0)]);
        assert([field.stringValue isEqual:@"Test title"] && field.editable);
        desktop_menu(true, false);
        assert([lastAction isEqual:@"repeat"]);
        NSMenu *skins = [[[NSApp.mainMenu itemWithTitle:@"File"] submenu] itemWithTitle:@"Skins"].submenu;
        assert([[[skins itemWithTitle:@"Load Skin…"] keyEquivalent] isEqual:@"k"]);
        assert([[[skins itemWithTitle:@"Get Classic from Skin Museum"] representedObject] isEqual:@"skin-classic"]);
        [skins performActionForItemAtIndex:[skins indexOfItemWithTitle:@"Skin Museum…"]];
        assert([lastAction isEqual:@"skin-museum"]);
        [skins performActionForItemAtIndex:[skins indexOfItemWithTitle:@"Afterglow"]];
        assert([lastAction isEqual:@"skin-afterglow"]);
        NSMenu *app = [NSApp.mainMenu itemAtIndex:0].submenu;
        NSMenu *windows = [NSApp.mainMenu itemWithTitle:@"Window"].submenu;
        [app performActionForItemAtIndex:[app indexOfItemWithTitle:@"About YarixAmp"]];
        assert([lastAction isEqual:@"about"]);
        [app performActionForItemAtIndex:[app indexOfItemWithTitle:@"Check for Updates…"]];
        assert([lastAction isEqual:@"updates"]);
        [app performActionForItemAtIndex:[app indexOfItemWithTitle:@"Support YarixAmp"]];
        assert([lastAction isEqual:@"support"]);
        NSMenuItem *settings = [app itemWithTitle:@"Settings…"];
        NSMenuItem *audio = [windows itemWithTitle:@"Audio Settings…"];
        assert([settings.keyEquivalent isEqual:@","]);
        assert([audio.keyEquivalent isEqual:@"3"]);
        [app performActionForItemAtIndex:[app indexOfItem:settings]];
        assert([lastAction isEqual:@"settings"]);
        [windows performActionForItemAtIndex:[windows indexOfItem:audio]];
        assert([lastAction isEqual:@"audio"]);
        desktop_outputs("[[\"uid\",\"Headphones\"]]", "uid");
        assert([outputs itemAtIndex:1].state == NSControlStateValueOn);
        [outputs performActionForItemAtIndex:1];
        assert([lastAction isEqual:@"output:uid"]);

        NSPasteboard *board = [NSPasteboard pasteboardWithUniqueName];
        [board writeObjects:@[[NSURL fileURLWithPath:@"/tmp/Test Track.wav"],
                              [NSURL URLWithString:@"https://example.invalid/"]]];
        [actions playFiles:board userData:nil error:NULL];
        [actions enqueueFiles:board userData:nil error:NULL];
        [board releaseGlobally];
        assert(documents == 2);

        NSWindow *window = [[NSWindow alloc] initWithContentRect:NSMakeRect(0,0,200,100)
            styleMask:NSWindowStyleMaskBorderless backing:NSBackingStoreBuffered defer:NO];
        NSView *view = window.contentView;
        void *ptr = (__bridge void *)view;
        const char *tree = "{\"width\":100,\"height\":50,\"controls\":["
            "{\"label\":\"Play\",\"action\":\"play\",\"rect\":[1,1,20,10],\"range\":[0,0,0,0]},"
            "{\"label\":\"Volume\",\"action\":\"ax-volume\",\"rect\":[1,15,30,10],\"range\":[98,0,100,5]}]}";
        desktop_access(ptr, tree);
        assert(desktop_access_check(ptr));
        YarixControl *button = view.accessibilityChildren[0];
        YarixControl *slider = view.accessibilityChildren[1];
        assert(NSWidth(button.accessibilityFrame) == 40);
        assert([button accessibilityPerformPress] && [lastAction isEqual:@"play"]);
        assert([slider accessibilityPerformIncrement] && lastValue == 100);
        assert([slider accessibilityPerformDecrement] && lastValue == 93);
        desktop_access(ptr, tree);
        assert(view.accessibilityChildren[1] == slider);
        desktop_access(ptr, "{\"controls\":[]}");
        assert(![button accessibilityPerformPress]);
    }
}
