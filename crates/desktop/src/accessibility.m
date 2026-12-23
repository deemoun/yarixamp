// The skinned windows have no NSControls. Keep virtual children alive across repaints.
#import <AppKit/AppKit.h>
#import <objc/runtime.h>
extern void desktop_action(const char *, double);

@interface YarixControl : NSAccessibilityElement
@property(nonatomic, weak) NSView *host;
@property(nonatomic, copy) NSString *command;
@property(nonatomic) NSRect logical;
@property(nonatomic) NSSize canvas;
@property(nonatomic) double step;
@end

@implementation YarixControl
- (NSRect)accessibilityFrame {
    NSView *v = self.host;
    if (!v.window) return NSZeroRect;
    CGFloat sx = v.bounds.size.width / self.canvas.width;
    CGFloat sy = v.bounds.size.height / self.canvas.height;
    NSRect r = self.logical;
    if (!v.isFlipped) r.origin.y = self.canvas.height - NSMaxY(r);
    NSRect frame = NSMakeRect(r.origin.x*sx, r.origin.y*sy, r.size.width*sx, r.size.height*sy);
    return [v.window convertRectToScreen:[v convertRect:frame toView:nil]];
}
- (BOOL)isAccessibilitySelectorAllowed:(SEL)sel {
    if (sel == @selector(accessibilityPerformPress)) return self.command.length && !self.step;
    if (sel == @selector(accessibilityPerformIncrement) || sel == @selector(accessibilityPerformDecrement)
        || sel == @selector(setAccessibilityValue:)) return self.step != 0;
    return [super isAccessibilitySelectorAllowed:sel];
}
- (BOOL)accessibilityPerformPress {
    if (!self.host.window || !self.command.length || self.step) return NO;
    desktop_action(self.command.UTF8String, 0);
    return YES;
}
- (void)setAccessibilityValue:(id)value {
    if (!self.step || !self.host.window || ![value isKindOfClass:NSNumber.class]) return;
    double v = [value doubleValue];
    if (isfinite(v)) desktop_action(self.command.UTF8String, MAX([self.accessibilityMinValue doubleValue], MIN([self.accessibilityMaxValue doubleValue],v)));
}
- (BOOL)accessibilityPerformIncrement {
    self.accessibilityValue = @([self.accessibilityValue doubleValue] + self.step);
    return self.step != 0;
}
- (BOOL)accessibilityPerformDecrement {
    self.accessibilityValue = @([self.accessibilityValue doubleValue] - self.step);
    return self.step != 0;
}
- (void)update:(NSDictionary *)control {
    NSArray *range = control[@"range"];
    if (control[@"checked"]) {
        self.accessibilityRole = NSAccessibilityCheckBoxRole;
        self.accessibilityLabel = control[@"label"];
        [super setAccessibilityValue:control[@"checked"]];
        return;
    }
    self.accessibilityRole = self.step ? NSAccessibilitySliderRole :
        (self.command.length ? NSAccessibilityButtonRole : NSAccessibilityStaticTextRole);
    self.accessibilityLabel = control[@"label"];
    if (self.step) {
        self.accessibilityMinValue = range[1];
        self.accessibilityMaxValue = range[2];
        [super setAccessibilityValue:range[0]];
        self.accessibilityValueDescription = control[@"description"];
    }
}
@end

static char treeKey;
void desktop_access(void *ptr, const char *json) {
    NSView *view = (__bridge NSView *)ptr;
    NSDictionary *input = [NSJSONSerialization JSONObjectWithData:[NSData dataWithBytes:json length:strlen(json)] options:0 error:nil];
    NSArray *old = objc_getAssociatedObject(view,&treeKey);
    NSMutableArray *children = [NSMutableArray array];
    if (!old) {
        view.accessibilityElement = YES;
        view.accessibilityRole = NSAccessibilityGroupRole;
        view.accessibilityLabel = view.window.title;
    }
    for (NSDictionary *item in input[@"controls"]) {
        NSUInteger i = children.count;
        YarixControl *child = i < old.count ? old[i] : nil;
        if (![child.command isEqual:item[@"action"]]) child = [YarixControl new];
        child.host = view;
        child.accessibilityParent = view;
        child.command = item[@"action"];
        child.step = [item[@"range"][3] doubleValue];
        child.canvas = NSMakeSize([input[@"width"] doubleValue],[input[@"height"] doubleValue]);
        NSArray *r = item[@"rect"];
        child.logical = NSMakeRect([r[0] doubleValue],[r[1] doubleValue],[r[2] doubleValue],[r[3] doubleValue]);
        id previous = child.accessibilityValue;
        NSString *label = child.accessibilityLabel;
        [child update:item];
        if (previous && ![previous isEqual:child.accessibilityValue])
            NSAccessibilityPostNotification(child,NSAccessibilityValueChangedNotification);
        if (label && ![label isEqual:child.accessibilityLabel])
            NSAccessibilityPostNotification(child,NSAccessibilityTitleChangedNotification);
        [children addObject:child];
    }
    if (![old isEqualToArray:children]) {
        for (YarixControl *child in old) if (![children containsObject:child]) child.host = nil;
        objc_setAssociatedObject(view,&treeKey,children,OBJC_ASSOCIATION_RETAIN_NONATOMIC);
        view.accessibilityChildren = children;
        NSAccessibilityPostNotification(view,NSAccessibilityLayoutChangedNotification);
    }
}

bool desktop_access_check(void *ptr) {
    NSView *view = (__bridge NSView *)ptr;
    if (!view.accessibilityChildren.count) return false;
    for (YarixControl *child in view.accessibilityChildren) {
        if (!child.accessibilityLabel.length || NSIsEmptyRect(child.accessibilityFrame)) return false;
        if (child.step && !child.accessibilityValue) return false;
    }
    return true;
}
