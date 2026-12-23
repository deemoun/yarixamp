// Mounted volumes and AppKit controls. Rust owns disc parsing and extraction.
#import "theme.h"
#import <sys/mount.h>
#import <CommonCrypto/CommonDigest.h>

extern void desktop_cd_mount(const char *);
extern void desktop_cd_result(const char *, void *);

static void reply(id value, void *context) {
    if (!value || ![NSJSONSerialization isValidJSONObject:value]) return;
    NSData *data = [NSJSONSerialization dataWithJSONObject:value options:0 error:nil];
    if (data.length <= 1048576)
        desktop_cd_result([[NSString alloc] initWithData:data encoding:NSUTF8StringEncoding].UTF8String, context);
}

void cd_parse(const void *bytes, size_t len, void *context) {
    @autoreleasepool {
        NSData *data = [NSData dataWithBytes:bytes length:len];
        NSDictionary *plist = [NSPropertyListSerialization propertyListWithData:data options:0 format:nil error:nil];
        // cddafs also includes binary "Format 0x02 TOC Data", which JSON cannot represent.
        if ([plist isKindOfClass:NSDictionary.class] && [plist[@"Sessions"] isKindOfClass:NSArray.class])
            reply(@{@"Sessions":plist[@"Sessions"]}, context);
    }
}

void cd_id(const char *toc, char *result) {
    unsigned char digest[CC_SHA1_DIGEST_LENGTH];
    CC_SHA1(toc, (CC_LONG)strlen(toc), digest);
    NSString *s = [[NSData dataWithBytes:digest length:sizeof digest] base64EncodedStringWithOptions:0];
    strcpy(result, s.UTF8String);
}

static BOOL localDisc(NSURL *url) {
    struct statfs info;
    return url.isFileURL && statfs(url.fileSystemRepresentation, &info) == 0 &&
        !strcmp(info.f_fstypename, "cddafs");
}

void cd_watch(bool enabled) {
    static id observer;
    NSNotificationCenter *center = NSWorkspace.sharedWorkspace.notificationCenter;
    if (observer) [center removeObserver:observer];
    observer = nil;
    if (enabled) observer = [center addObserverForName:NSWorkspaceDidMountNotification object:nil
        queue:NSOperationQueue.mainQueue usingBlock:^(NSNotification *note) {
            NSURL *url = note.userInfo[NSWorkspaceVolumeURLKey];
            if (localDisc(url)) desktop_cd_mount(url.fileSystemRepresentation);
        }];
}

void cd_choose(void *context) {
    NSMutableArray *paths = [NSMutableArray array];
    struct statfs *mounts;
    int count = getmntinfo_r_np(&mounts, MNT_NOWAIT);
    for (int i=0; i<count; i++) {
        if (!strcmp(mounts[i].f_fstypename, "cddafs")) {
            NSString *path = [NSString stringWithUTF8String:mounts[i].f_mntonname];
            if (path) [paths addObject:path];
        }
    }
    if (count>0) free(mounts);
    if (!paths.count) {
        NSAlert *alert = [NSAlert new];
        alert.messageText = @"No audio CD mounted";
        alert.informativeText = @"Insert an audio CD and wait for it to appear in Finder.";
        desktop_modal(alert);
        return;
    }
    NSInteger index = 0;
    if (paths.count > 1) {
        NSAlert *alert = [NSAlert new];
        alert.messageText = @"Choose an audio CD";
        NSPopUpButton *menu = [[NSPopUpButton alloc] initWithFrame:NSMakeRect(0,0,320,28)];
        [menu addItemsWithTitles:paths];
        alert.accessoryView = menu;
        [alert addButtonWithTitle:@"Open"];
        [alert addButtonWithTitle:@"Cancel"];
        if (desktop_modal(alert) != NSAlertFirstButtonReturn) return;
        index = menu.indexOfSelectedItem;
    }
    reply(@[paths[index]],context);
}

bool cd_eject(const char *path) {
    NSURL *url = [NSURL fileURLWithPath:[NSString stringWithUTF8String:path]];
    return localDisc(url) && [NSWorkspace.sharedWorkspace unmountAndEjectDeviceAtURL:url error:nil];
}

void cd_tracks(const char *title, const char *lines, void *context) {
    NSAlert *alert = [NSAlert new];
    alert.messageText = [NSString stringWithUTF8String:title];
    alert.informativeText = @"Choose tracks to play, enqueue or rip. Look Up sends the disc ID and track offsets to MusicBrainz.";
    NSArray *names = [[NSString stringWithUTF8String:lines] componentsSeparatedByString:@"\n"];
    NSScrollView *scroll = [[NSScrollView alloc] initWithFrame:NSMakeRect(0,0,420,MIN(300,26*names.count))];
    scroll.hasVerticalScroller = YES;
    NSView *view = [[NSView alloc] initWithFrame:NSMakeRect(0,0,400,26*names.count)];
    for (NSUInteger i=0; i<names.count; i++) {
        NSButton *button = [NSButton checkboxWithTitle:names[i] target:nil action:nil];
        button.frame = NSMakeRect(0,26*(names.count-i-1),398,25);
        button.state = NSControlStateValueOn;
        button.tag = i;
        [view addSubview:button];
    }
    scroll.documentView = view;
    [view scrollPoint:NSMakePoint(0,NSHeight(view.frame))];
    alert.accessoryView = scroll;
    for (NSString *name in @[@"Play", @"Enqueue", @"Rip…", @"Look Up", @"Eject", @"Cancel"])
        [alert addButtonWithTitle:name];
    NSInteger action = desktop_modal(alert)-NSAlertFirstButtonReturn;
    if (action<0 || action>=5) return;
    NSMutableArray *indices = [NSMutableArray arrayWithObject:@(action)];
    for (NSButton *button in view.subviews)
        if (button.state == NSControlStateValueOn) [indices addObject:@(button.tag)];
    reply(indices,context);
}
