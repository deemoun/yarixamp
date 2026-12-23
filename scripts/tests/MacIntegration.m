// In-process checks need neither Accessibility permission nor the user's clipboard.
#import "../../crates/desktop/src/accessibility.m"
#import "../../crates/desktop/src/macos.m"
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

int main(void) {
    @autoreleasepool {
        [NSApplication sharedApplication];
        [NSApp finishLaunching];
        checkPanelStack();
        desktop_theme(0x191e39, 0x070c1d, 0xbbc7ef, 0x4cfff2, 0x343b5b, 0xbbc7ef, true);
        NSPanel *panel = [NSPanel new];
        NSTextField *field = [NSTextField textFieldWithString:@"Test title"];
        [panel.contentView addSubview:field];
        desktop_panel(panel);
        assert([field.backgroundColor isEqual:rgbColor(0x070c1d)]);
        assert([field.textColor isEqual:rgbColor(0xbbc7ef)]);
        desktop_theme(0xeeeeee, 0xffffff, 0, 0x152048, 0xcccccc, 0, false);
        assert([field.backgroundColor isEqual:rgbColor(0xffffff)]);
        assert([field.textColor isEqual:rgbColor(0)]);
        assert([field.stringValue isEqual:@"Test title"] && field.editable);
        desktop_menu(true);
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
