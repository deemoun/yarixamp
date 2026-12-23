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
