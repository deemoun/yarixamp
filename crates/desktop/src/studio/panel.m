// Native controls only. Rust resolves every selection against the live AVS tree.
#import "../theme.h"
extern void desktop_action(const char *, double);

static id decode(const char *data) {
    return [NSJSONSerialization JSONObjectWithData:[NSData dataWithBytes:data length:strlen(data)] options:0 error:nil];
}
static void command(NSString *action, NSUInteger index, NSString *value) {
    NSData *data=[NSJSONSerialization dataWithJSONObject:@[action,@(index),value] options:0 error:nil];
    NSString *json=[[NSString alloc] initWithData:data encoding:NSUTF8StringEncoding];
    desktop_action([@"studio-edit:" stringByAppendingString:json].UTF8String,0);
}
@interface AVSPanel : NSPanel
@property NSPopUpButton *tree,*effects,*destination,*fields,*choices;
@property NSButton *flag,*apply,*trim;
@property NSScrollView *scroll;
@property NSTextView *value;
@property NSTextField *hint;
@property NSArray *params;
@end
static AVSPanel *editor;
bool studio_editor_key(void) { return editor.keyWindow; }
@implementation AVSPanel
- (NSPopUpButton *)popup:(NSString *)label y:(int)y width:(int)w {
    NSPopUpButton *p=[[YarixPopup alloc] initWithFrame:NSMakeRect(12,y,w,26) pullsDown:NO];
    p.accessibilityLabel=label;
    [self.contentView addSubview:p];
    return p;
}
- (NSButton *)button:(NSString *)title action:(NSString *)key x:(int)x y:(int)y width:(int)width {
    NSButton *b=[YarixButton buttonWithTitle:title target:self action:@selector(sendEdit:)];
    b.frame=NSMakeRect(x,y,width,28);
    b.identifier=key;
    [self.contentView addSubview:b];
    return b;
}
- (instancetype)init {
    self=[super initWithContentRect:NSMakeRect(0,0,504,478) styleMask:NSWindowStyleMaskTitled|NSWindowStyleMaskClosable backing:NSBackingStoreBuffered defer:NO];
    if (!self) return nil;
    self.title=@"AVS Editor";
    self.releasedWhenClosed=NO;
    self.floatingPanel=YES;
    [self center];
    _tree=[self popup:@"Component tree" y:440 width:480];
    _tree.target=self; _tree.action=@selector(selectNode:);
    [self button:@"New" action:@"new" x:12 y:406 width:64];
    [self button:@"On / Off" action:@"enable" x:76 y:406 width:86];
    [self button:@"Duplicate" action:@"duplicate" x:162 y:406 width:99];
    [self button:@"Delete" action:@"delete" x:261 y:406 width:80];
    [self button:@"Save As…" action:@"save" x:386 y:406 width:106];
    _effects=[self popup:@"Effect library" y:370 width:352];
    [self button:@"Add effect" action:@"add" x:365 y:368 width:127];
    _destination=[self popup:@"Destination component" y:336 width:278];
    [self button:@"Before" action:@"move" x:295 y:334 width:96].toolTip=@"Move before an effect";
    [self button:@"Inside" action:@"inside" x:393 y:334 width:99];
    _fields=[self popup:@"Parameters" y:283 width:480];
    _fields.target=self; _fields.action=@selector(fieldChanged:);
    _hint=[NSTextField wrappingLabelWithString:@""];
    _hint.frame=NSMakeRect(16,220,470,54);
    [self.contentView addSubview:_hint];
    _choices=[self popup:@"Value" y:182 width:480];
    _flag=[YarixCheck checkboxWithTitle:@"Enabled" target:nil action:nil];
    _flag.frame=NSMakeRect(16,182,460,26);
    [self.contentView addSubview:_flag];
    _scroll=[[NSScrollView alloc] initWithFrame:NSMakeRect(15,56,474,154)];
    _value=[[NSTextView alloc] initWithFrame:_scroll.bounds];
    _value.richText=NO;
    _value.automaticQuoteSubstitutionEnabled=NO;
    _value.automaticDashSubstitutionEnabled=NO;
    _value.automaticSpellingCorrectionEnabled=NO;
    _value.font=[NSFont monospacedSystemFontOfSize:12 weight:NSFontWeightRegular];
    _value.accessibilityLabel=@"Parameter value";
    _scroll.hasVerticalScroller=YES;
    _scroll.documentView=_value;
    [self.contentView addSubview:_scroll];
    _apply=[self button:@"Apply" action:@"set" x:350 y:14 width:142];
    _trim=[self button:@"Remove last" action:@"trim" x:208 y:14 width:142];
    return self;
}
- (void)close {
    [super close];
    desktop_action("studio-editor-end",0);
}
- (void)selectNode:(id)sender {command(@"node",_tree.indexOfSelectedItem,@"");}
- (void)fieldChanged:(id)sender {
    NSDictionary *p=_fields.indexOfSelectedItem<0 ? nil : _params[_fields.indexOfSelectedItem];
    int kind=[p[@"kind"] intValue];
    _apply.enabled=p!=nil;
    _flag.hidden=kind!=2;
    _flag.state=[p[@"value"] boolValue];
    _choices.hidden=kind!=7;
    _scroll.hidden=kind<3 || kind==7;
    _value.string=p[@"value"] ?: @"";
    _trim.hidden=!p || kind!=0;
    _apply.title=kind==1 ? @"Run" : kind==0 ? @"Append" : @"Apply";
    _apply.identifier=kind==0 ? @"append" : @"set";
    _hint.stringValue=p ? [NSString stringWithFormat:@"%@   %@",p[@"name"],p[@"hint"]] : @"No parameters";
    [_choices removeAllItems];
    for (NSString *s in p[@"options"]) [_choices.menu addItemWithTitle:s action:nil keyEquivalent:@""];
    if (kind==7 && _choices.numberOfItems) [_choices selectItemAtIndex:MAX(0,MIN(_choices.numberOfItems-1,[p[@"value"] integerValue]))];
}
- (void)sendEdit:(NSButton *)sender {
    NSString *action=sender.identifier;
    NSInteger index=MAX(0,_fields.indexOfSelectedItem);
    if ([action isEqual:@"add"]) index=_effects.indexOfSelectedItem;
    if ([action isEqual:@"move"] || [action isEqual:@"inside"]) index=_destination.indexOfSelectedItem;
    if (index<0) return;
    NSString *value=@"";
    if ([action isEqual:@"set"]) {
        value=!_flag.hidden ? (_flag.state ? @"true":@"false") :
            !_choices.hidden ? @(_choices.indexOfSelectedItem).stringValue : _value.string;
    }
    command(action,index,value);
}
@end

void studio_editor(const char *data) {
    if (!data) { [editor orderOut:nil]; editor=nil; return; }
    NSDictionary *m=decode(data);
    if (!editor) editor=[AVSPanel new];
    NSInteger field=editor.tree.indexOfSelectedItem==[m[@"selected"] integerValue] ? editor.fields.indexOfSelectedItem : 0;
    NSInteger effect=editor.effects.indexOfSelectedItem;
    for (NSPopUpButton *p in @[editor.tree,editor.destination,editor.effects,editor.fields]) [p removeAllItems];
    [editor.tree addItemsWithTitles:m[@"tree"]];
    [editor.destination addItemsWithTitles:m[@"tree"]];
    [editor.tree selectItemAtIndex:[m[@"selected"] integerValue]];
    editor.tree.toolTip=m[@"help"];
    [editor.effects addItemsWithTitles:m[@"effects"]];
    if (effect>=0 && effect<editor.effects.numberOfItems) [editor.effects selectItemAtIndex:effect];
    editor.params=m[@"fields"];
    for (NSDictionary *p in editor.params) [editor.fields.menu addItemWithTitle:p[@"name"] action:nil keyEquivalent:@""];
    if (field>=0 && field<editor.fields.numberOfItems) [editor.fields selectItemAtIndex:field];
    [editor fieldChanged:nil];
    desktop_panel(editor); desktop_track_window(editor, @"avs-editor");
    [editor makeKeyAndOrderFront:nil];
}

char *studio_preferences(const char *data) {
    NSMutableDictionary *m=[decode(data) mutableCopy];
    NSAlert *a=[NSAlert new];
    a.messageText=@"Visualizer Settings";
    NSView *v=[[NSView alloc] initWithFrame:NSMakeRect(0,0,384,386)];
    NSDictionary *labels=@{@"avs_seconds":@"AVS interval (1–3600 s)",@"milk_seconds":@"MilkDrop interval (1–3600 s)",
        @"width":@"GOOM width (240–800 px)",@"height":@"GOOM height (160–600 px)",@"fps":@"GOOM FPS (5–30, 0 for no cap)",
        @"avs_auto":@"Rotate AVS presets",@"milk_auto":@"Rotate MilkDrop presets",@"goom_auto":@"Rotate GOOM effects",
        @"avs_shuffle":@"Shuffle AVS",@"milk_shuffle":@"Shuffle MilkDrop",@"retina":@"Retina resolution",@"dissolve":@"Dissolve AVS",
        @"cube":@"GOOM Cube",@"cinema":@"CinemaScope"};
    int y=352;
    for (NSString *key in @[@"avs_seconds",@"milk_seconds",@"width",@"height",@"fps"]) {
        NSTextField *label=[NSTextField labelWithString:labels[key]];
        label.frame=NSMakeRect(0,y,287,22);
        [v addSubview:label];
        NSTextField *field=[NSTextField textFieldWithString:[m[key] stringValue]];
        field.frame=NSMakeRect(292,y,85,24);
        field.accessibilityLabel=labels[key];
        field.identifier=key;
        [v addSubview:field];
        y-=34;
    }
    int i=0;
    for (NSString *key in @[@"avs_auto",@"avs_shuffle",@"milk_auto",@"milk_shuffle",@"goom_auto",@"cube",@"retina",@"cinema",@"dissolve"]) {
        NSButton *b=[YarixCheck checkboxWithTitle:labels[key] target:nil action:nil];
        b.frame=NSMakeRect(196*(i%2),y-36*(i/2),193,24);
        b.identifier=key; b.state=[m[key] boolValue]; [v addSubview:b]; i++;
    }
    a.accessoryView=v;
    [a addButtonWithTitle:@"Apply"]; [a addButtonWithTitle:@"Cancel"];
    if (desktop_modal(a)!=NSAlertFirstButtonReturn) return NULL;
    for (NSControl *c in v.subviews) {
        if (!c.identifier || !labels[c.identifier]) continue;
        if ([c isKindOfClass:NSButton.class]) m[c.identifier]=@((BOOL)[(NSButton *)c state]);
        else m[c.identifier]=@([c.stringValue rangeOfCharacterFromSet:NSCharacterSet.decimalDigitCharacterSet.invertedSet].location==NSNotFound && c.stringValue.length ? c.integerValue : -1);
    }
    NSData *result=[NSJSONSerialization dataWithJSONObject:m options:0 error:nil];
    return strdup([[NSString alloc] initWithData:result encoding:NSUTF8StringEncoding].UTF8String);
}
NSInteger studio_pick(const char *data) {
    NSArray *names=decode(data);
    NSAlert *a=[NSAlert new];
    a.messageText=@"Choose a preset";
    a.informativeText=@"Type a name or choose from the list. ★ marks a favorite.";
    NSComboBox *box=[[NSComboBox alloc] initWithFrame:NSMakeRect(0,0,450,28)];
    box.completes=YES;
    [box addItemsWithObjectValues:names];
    box.accessibilityLabel=@"Preset";
    a.accessoryView=box;
    a.window.initialFirstResponder=box;
    [a addButtonWithTitle:@"Load"]; [a addButtonWithTitle:@"Cancel"];
    if (desktop_modal(a)!=NSAlertFirstButtonReturn) return -1;
    if (box.indexOfSelectedItem>=0) return box.indexOfSelectedItem;
    for (NSUInteger i=0;i<names.count;i++) if ([names[i] localizedCaseInsensitiveContainsString:box.stringValue]) return i;
    return -2;
}
void studio_folder(const char *path) { [NSWorkspace.sharedWorkspace openURL:[NSURL fileURLWithPath:@(path) isDirectory:YES]]; }
