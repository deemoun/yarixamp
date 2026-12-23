// AppKit adapter for the validated Rust sprite layout.
#import <ImageIO/ImageIO.h>
static NSColor *ink(NSString *hex) {
    unsigned n=0;
    if(hex.length!=7 || ![[NSScanner scannerWithString:[hex substringFromIndex:1]] scanHexInt:&n])return NSColor.whiteColor;
    return [NSColor colorWithRed:((n>>16)&255)/255. green:((n>>8)&255)/255. blue:(n&255)/255. alpha:1];
}
static NSRect box(NSArray *r,NSSize size) {
    if(r.count==4)size=NSMakeSize([r[2] doubleValue],[r[3] doubleValue]);
    return NSMakeRect([r[0] doubleValue],[r[1] doubleValue],size.width,size.height);
}
static NSImage *cover(NSString *text){
    if(!text.length)return nil;
    NSData *data=[[NSData alloc] initWithBase64EncodedString:text options:0];
    if(!data || data.length>262144)return nil;
    CGImageSourceRef source=CGImageSourceCreateWithData((__bridge CFDataRef)data,NULL);
    if(!source)return nil;
    NSDictionary *info=CFBridgingRelease(CGImageSourceCopyPropertiesAtIndex(source,0,NULL));
    NSString *type=(__bridge NSString *)CGImageSourceGetType(source);
    NSImage *image=nil;
    if(([type isEqual:@"public.png"]||[type isEqual:@"public.jpeg"]) &&
       [info[(id)kCGImagePropertyPixelWidth] unsignedIntegerValue]<=512 &&
       [info[(id)kCGImagePropertyPixelHeight] unsignedIntegerValue]<=512){
        CGImageRef frame=CGImageSourceCreateImageAtIndex(source,0,NULL);
        if(frame){image=[[NSImage alloc] initWithCGImage:frame size:NSZeroSize];CGImageRelease(frame);}
    }
    CFRelease(source);
    return image;
}
@interface PluginSlider : NSSlider
@end
@implementation PluginSlider
- (void)drawRect:(NSRect)dirty {}
- (void)scrollWheel:(NSEvent *)event {
    if(!self.enabled||!event.scrollingDeltaY)return;
    self.doubleValue+=event.scrollingDeltaY>0?1:-1;
    [self sendAction:self.action to:self.target];
}
@end

@interface PluginArt:NSView
@property NSImage *sheet;
@property NSArray *controls;
@property NSArray *background,*inactive;
@property BOOL playerTitle;
@property CGFloat scale;
- (void)refresh:(NSDictionary *)data;
@end
@implementation PluginArt
- (BOOL)isFlipped{return YES;}
- (BOOL)mouseDownCanMoveWindow{return YES;}
- (void)refresh:(NSDictionary *)data {
    NSArray *size=data[@"size"],*bounds=data[@"bounds"];
    if(!self.sheet){
        self.sheet=[[NSImage alloc] initWithContentsOfFile:data[@"path"]];
        self.sheet.size=NSMakeSize([bounds[0] doubleValue],[bounds[1] doubleValue]);
    }
    self.playerTitle=[data[@"playerTitle"] boolValue];
    self.scale=MAX(1,MIN(4,[data[@"scale"] integerValue]));
    NSSize logical=NSMakeSize([size[0] doubleValue],[size[1] doubleValue]);
    [self.window setContentSize:NSMakeSize(logical.width*self.scale,logical.height*self.scale)];
    self.bounds=NSMakeRect(0,0,logical.width,logical.height);
    self.controls=data[@"controls"];
    self.background=data[@"background"];self.inactive=data[@"titleInactive"];
    for(NSView *old in self.subviews.copy){
        if(old.tag>=0 && old.tag<(NSInteger)self.controls.count)continue;
        [old removeFromSuperview];
    }
    for(NSControl *old in self.subviews.copy)old.hidden=YES;
    NSInteger i=-1;
    for(NSDictionary *c in self.controls){
        i++;
        if(c[@"visible"]&&![c[@"visible"] boolValue])continue;
        NSString *kind=c[@"type"];
        if([kind isEqual:@"bar"]||[kind isEqual:@"image"]||[kind isEqual:@"text"])continue;
        NSRect r=box(c[@"rect"],NSZeroSize);
        NSControl *control=nil;
        for(NSControl *old in self.subviews)if(old.tag==i){control=old;break;}
        if([kind isEqual:@"slider"]){
            PluginSlider *slider=(PluginSlider *)control ?: [[PluginSlider alloc] initWithFrame:r];
            slider.minValue=[c[@"min"] doubleValue];slider.maxValue=[c[@"max"] doubleValue];
            slider.vertical=r.size.height>r.size.width;
            slider.doubleValue=[c[@"current"] doubleValue];
            slider.continuous=YES;
            control=slider;
        }else if(!control){
            NSButton *button=[NSButton buttonWithTitle:@"" target:nil action:nil];
            button.bordered=NO;button.transparent=YES;
            control=button;
        }
        control.hidden=NO;
        control.frame=r;control.tag=i;
        control.target=self;control.action=@selector(hit:);
        control.enabled=!c[@"enabled"]||[c[@"enabled"] boolValue];
        control.toolTip=c[@"tip"] ?: c[@"title"];
        control.accessibilityLabel=[kind isEqual:@"choice"] ? c[@"value"] : (c[@"title"] ?: c[@"id"] ?: kind);
        if(!control.superview)[self addSubview:control];
    }
    self.needsDisplay=YES;
}
- (void)hit:(NSControl *)control{
    NSDictionary *c=self.controls[control.tag];
    PluginLines *panel=(PluginLines *)self.window;
    NSString *kind=c[@"type"];
    if([kind isEqual:@"close"]){[panel close];return;}
    if([kind isEqual:@"button"]){[panel sendEventData:@{@"event":@"skin_click",@"id":c[@"id"]}];return;}
    id value=[kind isEqual:@"toggle"] ? @(![c[@"current"] boolValue]) :
        [kind isEqual:@"choice"] ? c[@"value"] : @(lround(control.doubleValue));
    [panel sendEventData:@{@"event":@"skin_setting",@"key":c[@"setting"],@"value":value}];
}
- (void)sprite:(NSArray *)xy rect:(NSRect)dest{
    if(!xy)return;
    NSRect src=box(xy,dest.size);
    src.origin.y=self.sheet.size.height-NSMaxY(src);
    [self.sheet drawInRect:dest fromRect:src operation:NSCompositingOperationSourceOver fraction:1 respectFlipped:YES hints:nil];
}
- (void)drawRect:(NSRect)dirty {
    NSGraphicsContext.currentContext.imageInterpolation=NSImageInterpolationNone;
    [self sprite:self.background rect:self.bounds];
    if(self.playerTitle){
        desktop_plugin_title(self.window.title,self.window.keyWindow);
    }else if(self.inactive&&!self.window.keyWindow){
        NSRect title=box(self.inactive,NSZeroSize);
        title.origin=NSZeroPoint;
        [self sprite:self.inactive rect:title];
    }
    for(NSDictionary *c in self.controls){
        if(c[@"visible"]&&![c[@"visible"] boolValue])continue;
        NSRect r=box(c[@"rect"],NSZeroSize);
        NSString *kind=c[@"type"];
        if([kind isEqual:@"text"]){
            NSMutableParagraphStyle *style=[NSMutableParagraphStyle new];
            style.lineBreakMode=NSLineBreakByTruncatingTail;
            style.alignment=[c[@"align"] isEqual:@"center"]? NSTextAlignmentCenter:[c[@"align"] isEqual:@"right"]?NSTextAlignmentRight:NSTextAlignmentLeft;
            CGFloat size=MAX(4,MIN(40,[c[@"size"] doubleValue]?:10));
            NSFont *font=[NSFont systemFontOfSize:size weight:[c[@"bold"] boolValue]?NSFontWeightBold:NSFontWeightRegular];
            [c[@"text"] drawInRect:r withAttributes:@{NSFontAttributeName:font,NSForegroundColorAttributeName:ink(c[@"color"]),NSParagraphStyleAttributeName:style}];
        }else if([kind isEqual:@"image"]){
            [cover(c[@"image"]) drawInRect:r fromRect:NSZeroRect operation:NSCompositingOperationSourceOver fraction:1 respectFlipped:YES hints:nil];
        }else if([kind isEqual:@"slider"]||[kind isEqual:@"bar"]){
            BOOL slider=[kind isEqual:@"slider"],vertical=r.size.height>r.size.width;
            CGFloat low=slider?[c[@"min"] doubleValue]:0;
            CGFloat t=slider?([c[@"current"] doubleValue]-low)/MAX(1,[c[@"max"] doubleValue]-low):[c[@"value"] doubleValue];
            t=MIN(1,MAX(0,t));
            [self sprite:c[@"track"] rect:r];
            [NSGraphicsContext saveGraphicsState];
            NSRect clip=r;
            if(vertical){clip.origin.y+=clip.size.height*(1-t);clip.size.height*=t;}else clip.size.width*=t;
            NSRectClip(clip);
            [self sprite:c[@"fill"] rect:r];
            [NSGraphicsContext restoreGraphicsState];
            if(slider){
                NSSize thumb=box(c[@"thumb"],NSZeroSize).size;
                r.origin.x+=round((r.size.width-thumb.width)*(vertical?.5:t));
                r.origin.y+=round((r.size.height-thumb.height)*(vertical?1-t:.5));
                r.size=thumb;
                [self sprite:c[@"thumb"] rect:r];
            }
        }else if(c[@"enabled"]&&![c[@"enabled"] boolValue]&&c[@"disabled"]){
            [self sprite:c[@"disabled"] rect:r];
        }else if(([kind isEqual:@"toggle"]&&[c[@"current"] boolValue])||
                 ([kind isEqual:@"choice"]&&[c[@"current"] isEqual:c[@"value"]])){
            [self sprite:c[@"on"] rect:r];
        }
    }
}
@end
