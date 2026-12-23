#import <AppKit/AppKit.h>

void desktop_about(void) { [NSApp orderFrontStandardAboutPanel:nil]; }

void desktop_tip(void *ptr, const char *text) {
    NSView *view = (__bridge NSView *)ptr;
    NSString *tip = text ? @(text) : nil;
    if (view.toolTip != tip && ![view.toolTip isEqual:tip]) view.toolTip = tip;
}

static char *response(id object) {
    NSData *data = [NSJSONSerialization dataWithJSONObject:object options:NSJSONWritingFragmentsAllowed error:nil];
    return data ? strdup([[NSString alloc] initWithData:data encoding:NSUTF8StringEncoding].UTF8String) : NULL;
}

static char *prompt(const char *initial, NSString *title, NSString *hint) {
    NSAlert *dialog = [NSAlert new];
    dialog.messageText = title;
    dialog.informativeText = hint;
    NSTextField *field = [[NSTextField alloc] initWithFrame:NSMakeRect(0,0,380,25)];
    field.stringValue = @(initial);
    field.accessibilityLabel = dialog.messageText;
    dialog.accessoryView = field;
    dialog.window.initialFirstResponder = field;
    [dialog addButtonWithTitle:@"Save"];
    [dialog addButtonWithTitle:@"Cancel"];
    return [dialog runModal] == NSAlertFirstButtonReturn ? response(field.stringValue) : NULL;
}

char *desktop_languages(const char *initial) {
    return prompt(initial, @"Preferred station languages", @"Separate names with commas, for example English, Russian. Leave empty to show all languages.");
}
char *desktop_limit(const char *initial) {
    return prompt(initial, @"Stations per download", @"Enter a number from 10 to 10000. This applies to the next manual download.");
}
char *desktop_snap(const char *initial) {
    return prompt(initial, @"Window snap distance", @"Enter a number from 1 to 32 in unscaled player pixels.");
}

@interface MarkList : NSObject <NSTableViewDataSource, NSTableViewDelegate>
@property(nonatomic,strong) NSArray *rows;
@property(nonatomic,strong) NSArray<NSButton *> *buttons;
@end
@implementation MarkList
- (NSInteger)numberOfRowsInTableView:(NSTableView *)table { return self.rows.count; }
- (id)tableView:(NSTableView *)table objectValueForTableColumn:(NSTableColumn *)col row:(NSInteger)row {
    return self.rows[row][col.identifier];
}
- (void)tableViewSelectionDidChange:(NSNotification *)note {
    NSTableView *table = note.object;
    NSInteger count = table.numberOfSelectedRows;
    self.buttons[0].enabled = count > 0;
    self.buttons[1].enabled = count > 0;
    self.buttons[2].enabled = count == 1;
    self.buttons[3].enabled = count > 0;
}
- (void)open:(NSTableView *)table {
    if (table.clickedRow >= 0) [NSApp stopModalWithCode:NSAlertFirstButtonReturn];
}
@end

char *desktop_marks(const char *input) {
    MarkList *model = [MarkList new];
    model.rows = [NSJSONSerialization JSONObjectWithData:[NSData dataWithBytes:input length:strlen(input)] options:0 error:nil];
    NSAlert *dialog = [NSAlert new];
    dialog.messageText = @"Bookmarks";
    dialog.informativeText = @"Select files with Shift or Command. Open radio stations individually.";
    for (NSString *name in @[@"Open",@"Enqueue",@"Edit…",@"Remove",@"Cancel"]) [dialog addButtonWithTitle:name];
    model.buttons = dialog.buttons;
    NSScrollView *scroll = [[NSScrollView alloc] initWithFrame:NSMakeRect(0,0,580,275)];
    scroll.hasVerticalScroller = YES;
    scroll.hasHorizontalScroller = YES;
    NSTableView *table = [[NSTableView alloc] initWithFrame:scroll.bounds];
    table.accessibilityLabel = @"Bookmarks";
    table.allowsMultipleSelection = YES;
    table.usesAlternatingRowBackgroundColors = YES;
    for (NSString *key in @[@"title",@"url"]) {
        NSTableColumn *column = [[NSTableColumn alloc] initWithIdentifier:key];
        column.title = [key isEqual:@"title"] ? @"Title" : @"Location";
        column.width = [key isEqual:@"title"] ? 210 : 345;
        column.editable = NO;
        [table addTableColumn:column];
    }
    table.dataSource = model;
    table.delegate = model;
    table.target = model;
    table.doubleAction = @selector(open:);
    scroll.documentView = table;
    dialog.accessoryView = scroll;
    dialog.window.initialFirstResponder = table;
    [table selectRowIndexes:[NSIndexSet indexSetWithIndex:0] byExtendingSelection:NO];
    NSInteger action = [dialog runModal] - NSAlertFirstButtonReturn;
    if (action < 0 || action > 3 || !table.numberOfSelectedRows) return NULL;
    NSMutableArray *indices = [NSMutableArray array];
    [table.selectedRowIndexes enumerateIndexesUsingBlock:^(NSUInteger index, BOOL *__unused stop) {
        [indices addObject:@(index)];
    }];
    NSMutableDictionary *result = [@{@"action":@(action),@"indices":indices} mutableCopy];
    if (action == 2) {
        NSDictionary *item = model.rows[table.selectedRow];
        NSAlert *edit = [NSAlert new];
        edit.messageText = @"Edit bookmark";
        edit.informativeText = @"Enter a local path, a file URL with a CUE range, or a public station URL.";
        NSView *fields = [[NSView alloc] initWithFrame:NSMakeRect(0,0,480,68)];
        NSArray *names = @[@"Title",@"Location"];
        NSMutableArray<NSTextField *> *values = [NSMutableArray array];
        for (NSInteger i=0;i<2;i++) {
            NSTextField *label = [NSTextField labelWithString:names[i]];
            label.frame = NSMakeRect(0,37-i*34,74,22);
            [fields addSubview:label];
            NSTextField *field = [[NSTextField alloc] initWithFrame:NSMakeRect(76,35-i*34,403,24)];
            field.accessibilityLabel = names[i];
            field.stringValue = item[i ? @"url" : @"title"];
            [fields addSubview:field];
            [values addObject:field];
        }
        edit.accessoryView = fields;
        edit.window.initialFirstResponder = values[0];
        [edit addButtonWithTitle:@"Save"];
        [edit addButtonWithTitle:@"Cancel"];
        if ([edit runModal] != NSAlertFirstButtonReturn) return NULL;
        result[@"title"] = values[0].stringValue;
        result[@"url"] = values[1].stringValue;
    }
    return response(result);
}

#import <ServiceManagement/ServiceManagement.h>
void desktop_login_settings(void) {
    if (@available(macOS 13, *)) [SMAppService openSystemSettingsLoginItems];
}

int desktop_login(bool toggle) {
    if (@available(macOS 13, *)) {
        SMAppService *service = SMAppService.mainAppService;
        if (toggle) {
            NSError *error = nil;
            BOOL remove = service.status == SMAppServiceStatusEnabled || service.status == SMAppServiceStatusRequiresApproval;
            if (!(remove ? [service unregisterAndReturnError:&error] : [service registerAndReturnError:&error])) {
                [[NSAlert alertWithError:error] runModal];
            }
        }
        return (int)service.status;
    }
    return -1;
}

char *desktop_view(const char *input) {
    NSDictionary *view=[NSJSONSerialization JSONObjectWithData:[NSData dataWithBytes:input length:strlen(input)] options:0 error:nil];
    NSAlert *alert=[NSAlert new];
    alert.messageText=[view[@"id"] length] ? @"Edit Smart View" : @"New Smart View";
    alert.informativeText=@"Search the entire library with words or a rule such as ?year >= 1990 AND genre HAS rock. Results update when tracks change.";
    NSView *body=[[NSView alloc] initWithFrame:NSMakeRect(0,0,425,100)];
    NSMutableArray<NSTextField *> *fields=[NSMutableArray array];
    for (NSInteger i=0;i<2;i++){
        NSString *label=i ? @"Search" : @"Name";
        NSTextField *caption=[NSTextField labelWithString:label];
        caption.frame=NSMakeRect(0,73-i*33,55,20);
        NSTextField *field=[NSTextField textFieldWithString:view[i ? @"query" : @"name"]];
        field.frame=NSMakeRect(58,71-i*33,365,25);
        field.accessibilityLabel=label;
        [body addSubview:caption];
        [body addSubview:field];
        [fields addObject:field];
    }
    NSButton *browser=[NSButton checkboxWithTitle:@"Browse by artist and album" target:nil action:nil];
    browser.frame=NSMakeRect(56,4,350,24);
    browser.state=[view[@"artistAlbumBrowser"] boolValue];
    [body addSubview:browser];
    alert.accessoryView=body;
    alert.window.initialFirstResponder=fields.firstObject;
    [alert addButtonWithTitle:@"Save"];
    [alert addButtonWithTitle:@"Cancel"];
    return [alert runModal]==NSAlertFirstButtonReturn ? response(@[fields[0].stringValue,fields[1].stringValue,[NSNumber numberWithBool:browser.state==NSControlStateValueOn]]) : NULL;
}

@interface AlbumChoices : NSObject
@property NSDictionary *pairs;
@property NSPopUpButton *albums;
@end
@implementation AlbumChoices
- (void)artistChanged:(NSPopUpButton *)artists {
    NSString *artist=artists.selectedItem.representedObject;
    NSArray *names=artist ? self.pairs[artist] : [self.pairs.allValues valueForKeyPath:@"@distinctUnionOfArrays.self"];
    [self.albums removeAllItems];
    [self.albums addItemWithTitle:@"All albums"];
    for (NSString *name in [names sortedArrayUsingSelector:@selector(localizedCaseInsensitiveCompare:)]) {
        NSMenuItem *item=[[NSMenuItem alloc] initWithTitle:name.length ? name : @"(Unknown album)" action:nil keyEquivalent:@""];
        item.representedObject=name;
        [self.albums.menu addItem:item];
    }
}
@end

char *desktop_browse(const char *input) {
    NSArray *data=[NSJSONSerialization JSONObjectWithData:[NSData dataWithBytes:input length:strlen(input)] options:0 error:nil];
    NSAlert *alert=[NSAlert new];
    alert.messageText=@"Browse Smart View";
    AlbumChoices *choices=[AlbumChoices new];
    choices.pairs=data[0];
    NSView *body=[[NSView alloc] initWithFrame:NSMakeRect(0,0,405,70)];
    NSPopUpButton *artists=[[NSPopUpButton alloc] initWithFrame:NSMakeRect(0,38,405,28) pullsDown:NO];
    artists.accessibilityLabel=@"Artist";
    [artists addItemWithTitle:@"All artists"];
    for (NSString *name in [choices.pairs.allKeys sortedArrayUsingSelector:@selector(localizedCaseInsensitiveCompare:)]) {
        NSMenuItem *item=[[NSMenuItem alloc] initWithTitle:name.length ? name : @"(Unknown artist)" action:nil keyEquivalent:@""];
        item.representedObject=name;
        [artists.menu addItem:item];
    }
    NSInteger artistIndex=[artists.menu indexOfItemWithRepresentedObject:data[1]];
    if (artistIndex>=0) [artists selectItemAtIndex:artistIndex];
    artists.target=choices;
    artists.action=@selector(artistChanged:);
    choices.albums=[[NSPopUpButton alloc] initWithFrame:NSMakeRect(0,4,405,28) pullsDown:NO];
    choices.albums.accessibilityLabel=@"Album";
    [choices artistChanged:artists];
    NSInteger index=[choices.albums.menu indexOfItemWithRepresentedObject:data[2]];
    if (index>=0) [choices.albums selectItemAtIndex:index];
    [body addSubview:artists];
    [body addSubview:choices.albums];
    alert.accessoryView=body;
    [alert addButtonWithTitle:@"Apply"];
    [alert addButtonWithTitle:@"Cancel"];
    return [alert runModal]==NSAlertFirstButtonReturn ? response(@[artists.selectedItem.representedObject ?: NSNull.null,choices.albums.selectedItem.representedObject ?: NSNull.null]) : NULL;
}
