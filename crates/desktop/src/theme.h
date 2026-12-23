#import <AppKit/AppKit.h>

@interface YarixButton : NSButton
@end

@interface YarixCheck : NSButton
@end
@interface YarixPopup : NSPopUpButton
@end

void desktop_plugin_title(NSString *title, BOOL active);
void desktop_panel(NSWindow *window);
NSModalResponse desktop_modal(NSAlert *alert);
