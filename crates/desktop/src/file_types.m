// Launch Services and native controls only. Rust owns the selection and restore policy.
#import <AppKit/AppKit.h>
#import <UniformTypeIdentifiers/UniformTypeIdentifiers.h>

static char *jsonCopy(id object) {
    NSData *data = [NSJSONSerialization dataWithJSONObject:object options:0 error:nil];
    return data ? strdup([[NSString alloc] initWithData:data encoding:NSUTF8StringEncoding].UTF8String) : NULL;
}

char *desktop_types(void) {
    if (@available(macOS 12, *)) {
        NSBundle *bundle = NSBundle.mainBundle;
        NSWorkspace *ws = NSWorkspace.sharedWorkspace;
        NSMutableArray *items = [NSMutableArray array];
        for (NSDictionary *doc in bundle.infoDictionary[@"CFBundleDocumentTypes"]) {
            for (NSString *ext in doc[@"CFBundleTypeExtensions"]) {
                UTType *type = [UTType typeWithFilenameExtension:ext];
                if (!type) continue;
                NSURL *app = [ws URLForApplicationToOpenContentType:type];
                NSString *identifier = app ? [NSBundle bundleWithURL:app].bundleIdentifier : nil;
                BOOL ours = [app isEqual:bundle.bundleURL] || [identifier isEqual:bundle.bundleIdentifier];
                [items addObject:@{@"ext":ext, @"kind":doc[@"CFBundleTypeName"], @"uti":type.identifier,
                    @"current":app.path ?: @"", @"ours":(ours ? @YES : @NO)}];
            }
        }
        return jsonCopy(items);
    }
    return NULL;
}

void desktop_types_free(char *ptr) { free(ptr); }

// Called on a worker so macOS can present its confirmation on the main thread.
bool desktop_default(const char *uti, const char *before, const char *restore) {
    if (@available(macOS 12, *)) {
        @autoreleasepool {
            UTType *type = [UTType typeWithIdentifier:@(uti)];
            if (!type) return false;
            NSWorkspace *ws = NSWorkspace.sharedWorkspace;
            NSString *current = [ws URLForApplicationToOpenContentType:type].path ?: @"";
            if (![current isEqual:@(before)]) return false;
            NSURL *target = NSBundle.mainBundle.bundleURL;
            if (restore) {
                target = nil;
                for (NSURL *app in [ws URLsForApplicationsToOpenContentType:type]) {
                    if ([app.path isEqual:@(restore)]) { target = app; break; }
                }
                if (!target) return false;
            }
            dispatch_semaphore_t done = dispatch_semaphore_create(0);
            __block BOOL ok = NO;
            [ws setDefaultApplicationAtURL:target toOpenContentType:type completionHandler:^(NSError *error) {
                ok = !error;
                dispatch_semaphore_signal(done);
            }];
            dispatch_semaphore_wait(done, DISPATCH_TIME_FOREVER);
            return ok;
        }
    }
    return false;
}

@interface TypeSelection : NSObject
@property(nonatomic,strong) NSMutableArray<NSButton *> *checks;
@end
@implementation TypeSelection
- (void)selectGroup:(NSButton *)sender {
    for (NSButton *check in self.checks)
        if (sender.tag != 2 || check.tag == 2) check.state = sender.tag != 0;
}
@end

static NSTextField *label(NSView *parent, NSString *text, NSRect frame) {
    NSTextField *field = [NSTextField labelWithString:text];
    field.frame = frame;
    [parent addSubview:field];
    return field;
}

char *desktop_type_panel(const char *input) {
    NSDictionary *data = [NSJSONSerialization JSONObjectWithData:[NSData dataWithBytes:input length:strlen(input)] options:0 error:nil];
    NSAlert *alert = [NSAlert new];
    alert.messageText = @"File Types";
    alert.informativeText = @"Check types to open them with YarixAmp. Uncheck to restore the previous app. macOS may ask for confirmation.";
    [alert addButtonWithTitle:@"Apply"];
    [alert addButtonWithTitle:@"Cancel"];
    NSView *view = [[NSView alloc] initWithFrame:NSMakeRect(0,0,490,428)];
    NSScrollView *list = [[NSScrollView alloc] initWithFrame:NSMakeRect(0,193,490,235)];
    list.hasVerticalScroller = YES;
    list.borderType = NSBezelBorder;
    NSView *rows = [[NSView alloc] initWithFrame:NSMakeRect(0,0,465,26*[data[@"rows"] count])];
    TypeSelection *selection = [TypeSelection new];
    selection.checks = [NSMutableArray array];
    CGFloat y = rows.frame.size.height;
    for (NSDictionary *row in data[@"rows"]) {
        y -= 26;
        NSButton *check = [NSButton checkboxWithTitle:row[@"label"] target:nil action:nil];
        check.frame = NSMakeRect(7,y,450,26);
        check.state = [row[@"ours"] boolValue];
        check.tag = [row[@"audio"] boolValue] ? 2 : 0;
        [rows addSubview:check];
        [selection.checks addObject:check];
    }
    list.documentView = rows;
    [view addSubview:list];
    [rows scrollPoint:NSMakePoint(0,rows.frame.size.height)];
    NSArray *groups = @[@"None", @"All", @"All audio"];
    for (NSInteger i=0; i<3; i++) {
        NSButton *b = [NSButton buttonWithTitle:groups[i] target:selection action:@selector(selectGroup:)];
        b.frame = NSMakeRect(490-105*(i+1),158,105,30);
        b.tag = i;
        [view addSubview:b];
    }
    NSButton *enqueue = [NSButton checkboxWithTitle:@"Enqueue Finder files when the playlist has tracks" target:nil action:nil];
    enqueue.frame = NSMakeRect(0,132,490,24);
    enqueue.state = [data[@"enqueue"] boolValue];
    [view addSubview:enqueue];
    NSButton *maintain = [NSButton checkboxWithTitle:@"Reapply selected defaults at launch" target:nil action:nil];
    maintain.frame = NSMakeRect(0,106,490,24);
    maintain.enabled = ![data[@"portable"] boolValue];
    maintain.state = [data[@"maintain"] boolValue];
    [view addSubview:maintain];
    NSMutableArray *pickers = [NSMutableArray array];
    for (NSInteger i=0; i<2; i++) {
        NSString *name = i ? @"Playlist icon" : @"Audio icon";
        label(view,name,NSMakeRect(i*245,76,200,22));
        NSPopUpButton *picker = [[NSPopUpButton alloc] initWithFrame:NSMakeRect(i*245,33,225,40) pullsDown:NO];
        picker.accessibilityLabel = name;
        for (NSNumber *number in data[@"choices"]) {
            NSString *prefix = number.integerValue >= 201 ? @"yarix" : @"winamp";
            NSString *title = [NSString stringWithFormat:@"%@-icon-%@",prefix,number];
            NSURL *url = [NSBundle.mainBundle URLForResource:title withExtension:@"icns" subdirectory:@"DocumentIconChoices"];
            [picker addItemWithTitle:number.integerValue == 201 ? @"Afterglow Audio" :
                number.integerValue == 202 ? @"Afterglow Playlist" : [NSString stringWithFormat:@"Classic %@", number]];
            picker.lastItem.image = [[NSImage alloc] initWithContentsOfURL:url];
            picker.lastItem.image.size = NSMakeSize(24,24);
            picker.lastItem.tag = number.integerValue;
        }
        [picker selectItemWithTag:[data[@"icons"][i] integerValue]];
        picker.enabled = [data[@"editable"] boolValue];
        [view addSubview:picker];
        [pickers addObject:picker];
    }
    label(view, [data[@"editable"] boolValue] ? @"Changing icons rebuilds and locally signs this copy of the app." :
        @"Icon changes require a locally signed, writable app.",NSMakeRect(0,3,490,25));
    alert.accessoryView = view;
    if ([alert runModal] != NSAlertFirstButtonReturn) return NULL;
    return jsonCopy(@{@"selected":[selection.checks valueForKey:@"state"], @"enqueue":(enqueue.state ? @YES : @NO),
        @"maintain":(maintain.state ? @YES : @NO), @"icons":[pickers valueForKey:@"selectedTag"]});
}
