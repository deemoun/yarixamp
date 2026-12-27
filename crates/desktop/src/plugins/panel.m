#import <UserNotifications/UserNotifications.h>
#import <CoreImage/CoreImage.h>
#import "../theme.h"
extern void desktop_action(const char *, double);

char *desktop_plugin_choose(void) {
    NSOpenPanel *panel=[NSOpenPanel openPanel];
    panel.title=@"Select a .yarixplugin or .macampplugin package";
    panel.canChooseFiles=YES;
    panel.canChooseDirectories=YES;
    panel.treatsFilePackagesAsDirectories=NO;
    panel.allowsMultipleSelection=NO;
    return [panel runModal]==NSModalResponseOK && panel.URL.isFileURL ? strdup(panel.URL.fileSystemRepresentation) : NULL;
}

static char *encode(id object) {
    if (!object) return NULL;
    NSData *data=[NSJSONSerialization dataWithJSONObject:object options:NSJSONWritingFragmentsAllowed error:nil];
    return data ? strdup([[NSString alloc] initWithData:data encoding:NSUTF8StringEncoding].UTF8String) : NULL;
}

char *desktop_plugin_info(const unsigned char *data, size_t length) {
    @autoreleasepool {
        id info=[NSPropertyListSerialization propertyListWithData:[NSData dataWithBytes:data length:length]
                                                         options:NSPropertyListImmutable format:nil error:nil];
        if (![info isKindOfClass:NSDictionary.class] || ![NSJSONSerialization isValidJSONObject:info]) return NULL;
        return encode(info);
    }
}

static id decode(const char *data) {
    return [NSJSONSerialization JSONObjectWithData:[NSData dataWithBytes:data length:strlen(data)] options:0 error:nil];
}

@interface PluginPanel : NSPanel
@property NSPopUpButton *packages,*settings;
@property NSTextField *detail,*status;
@property NSButton *toggle,*removeButton,*edit,*network,*showWindow;
@property NSArray *rows;
@end

@implementation PluginPanel
- (void)add:(NSView *)view x:(CGFloat)x y:(CGFloat)y width:(CGFloat)width height:(CGFloat)height {
    view.frame=NSMakeRect(x,y,width,height);
    [self.contentView addSubview:view];
}
- (NSButton *)button:(NSString *)title action:(NSString *)action x:(CGFloat)x y:(CGFloat)y width:(CGFloat)width {
    NSButton *button=[YarixButton buttonWithTitle:title target:self action:@selector(performCommand:)];
    button.identifier=action;
    [self add:button x:x y:y width:width height:32];
    return button;
}
- (instancetype)init {
    self=[super initWithContentRect:NSMakeRect(0,0,530,280) styleMask:NSWindowStyleMaskTitled|NSWindowStyleMaskClosable
                            backing:NSBackingStoreBuffered defer:NO];
    if (!self) return nil;
    self.title=@"Plug-ins";
    self.releasedWhenClosed=NO;
    self.hidesOnDeactivate=NO;
    _packages=[YarixPopup new];
    _packages.target=self;
    _packages.action=@selector(selectPackage:);
    [_packages setAccessibilityLabel:@"Installed plug-ins"];
    [self add:_packages x:16 y:230 width:365 height:30];
    [self button:@"Install…" action:@"install" x:392 y:230 width:122];
    _detail=[NSTextField labelWithString:@""];
    _detail.lineBreakMode=NSLineBreakByTruncatingMiddle;
    [self add:_detail x:20 y:204 width:490 height:22];
    _status=[NSTextField wrappingLabelWithString:@""];
    _status.selectable=YES;
    [self add:_status x:20 y:104 width:490 height:92];
    _settings=[YarixPopup new];
    [_settings setAccessibilityLabel:@"Plug-in settings"];
    [self add:_settings x:16 y:64 width:365 height:30];
    _edit=[self button:@"Configure…" action:@"edit" x:392 y:64 width:122];
    _toggle=[YarixCheck checkboxWithTitle:@"Enabled" target:self action:@selector(performCommand:)];
    _toggle.identifier=@"toggle";
    [self add:_toggle x:16 y:15 width:112 height:32];
    _network=[self button:@"Allow Network Once…" action:@"network" x:126 y:15 width:166];
    _showWindow=[self button:@"Show" action:@"show" x:298 y:15 width:86];
    _removeButton=[self button:@"Remove…" action:@"remove" x:392 y:15 width:122];
    [self center];
    return self;
}
- (void)performCommand:(NSButton *)sender {
    NSString *key=self.packages.selectedItem.representedObject ?: @"";
    NSString *action=[sender.identifier isEqual:@"install"] ? @"plugins-install" :
        [NSString stringWithFormat:@"plugins-%@:%@",sender.identifier,key];
    desktop_action(action.UTF8String,MAX(0,self.settings.indexOfSelectedItem));
}
- (void)selectPackage:(id)sender {
    NSDictionary *row=self.rows.count ? self.rows[self.packages.indexOfSelectedItem] : nil;
    BOOL actionsOnly=[row[@"actionsOnly"] boolValue];
    BOOL enabled=[row[@"enabled"] boolValue],online=[row[@"online"] boolValue];
    self.packages.enabled = row != nil;
    self.detail.stringValue=row[@"detail"] ?: @"No plug-ins installed.";
    self.status.stringValue=actionsOnly ? row[@"status"] : row ? [NSString stringWithFormat:@"%@  •  %@\n%@",enabled ? @"Enabled":@"Disabled",
        online ? @"Network allowed for this run" : @"Offline",row[@"status"]] : @"Choose Install… and select an unpacked .yarixplugin or .macampplugin from a trusted source. New plug-ins start disabled.";
    self.toggle.enabled=[row[@"available"] boolValue];
    self.toggle.state=enabled ? NSControlStateValueOn : NSControlStateValueOff;
    self.showWindow.enabled=enabled && [row[@"window"] boolValue];
    self.network.enabled=enabled && [row[@"network"] boolValue];
    self.network.title=online ? @"Revoke Network" : @"Allow Network Once…";
    self.removeButton.enabled=row && !actionsOnly && ![row[@"id"] isEqual:@"default"];
    [self.settings removeAllItems];
    if ([row[@"settings"] isKindOfClass:NSArray.class]) {
        for (NSDictionary *s in row[@"settings"]) {
            [self.settings.menu addItemWithTitle:s[@"title"] action:nil keyEquivalent:@""];
        }
    }
    self.edit.title=actionsOnly ? @"Run…" : @"Configure…";
    self.edit.enabled=self.settings.enabled=self.settings.numberOfItems>0 && (actionsOnly || self.toggle.enabled);
    if (self.settings.numberOfItems) [self.settings selectItemAtIndex:0];
}
@end

static PluginPanel *panel;
bool desktop_plugins_visible(void) { return panel.visible; }
void desktop_plugins(const char *data, bool show) {
    if (!panel) { panel=[PluginPanel new]; desktop_panel(panel); desktop_track_window(panel, @"plugins"); }
    NSString *key=panel.packages.selectedItem.representedObject;
    NSInteger field=panel.settings.indexOfSelectedItem;
    panel.rows=decode(data);
    [panel.packages removeAllItems];
    for (NSDictionary *row in panel.rows) {
        NSMenuItem *item=[panel.packages.menu addItemWithTitle:row[@"title"] action:nil keyEquivalent:@""];
        item.representedObject=row[@"id"];
    }
    NSInteger selected=key ? [panel.packages indexOfItemWithRepresentedObject:key] : -1;
    if (panel.rows.count) [panel.packages selectItemAtIndex:MAX(0,selected)];
    [panel selectPackage:nil];
    if (selected>=0 && field>=0 && field<panel.settings.numberOfItems) [panel.settings selectItemAtIndex:field];
    if (show) [panel makeKeyAndOrderFront:nil];
}

char *desktop_plugin_edit(const char *data) {
    NSDictionary *input=decode(data), *s=input[@"field"];
    NSString *kind=s[@"type"];
    id value=input[@"value"];
    NSAlert *alert=[NSAlert new];
    alert.messageText=s[@"title"];
    BOOL secret=[kind isEqual:@"secret"],readOnly=[kind isEqual:@"qr"],number=[kind isEqual:@"number"];
    [alert addButtonWithTitle:readOnly ? @"Close":@"Apply"];
    if (!readOnly) [alert addButtonWithTitle:@"Cancel"];
    NSRect rect=NSMakeRect(0,0,340,26);
    NSButton *check=nil,*remember=nil;
    NSPopUpButton *popup=nil;
    NSTextField *field=nil;
    if ([kind isEqual:@"choice"]) {
        popup=[[YarixPopup alloc] initWithFrame:rect pullsDown:NO];
        [popup addItemsWithTitles:s[@"choices"]];
        [popup selectItemWithTitle:value];
        alert.accessoryView=popup;
    } else if ([kind isEqual:@"checkbox"]) {
        check=[YarixCheck checkboxWithTitle:@"Enabled" target:nil action:nil];
        check.state=[value boolValue] ? NSControlStateValueOn : NSControlStateValueOff;
        alert.accessoryView=check;
    } else {
        if (secret) {
            if (![input[@"sessionOnly"] boolValue]) {
                remember=[YarixCheck checkboxWithTitle:@"Remember in macOS Keychain" target:nil action:nil];
                remember.state=[input[@"remember"] boolValue];
            }
            alert.informativeText=remember ? @"Clear the field to forget a saved password." : @"Stored for this session only.";
        }
        if (number) alert.informativeText=[NSString stringWithFormat:@"Whole number from %@ to %@",s[@"min"],s[@"max"]];
        field=secret ? [[NSSecureTextField alloc] initWithFrame:rect] : [[NSTextField alloc] initWithFrame:rect];
        field.stringValue=[value description];
        field.editable=!readOnly;
        field.selectable=YES;
        alert.accessoryView=field;
        if (remember) {
            NSView *box=[[NSView alloc] initWithFrame:NSMakeRect(0,0,340,58)];
            remember.frame=rect;
            field.frame=NSOffsetRect(rect,0,32);
            [box addSubview:field];
            [box addSubview:remember];
            alert.accessoryView=box;
        }
        if(readOnly && field.stringValue.length && field.stringValue.length<=1500){
            CIFilter *code=[CIFilter filterWithName:@"CIQRCodeGenerator"];
            [code setValue:[field.stringValue dataUsingEncoding:NSUTF8StringEncoding] forKey:@"inputMessage"];
            CIImage *image=code.outputImage;
            if(image){
                NSView *box=[[NSView alloc] initWithFrame:NSMakeRect(0,0,340,278)];
                [box addSubview:field];
                NSImageView *view=[[NSImageView alloc] initWithFrame:NSMakeRect(50,30,240,240)];
                NSCIImageRep *rep=[NSCIImageRep imageRepWithCIImage:[image imageByApplyingTransform:CGAffineTransformMakeScale(6,6)]];
                NSImage *icon=[[NSImage alloc] initWithSize:rep.size];
                [icon addRepresentation:rep];
                view.image=icon;
                [view setAccessibilityLabel:@"Connection QR code"];
                [box addSubview:view];
                alert.accessoryView=box;
            }
        }
    }
    [alert.accessoryView setAccessibilityLabel:s[@"title"]];
    alert.window.initialFirstResponder=remember ? field : alert.accessoryView;
    if (desktop_modal(alert)!=NSAlertFirstButtonReturn || readOnly) return NULL;
    if (popup) return encode(popup.titleOfSelectedItem);
    if (check) return encode(@(check.state==NSControlStateValueOn));
    if (number) return strdup(field.stringValue.UTF8String);
    if(secret)return encode(@[field.stringValue,@(remember && remember.state==NSControlStateValueOn)]);
    return encode(field.stringValue);
}

@interface PluginLines : NSPanel <NSTableViewDataSource, NSTableViewDelegate, NSWindowDelegate>
@property NSString *token,*key;
@property BOOL moving;
- (void)remember:(NSString *)reason;
@property NSArray *lines;
@property NSMutableDictionary<NSString *,NSControl *> *fields;
@property NSStackView *top,*bottom;
- (void)emit:(NSString *)event;
- (void)sendEventData:(NSDictionary *)event;
@property NSTableView *table;
@property NSFont *textFont;
@property NSTextAlignment alignment;
@end

@implementation PluginLines
- (instancetype)init {
    self=[super initWithContentRect:NSMakeRect(0,0,435,320)
        styleMask:NSWindowStyleMaskTitled|NSWindowStyleMaskClosable|NSWindowStyleMaskResizable
        backing:NSBackingStoreBuffered defer:NO];
    if (!self) return nil;
    self.delegate=self;
    self.releasedWhenClosed=NO;
    self.hidesOnDeactivate=NO;
    self.minSize=NSMakeSize(230,130);
    NSScrollView *scroll=[[NSScrollView alloc] initWithFrame:self.contentView.bounds];
    scroll.autoresizingMask=NSViewWidthSizable|NSViewHeightSizable;
    scroll.hasVerticalScroller=YES;
    _table=[[NSTableView alloc] initWithFrame:scroll.bounds];
    _table.headerView=nil;
    NSTableColumn *column=[[NSTableColumn alloc] initWithIdentifier:@"line"];
    column.width=scroll.bounds.size.width;
    [_table addTableColumn:column];
    _table.columnAutoresizingStyle=NSTableViewLastColumnOnlyAutoresizingStyle;
    _table.delegate=self;
    _table.dataSource=self;
    _table.target=self;
    _table.action=@selector(clicked:);
    scroll.documentView=_table;
    _fields=[NSMutableDictionary new];
    _top=[NSStackView new]; _bottom=[NSStackView new];
    NSStackView *stack=[NSStackView stackViewWithViews:@[_top,scroll,_bottom]];
    stack.orientation=NSUserInterfaceLayoutOrientationVertical;
    stack.alignment=NSLayoutAttributeLeading;
    stack.spacing=2;
    stack.translatesAutoresizingMaskIntoConstraints=NO;
    [self.contentView addSubview:stack];
    [NSLayoutConstraint activateConstraints:@[
        [stack.leadingAnchor constraintEqualToAnchor:self.contentView.leadingAnchor constant:5],
        [stack.trailingAnchor constraintEqualToAnchor:self.contentView.trailingAnchor constant:-5],
        [stack.topAnchor constraintEqualToAnchor:self.contentView.topAnchor constant:5],
        [stack.bottomAnchor constraintEqualToAnchor:self.contentView.bottomAnchor constant:-5]
    ]];
    [scroll setContentHuggingPriority:1 forOrientation:NSLayoutConstraintOrientationVertical];
    _top.spacing=_bottom.spacing=4;
    for(NSView *bar in @[_top,scroll,_bottom]){
        [bar.widthAnchor constraintEqualToAnchor:stack.widthAnchor].active=YES;
    }
    _top.hidden=_bottom.hidden=YES;
    [self center];
    return self;
}
- (NSInteger)numberOfRowsInTableView:(NSTableView *)sender {return self.lines.count;}
- (NSView *)tableView:(NSTableView *)sender viewForTableColumn:(NSTableColumn *)column row:(NSInteger)i {
    NSTextField *field=[NSTextField labelWithString:self.lines[i]];
    field.font=self.textFont ?: [NSFont systemFontOfSize:13];
    field.alignment=self.alignment;
    field.toolTip=field.stringValue;
    field.textColor=[column.dataCell textColor];
    return field;
}
- (void)remember:(NSString *)reason {
    if(!self.token||!self.key)return;
    NSRect r=self.frame;
    CGFloat y=CGDisplayBounds(CGMainDisplayID()).size.height-NSMaxY(r);
    [self sendEventData:@{@"event":@"placement",@"reason":reason,@"window":self.key,@"frame":@[@(lround(r.origin.x)),@(lround(y)),@(lround(r.size.width)),@(lround(r.size.height))]}];
}
- (void)windowWillMove:(NSNotification *)note { self.moving=YES; }
- (void)finishMove {
    if(!self.moving||!self.visible)return;
    if(NSEvent.pressedMouseButtons & 1){[self performSelector:@selector(finishMove) withObject:nil afterDelay:0.08];return;}
    self.moving=NO;
    [self remember:@"move"];
}
- (void)windowDidMove:(NSNotification *)note {
    if(!self.moving)return;
    [NSObject cancelPreviousPerformRequestsWithTarget:self selector:@selector(finishMove) object:nil];
    [self performSelector:@selector(finishMove) withObject:nil afterDelay:0.06];
}
- (void)windowDidEndLiveResize:(NSNotification *)note {[self remember:@"resize"];}
- (void)emit:(NSString *)event {
    if([event isEqual:@"window_shown"]||[event isEqual:@"window_hidden"])[self remember:event];
    [self sendEventData:@{@"event":event,@"window":self.key,@"line":@(self.table.selectedRow)}];
}
- (void)sendEventData:(NSDictionary *)event {
    NSData *bytes=[NSJSONSerialization dataWithJSONObject:@[self.token,event] options:0 error:nil];
    NSString *payload=[[NSString alloc] initWithData:bytes encoding:NSUTF8StringEncoding];
    desktop_action([@"plugins-ui:" stringByAppendingString:payload].UTF8String,0);
}
- (void)control:(NSControl *)sender {
    NSMutableDictionary *values=[NSMutableDictionary new];
    for(NSString *key in self.fields){
        NSControl *field=self.fields[key];
        if([field isKindOfClass:NSButton.class]) {
            if(field.tag==1)
                values[key]=@(field.integerValue!=0);
        }else if([(NSTextField *)field isEditable])values[key]=field.stringValue;
    }
    [self sendEventData:@{@"event":@"window_control",@"window":self.key,@"id":sender.identifier,@"values":values}];
}
- (void)updateControl:(NSDictionary *)v {
    NSControl *field=self.fields[v[@"id"]];
    if(!field)return;
    if(v[@"enabled"])field.enabled=[v[@"enabled"] boolValue];
    if(v[@"value"] && field.tag==1)field.integerValue=[v[@"value"] boolValue];
    NSString *text=v[@"text"];
    if(!text)return;
    if(text.length>200)text=[text substringToIndex:[text rangeOfComposedCharacterSequenceAtIndex:199].location];
    if([field isKindOfClass:NSButton.class])[(NSButton *)field setTitle:text];
    else field.stringValue=text;
    field.accessibilityLabel=text.length ? text : field.identifier;
}
- (void)controls:(NSArray *)controls {
    for(NSControl *field in self.fields.allValues)[field removeFromSuperview];
    [self.fields removeAllObjects];
    self.top.hidden=self.bottom.hidden=YES;
    self.top.distribution=self.bottom.distribution=NSStackViewDistributionGravityAreas;
    for(NSDictionary *c in controls){
        NSString *kind=c[@"type"];
        NSControl *field;
        if([kind isEqual:@"button"]) field=[YarixButton buttonWithTitle:@"" target:self action:@selector(control:)];
        else if([kind isEqual:@"check"]){
            field=[YarixCheck checkboxWithTitle:@"" target:self action:@selector(control:)];
            field.tag=1;
        }else if([kind isEqual:@"edit"]){
            field=[NSTextField new];
            [[field cell] setSendsActionOnEndEditing:NO];
            field.target=self;field.action=@selector(control:);
            [field setContentCompressionResistancePriority:250 forOrientation:NSLayoutConstraintOrientationHorizontal];
            [field setContentHuggingPriority:100 forOrientation:NSLayoutConstraintOrientationHorizontal];
        }else field=[NSTextField labelWithString:@""];
        field.identifier=c[@"id"];
        self.fields[field.identifier]=field;
        NSStackView *bar=[c[@"bar"] isEqual:@"bottom"] ? self.bottom:self.top;
        bar.hidden=NO;
        if([kind isEqual:@"edit"])bar.distribution=NSStackViewDistributionFill;
        [bar addArrangedSubview:field];
        if(c[@"width"]){
            NSLayoutConstraint *constraint=[field.widthAnchor constraintEqualToConstant:[c[@"width"] doubleValue]];
            constraint.priority=750; constraint.active=YES;
        }
        [self updateControl:c];
    }
}
- (BOOL)canBecomeKeyWindow{return YES;}
- (void)cancelOperation:(id)sender {[self close];}
- (void)windowDidBecomeKey:(NSNotification *)note { self.contentView.needsDisplay=YES; }
- (void)windowDidResignKey:(NSNotification *)note { self.contentView.needsDisplay=YES; }
- (void)clicked:(id)sender {if(self.table.selectedRow>=0)[self emit:@"window_click"];}
- (void)windowWillClose:(NSNotification *)note {[self emit:@"window_hidden"];}
@end

#include "skin.inc"
void desktop_plugin_event(const char *data) {
    static NSMutableDictionary<NSString *,NSMutableDictionary *> *windows;
    if(!windows) windows=[NSMutableDictionary dictionary];
    NSArray *args=decode(data);
    NSString *token=args[0];
    NSDictionary *v=args[1];
    NSString *cmd=v[@"cmd"];
    NSMutableDictionary *group=windows[token];
    NSString *key=[cmd isEqual:@"window"] ? v[@"id"]:v[@"window"];
    PluginLines *w=[key isKindOfClass:NSString.class]?group[key]:nil;
    if([cmd isEqual:@"close"]){
        for(PluginLines *win in group.allValues)[win orderOut:nil];
        [windows removeObjectForKey:token];
        return;
    }
    if([cmd isEqual:@"notify"]){
        UNUserNotificationCenter *center=UNUserNotificationCenter.currentNotificationCenter;
        [center requestAuthorizationWithOptions:UNAuthorizationOptionAlert completionHandler:^(BOOL granted, NSError *__unused error){
            if(!granted)return;
            UNMutableNotificationContent *content=[UNMutableNotificationContent new];
            content.title=v[@"title"];
            content.body=v[@"text"];
            [center addNotificationRequest:[UNNotificationRequest requestWithIdentifier:token content:content trigger:nil] withCompletionHandler:nil];
        }];
        return;
    }
    if(!group) windows[token]=group=[NSMutableDictionary new];
    if([cmd isEqual:@"skin"]||[cmd isEqual:@"skin_refresh"]){
        PluginLines *skin=group[@"@skin"];
        if(!skin){
            group[@"@skin"]=skin=[PluginLines new];
            skin.token=token;skin.key=@"@skin";skin.title=v[@"title"];
            skin.styleMask=NSWindowStyleMaskBorderless;
            skin.movableByWindowBackground=YES;
            skin.acceptsMouseMovedEvents=YES;
            skin.minSize=NSZeroSize;
            skin.contentView=[PluginArt new];
        }
        NSSize oldSize=skin.frame.size;
        [(PluginArt *)skin.contentView refresh:v];
        if([cmd isEqual:@"skin"]){[skin orderFront:nil];[skin emit:@"window_shown"];}
        else if(skin.visible && !NSEqualSizes(oldSize,skin.frame.size))[skin remember:@"resize"];
        return;
    }
    if([cmd isEqual:@"show"]){
        for(PluginLines *win in group.allValues)if(!win.visible){[win orderFront:nil];[win emit:@"window_shown"];}
        return;
    }
    if([cmd isEqual:@"window"]){
        BOOL first=!w;
        if(!w) { group[key]=w=[PluginLines new]; desktop_panel(w); }
        if(v[@"height"])[w setContentSize:NSMakeSize(w.frame.size.width,29*round(MAX(116,MIN(1000,[v[@"height"] doubleValue]))/29))];
        w.token=token;
        w.key=v[@"id"];
        w.title=[v[@"title"] length]>80 ? [v[@"title"] substringToIndex:80] : v[@"title"];
        if(first && ![v[@"hidden"] boolValue]){
            [w orderFront:nil];
            [w emit:@"window_shown"];
        }
        return;
    }
    if(!w)return;
    if([cmd isEqual:@"place"]){
        if(w.moving||w.inLiveResize)return;
        NSRect r=w.frame;
        NSArray *f=v[@"frame"];
        if(![key isEqual:@"@skin"] && [v[@"restore"] boolValue]){
            r.size.width=MAX(w.minSize.width,[f[2] doubleValue]);
            r.size.height=MAX(w.minSize.height,[f[3] doubleValue]);
        }
        r.origin.x=[f[0] doubleValue];
        r.origin.y=CGDisplayBounds(CGMainDisplayID()).size.height-[f[1] doubleValue]-r.size.height;
        if([v[@"restore"] boolValue]){
            BOOL reachable=NO;
            for(NSScreen *screen in NSScreen.screens){
                NSRect hit=NSIntersectionRect(r,screen.visibleFrame);
                if(hit.size.width>=40 && NSMaxY(hit)>=NSMaxY(r)-10 && hit.size.height>=12)reachable=YES;
            }
            if(!reachable&&NSScreen.mainScreen){
                NSRect screen=NSScreen.mainScreen.visibleFrame;
                r.origin=NSMakePoint(NSMinX(screen),NSMaxY(screen)-r.size.height);
            }
        }
        w.level=[v[@"pinned"] boolValue]?NSFloatingWindowLevel:NSNormalWindowLevel;
        if(!NSEqualRects(w.frame,r))[w setFrame:r display:YES];
        return;
    }
    if([cmd isEqual:@"window_show"]){[w orderFront:nil];[w emit:@"window_shown"];return;}
    if([cmd isEqual:@"window_hide"]){[w close];return;}
    if([key isEqual:@"@skin"])return;
    if([cmd isEqual:@"window_controls"]){[w controls:v[@"controls"]];desktop_panel(w);return;}
    if([cmd isEqual:@"window_set"]){[w updateControl:v];return;}
    if(![w.key isEqual:v[@"window"]])return;
    if([cmd isEqual:@"window_style"]){
        CGFloat size=v[@"size"] ? [v[@"size"] doubleValue] : (w.textFont.pointSize ?: 13);
        NSFont *font=[v[@"font"] isKindOfClass:NSString.class] ? [NSFont fontWithName:v[@"font"] size:size]:nil;
        w.textFont=font ?: [NSFont systemFontOfSize:size];
        if(v[@"align"])w.alignment=[v[@"align"] isEqual:@"center"] ? NSTextAlignmentCenter : [v[@"align"] isEqual:@"right"] ? NSTextAlignmentRight : NSTextAlignmentLeft;
        w.table.rowHeight=size+9;
        [w.table reloadData];
    }else if([cmd isEqual:@"window_lines"]){
        w.lines=v[@"lines"];
        [w.table deselectAll:nil];
        [w.table reloadData];
    }else if([cmd isEqual:@"window_select"]){
        if([v[@"line"] isKindOfClass:NSNumber.class] && [v[@"line"] unsignedLongLongValue]<w.lines.count){
            NSInteger row=[v[@"line"] integerValue];
            [w.table selectRowIndexes:[NSIndexSet indexSetWithIndex:row] byExtendingSelection:NO];
            [w.table scrollRowToVisible:row];
        }else [w.table deselectAll:nil];
    }
}

#import <Security/Security.h>
OSStatus desktop_secret(const char *account,const char *value,char **result) {
    NSDictionary *query=@{(id)kSecClass:(id)kSecClassGenericPassword,
        (id)kSecAttrService:@"com.deemoun.YarixAmp.desktop.plugins",
        (id)kSecAttrAccount:@(account),(id)kSecAttrSynchronizable:@NO};
    NSMutableDictionary *request=query.mutableCopy;
    if (!value) {
        request[(id)kSecReturnData]=@YES;
        CFTypeRef item=NULL;
        OSStatus status=SecItemCopyMatching((__bridge CFDictionaryRef)request,&item);
        if(status==errSecItemNotFound)return 0;
        if(status)return status;
        NSString *text=[[NSString alloc] initWithData:CFBridgingRelease(item) encoding:NSUTF8StringEncoding];
        if(!text)return errSecDecode;
        *result=strdup(text.UTF8String);
        return 0;
    }
    if(!*value){
        OSStatus status=SecItemDelete((__bridge CFDictionaryRef)query);
        return status==errSecItemNotFound ? 0:status;
    }
    NSDictionary *fields=@{(id)kSecValueData:[NSData dataWithBytes:value length:strlen(value)]};
    OSStatus status=SecItemUpdate((__bridge CFDictionaryRef)query,(__bridge CFDictionaryRef)fields);
    if(status!=errSecItemNotFound)return status;
    [request addEntriesFromDictionary:fields];
    return SecItemAdd((__bridge CFDictionaryRef)request,NULL);
}
