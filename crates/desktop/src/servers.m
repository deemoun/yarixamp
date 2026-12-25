// AppKit presents labels and sends indices. URLs, credentials and playback stay in Rust.
#import "theme.h"

extern void desktop_servers(const char *json);

@interface ServerBrowser : NSObject<NSTableViewDataSource, NSTableViewDelegate, NSWindowDelegate>
@end
static ServerBrowser *browser;

@implementation ServerBrowser {
    NSPanel *panel;
    NSTextField *server, *user, *password, *search, *status, *title;
    NSMutableDictionary<NSString *,NSButton *> *buttons;
    NSTableView *table;
    NSArray<NSString *> *rows;
}

- (NSTextField *)field:(NSString *)name x:(int)x y:(int)y width:(int)width secure:(BOOL)secure {
    NSTextField *field = secure ? [NSSecureTextField new] : [NSTextField new];
    field.placeholderString = name;
    field.accessibilityLabel = name;
    field.frame = NSMakeRect(x,y,width,24);
    [panel.contentView addSubview:field];
    return field;
}
- (void)button:(NSString *)name x:(int)x y:(int)y width:(int)width {
    NSButton *button = [YarixButton buttonWithTitle:name target:self action:@selector(send:)];
    button.frame = NSMakeRect(x,y,width,30);
    buttons[name] = button;
    [panel.contentView addSubview:button];
}
- (NSTextField *)label:(NSString *)value x:(int)x y:(int)y width:(int)width {
    NSTextField *label = [NSTextField labelWithString:value];
    label.frame = NSMakeRect(x,y,width,20);
    label.lineBreakMode = NSLineBreakByTruncatingTail;
    [panel.contentView addSubview:label];
    return label;
}
- (instancetype)init {
    if (!(self=[super init])) return nil;
    panel = [[NSPanel alloc] initWithContentRect:NSMakeRect(0,0,732,532)
        styleMask:NSWindowStyleMaskTitled|NSWindowStyleMaskClosable|NSWindowStyleMaskMiniaturizable
        backing:NSBackingStoreBuffered defer:NO];
    panel.title = @"Media Servers";
    panel.releasedWhenClosed = NO;
    panel.delegate = self;
    [panel center];
    buttons = [NSMutableDictionary dictionary];
    [self label:@"Subsonic / Navidrome" x:18 y:499 width:300].font = [NSFont boldSystemFontOfSize:13];
    [self label:@"Session only. Use HTTPS outside trusted networks." x:330 y:499 width:385];
    server = [self field:@"https://music.example" x:18 y:466 width:271 secure:NO];
    user = [self field:@"Username" x:295 y:466 width:152 secure:NO];
    password = [self field:@"Password" x:453 y:466 width:159 secure:YES];
    [self button:@"Connect" x:616 y:463 width:100];
    [self label:@"UPnP / DLNA" x:18 y:431 width:110].font = [NSFont boldSystemFontOfSize:13];
    [self label:@"Discover sends a request to the local network." x:131 y:431 width:361];
    [self button:@"Discover" x:506 y:426 width:101];
    [self button:@"Disconnect" x:608 y:426 width:108];
    [self button:@"Back" x:14 y:384 width:75];
    [self button:@"Artists" x:90 y:384 width:76];
    [self button:@"Playlists" x:167 y:384 width:96];
    search = [self field:@"Search Subsonic songs" x:270 y:387 width:345 secure:NO];
    search.target = self;
    search.action = @selector(send:);
    [self button:@"Search" x:618 y:384 width:98];
    title = [self label:@"" x:18 y:354 width:690];
    title.font = [NSFont boldSystemFontOfSize:13];
    NSScrollView *scroll = [[NSScrollView alloc] initWithFrame:NSMakeRect(18,53,696,294)];
    scroll.hasVerticalScroller = YES;
    scroll.borderType = NSBezelBorder;
    table = [NSTableView new];
    table.allowsMultipleSelection = YES;
    table.rowHeight = 23;
    table.headerView = nil;
    table.usesAlternatingRowBackgroundColors = YES;
    table.accessibilityLabel = @"Server folders and tracks";
    NSTableColumn *col = [[NSTableColumn alloc] initWithIdentifier:@"item"];
    col.width = 672;
    [table addTableColumn:col];
    table.dataSource = self;
    table.delegate = self;
    table.target = self;
    table.doubleAction = @selector(send:);
    scroll.documentView = table;
    [panel.contentView addSubview:scroll];
    status = [self label:@"Offline" x:18 y:16 width:380];
    [self button:@"Open" x:406 y:12 width:90];
    [self button:@"Play" x:497 y:12 width:90];
    [self button:@"Enqueue" x:588 y:12 width:128];
    desktop_panel(panel); desktop_track_window(panel, @"servers");
    [self update:@{@"rows":@[], @"status":@"Offline"}];
    return self;
}
- (void)show { [panel makeKeyAndOrderFront:nil]; }
- (void)windowWillClose:(NSNotification *)note { password.stringValue = @""; }
- (NSInteger)numberOfRowsInTableView:(NSTableView *)view { return rows.count; }
- (id)tableView:(NSTableView *)view objectValueForTableColumn:(NSTableColumn *)col row:(NSInteger)i {
    return rows[i];
}
- (void)send:(id)sender {
    NSString *action = sender==table ? @"Open" : sender==search ? @"Search" : [(NSButton *)sender title];
    if (!buttons[action].enabled) return;
    NSMutableDictionary *args = [@{@"action":action} mutableCopy];
    if ([action isEqual:@"Connect"]) {
        args[@"server"] = server.stringValue;
        args[@"user"] = user.stringValue;
        args[@"password"] = password.stringValue;
        password.stringValue = @"";
    } else if ([action isEqual:@"Search"]) args[@"query"] = search.stringValue;
    else if ([action isEqual:@"Disconnect"]) {
        password.stringValue = user.stringValue = server.stringValue = search.stringValue = @"";
    } else if (sender==table || [@[@"Open",@"Play",@"Enqueue"] containsObject:action]) {
        NSMutableArray *selection = [NSMutableArray array];
        [table.selectedRowIndexes enumerateIndexesUsingBlock:^(NSUInteger i, BOOL *__unused stop) {
            [selection addObject:@(i)];
        }];
        args[@"rows"] = selection;
    }
    NSData *data = [NSJSONSerialization dataWithJSONObject:args options:0 error:nil];
    if (data) desktop_servers([[NSString alloc] initWithData:data encoding:NSUTF8StringEncoding].UTF8String);
}
- (void)update:(NSDictionary *)data {
    status.stringValue = data[@"status"] ?: @"";
    title.stringValue = data[@"title"] ?: @"";
    if (![rows isEqual:data[@"rows"]]) {
        rows = data[@"rows"];
        [table deselectAll:nil];
        [table reloadData];
        if (rows.count) [table scrollRowToVisible:0];
    }
    BOOL ready = ![data[@"busy"] boolValue];
    for (NSString *key in buttons) buttons[key].enabled = ready;
    buttons[@"Disconnect"].enabled = [data[@"connected"] boolValue];
    buttons[@"Back"].enabled = ready && [data[@"back"] boolValue];
    search.enabled = ready && [data[@"account"] boolValue];
    for (NSString *key in @[@"Search",@"Playlists",@"Artists"]) buttons[key].enabled = search.enabled;
    if ([data[@"plugin"] boolValue]) search.enabled=buttons[@"Search"].enabled=ready;
    for (NSString *key in @[@"Open",@"Play",@"Enqueue"]) buttons[key].enabled = ready && rows.count>0;
}
@end
void servers_open(void) {
    if (!browser) browser = [ServerBrowser new];
    [browser show];
}
void servers_show(const char *json) {
    NSData *data = [NSData dataWithBytes:json length:strlen(json)];
    [browser update:[NSJSONSerialization JSONObjectWithData:data options:0 error:nil]];
}
