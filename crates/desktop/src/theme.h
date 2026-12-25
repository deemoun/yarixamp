#import <AppKit/AppKit.h>

@interface YarixButton : NSButton
@end

@interface YarixCheck : NSButton
@end
@interface YarixPopup : NSPopUpButton
@end

void desktop_plugin_title(NSString *title, BOOL active);
void desktop_panel(NSWindow *window);
void desktop_track_window(NSWindow *window, NSString *key);
NSModalResponse desktop_modal(NSAlert *alert);
