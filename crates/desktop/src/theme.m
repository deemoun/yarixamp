#import "theme.h"
#import <objc/runtime.h>

// AppKit frames are in points. Use the same top-left desktop origin as the player.
static NSMutableDictionary *windowFrames;
static char windowKey;
static void rememberFrame(NSWindow *window) {
    NSString *key = objc_getAssociatedObject(window, &windowKey);
    if (!key || window.miniaturized || (window.styleMask & NSWindowStyleMaskFullScreen)) return;
    NSRect r = window.frame;
    if (NSWidth(r)<1 || NSHeight(r)<1) return;
    windowFrames[key] = @[@(lround(NSMinX(r))), @(lround(CGDisplayBounds(CGMainDisplayID()).size.height - NSMaxY(r))),
                          @(lround(NSWidth(r))), @(lround(NSHeight(r)))];
}

void desktop_load_frames(const char *json) {
    NSData *data = [NSData dataWithBytes:json length:strlen(json)];
    windowFrames = [NSJSONSerialization JSONObjectWithData:data options:NSJSONReadingMutableContainers error:nil];
    static dispatch_once_t once;
    dispatch_once(&once, ^{
        for (NSString *name in @[NSWindowDidMoveNotification, NSWindowDidResizeNotification, NSWindowWillCloseNotification]) {
            [NSNotificationCenter.defaultCenter addObserverForName:name object:nil queue:nil usingBlock:^(NSNotification *note) {
                rememberFrame(note.object);
            }];
        }
    });
}

const char *desktop_saved_frames(void) {
    static NSString *snapshot;
    NSData *data = [NSJSONSerialization dataWithJSONObject:windowFrames options:0 error:nil];
    snapshot = [[NSString alloc] initWithData:data encoding:NSUTF8StringEncoding];
    return snapshot.UTF8String;
}

void desktop_track_window(NSWindow *window, NSString *key) {
    if (!windowFrames || objc_getAssociatedObject(window, &windowKey)) return;
    NSArray *saved = windowFrames[key];
    if (saved.count == 4) {
        NSRect frame = window.frame;
        CGFloat top = CGDisplayBounds(CGMainDisplayID()).size.height - [saved[1] doubleValue];
        NSPoint origin = NSMakePoint([saved[0] doubleValue], top - 1);
        NSScreen *target = NSScreen.mainScreen;
        for (NSScreen *screen in NSScreen.screens) {
            if (NSPointInRect(origin,screen.frame)) { target = screen; break; }
        }
        NSRect area = target.visibleFrame;
        if (window.styleMask & NSWindowStyleMaskResizable) {
            frame.size.width = MIN(area.size.width, MAX(window.minSize.width,[saved[2] doubleValue]));
            frame.size.height = MIN(area.size.height, MAX(window.minSize.height,[saved[3] doubleValue]));
        }
        frame.origin.x = MAX(NSMinX(area), MIN(origin.x, NSMaxX(area)-frame.size.width));
        frame.origin.y = MAX(NSMinY(area), MIN(top, NSMaxY(area))-frame.size.height);
        [window setFrame:frame display:NO];
    }
    objc_setAssociatedObject(window, &windowKey, key, OBJC_ASSOCIATION_COPY_NONATOMIC);
    rememberFrame(window);
}

static NSColor *faceColor, *fieldColor, *inkColor, *accentColor, *buttonColor, *buttonInk;
static NSAppearance *panelAppearance;
static NSHashTable<NSWindow *> *panels;

static NSColor *rgbColor(uint32_t rgb) {
    return [NSColor colorWithSRGBRed:(rgb >> 16) / 255.0
        green:((rgb >> 8) & 255) / 255.0 blue:(rgb & 255) / 255.0 alpha:1];
}

static CGFloat panelScale = 1;

static void controlTitle(NSControl *control, NSString *title, NSRect rect, NSColor *ink) {
    NSMutableParagraphStyle *style = [NSMutableParagraphStyle new];
    style.lineBreakMode = NSLineBreakByTruncatingTail;
    if (!control.enabled) ink = [ink colorWithAlphaComponent:0.5];
    NSDictionary *attrs = @{ NSFontAttributeName:control.font ?: [NSFont systemFontOfSize:13],
        NSForegroundColorAttributeName:ink, NSParagraphStyleAttributeName:style };
    CGFloat h = [title sizeWithAttributes:attrs].height;
    rect.origin.y = round(NSMidY(rect)-h/2);
    rect.size.height = ceil(h);
    [title drawInRect:rect withAttributes:attrs];
}

@implementation YarixCheck
+ (instancetype)checkboxWithTitle:(NSString *)title target:(id)target action:(SEL)action {
    YarixCheck *button = [[self alloc] initWithFrame:NSMakeRect(0,0,160,24)];
    [button setButtonType:NSButtonTypeSwitch];
    button.title = title;
    button.target = target;
    button.action = action;
    [button sizeToFit];
    return button;
}
- (void)drawRect:(NSRect)dirty {
    if (!panelAppearance) return [super drawRect:dirty];
    CGFloat side = MIN(20,MIN(NSWidth(self.bounds),NSHeight(self.bounds)));
    NSRect r = NSMakeRect(0,round((NSHeight(self.bounds)-side)/2),side,side);
    BOOL on = self.state == NSControlStateValueOn;
    [(self.highlighted ? accentColor : [accentColor blendedColorWithFraction:0.35 ofColor:faceColor]) setFill];
    NSRectFill(r);
    [fieldColor setFill];
    NSRectFill(NSInsetRect(r,1,1));
    if (on) {
        [(self.enabled ? accentColor : buttonColor) setFill];
        NSRectFill(NSInsetRect(r,2,2));
        NSBezierPath *path = [NSBezierPath bezierPath];
        CGFloat y = NSMidY(r), delta = (self.isFlipped ? 1 : -1)*side/5;
        [path moveToPoint:NSMakePoint(0.23*side,y)];
        [path lineToPoint:NSMakePoint(0.43*side,y+delta)];
        [path lineToPoint:NSMakePoint(0.79*side,y-delta)];
        path.lineWidth = 2;
        [(self.enabled ? fieldColor : buttonInk) setStroke];
        [path stroke];
    }
    if (self.title.length) {
        NSRect label = NSMakeRect(side+5,0,MAX(0,NSWidth(self.bounds)-side-5),NSHeight(self.bounds));
        controlTitle(self,self.title,label,accentColor);
    }
}
@end

@implementation YarixPopup
- (void)drawRect:(NSRect)dirty {
    if (!panelAppearance) return [super drawRect:dirty];
    NSRect frame = NSInsetRect(self.bounds,0,1);
    [(self.highlighted ? accentColor : [fieldColor blendedColorWithFraction:0.5 ofColor:inkColor]) setFill];
    NSRectFill(frame);
    [fieldColor setFill];
    NSRectFill(NSInsetRect(frame,1,1));
    NSRect arrow, label;
    NSDivideRect(NSInsetRect(frame,1,1),&arrow,&label,23,NSMaxXEdge);
    [buttonColor setFill];
    NSRectFill(arrow);
    [buttonInk setFill];
    for (int i=0;i<5;i++) {
        NSRectFill(NSMakeRect(floor(NSMidX(arrow))-4+i,
            floor(NSMidY(arrow))+(self.isFlipped ? i-2 : 2-i),9-2*i,1));
    }
    label = NSInsetRect(label,5,0);
    NSImage *image = self.selectedItem.image;
    if (image) {
        NSRect icon;
        NSDivideRect(label,&icon,&label,NSHeight(label),NSMinXEdge);
        [image drawInRect:NSInsetRect(icon,1,1) fromRect:NSZeroRect operation:NSCompositingOperationSourceOver
            fraction:1 respectFlipped:YES hints:nil];
    }
    controlTitle(self,self.titleOfSelectedItem ?: @"",label,inkColor);
}
@end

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

void desktop_plugin_title(NSString *title, BOOL active) {
    [faceColor setFill];
    NSRectFill(NSMakeRect(0,0,275,14));
    NSColor *ink = active ? accentColor : [accentColor blendedColorWithFraction:0.22 ofColor:faceColor];
    [ink setFill];
    for (int y=5; y<=9; y+=2) NSRectFill(NSMakeRect(5,y,254,1));
    NSDictionary *attrs = @{NSFontAttributeName:[NSFont boldSystemFontOfSize:9], NSForegroundColorAttributeName:ink};
    NSString *caption = title.uppercaseString;
    NSSize size = [caption sizeWithAttributes:attrs];
    CGFloat width = MIN(232,ceil(size.width));
    CGFloat x = floor((264-width)/2);
    [faceColor setFill];
    NSRectFill(NSMakeRect(x-5,0,width+10,14));
    [caption drawInRect:NSMakeRect(x,round((14-size.height)/2),width+1,size.height) withAttributes:attrs];
    [buttonColor setFill];
    NSRectFill(NSMakeRect(264,3,9,9));
    [buttonInk setFill];
    for(int i=0;i<5;i++){
        NSRectFill(NSMakeRect(266+i,5+i,1,1));
        NSRectFill(NSMakeRect(270-i,5+i,1,1));
    }
}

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
    if ([view isKindOfClass:YarixButton.class] || [view isKindOfClass:YarixCheck.class] ||
        [view isKindOfClass:YarixPopup.class]) {
        view.needsDisplay = YES;
    } else if ([view isKindOfClass:NSTextField.class]) {
        NSTextField *field = (NSTextField *)view;
        if (field.editable || field.isBezeled || field.isBordered || field.drawsBackground) {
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
        if (table.delegate && [table.delegate respondsToSelector:@selector(tableView:viewForTableColumn:row:)])
            [table reloadData];
    } else if ([view isKindOfClass:NSTextView.class]) {
        NSTextView *text = (NSTextView *)view;
        text.backgroundColor = fieldColor;
        text.textColor = inkColor;
        text.insertionPointColor = accentColor;
    } else if (![view isKindOfClass:NSControl.class]) {
        for (NSView *child in view.subviews) styleControls(child);
    }
}

static CGFloat fittedScale(NSSize size, NSScreen *screen) {
    NSSize space = (screen ?: NSScreen.mainScreen).visibleFrame.size;
    if (!space.width || !size.width || !size.height) return panelScale;
    return MAX(0.5,MIN(panelScale,MIN((space.width-32)/size.width,(space.height-60)/size.height)));
}

// Resizable media and plug-in surfaces have their own user-controlled geometry.
static void scalePanel(NSWindow *window) {
    if (window.styleMask & NSWindowStyleMaskResizable) return;
    NSView *content = window.contentView;
    NSSize size = content.bounds.size;
    CGFloat scale = fittedScale(size,window.screen);
    NSSize next = NSMakeSize(round(size.width*scale),round(size.height*scale));
    if (NSEqualSizes(next,content.frame.size)) return;
    BOOL autoresize = content.autoresizesSubviews;
    content.autoresizesSubviews = NO;
    [window setContentSize:next];
    content.bounds = NSMakeRect(0,0,size.width,size.height);
    content.autoresizesSubviews = autoresize;
    [window setFrame:[window constrainFrameRect:window.frame toScreen:window.screen] display:YES];
}

void desktop_panel_scale(double scale) {
    panelScale = scale;
    for (NSWindow *window in panels.allObjects) scalePanel(window);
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
    scalePanel(window);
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
    NSView *body = alert.accessoryView;
    if ([body isMemberOfClass:NSView.class]) {
        body.wantsLayer = YES;
        body.layer.backgroundColor = faceColor.CGColor;
    }
    styleControls(body);
    if (body) {
        NSSize base = body.frame.size;
        // Keep accessory text readable alongside unscaled macOS alert buttons.
        CGFloat zoom = MAX(0.75,fittedScale(NSMakeSize(base.width,base.height+170),NSScreen.mainScreen));
        if (zoom != 1 && base.width && base.height) {
            NSView *wrapper = [[NSView alloc] initWithFrame:NSMakeRect(0,0,round(base.width*zoom),round(base.height*zoom))];
            wrapper.bounds = NSMakeRect(0,0,base.width,base.height);
            alert.accessoryView = wrapper;
            [body setFrameOrigin:NSZeroPoint];
            [wrapper addSubview:body];
        }
    }
    styleWindow(alert.window);
    for (NSButton *button in alert.buttons)
        button.bezelColor = button == alert.buttons.firstObject ? accentColor : buttonColor;
    return [alert runModal];
}
