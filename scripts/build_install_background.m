#import <Cocoa/Cocoa.h>
static NSColor *color(int rgb) {
    return [NSColor colorWithSRGBRed:(rgb >> 16) / 255.
                               green:((rgb >> 8) & 255) / 255.
                                blue:(rgb & 255) / 255.
                               alpha:1];
}
static void line(double x, double y, double a, double b, NSColor *c, CGFloat w) {
    [c setStroke];
    NSBezierPath *p = [NSBezierPath bezierPath];
    [p moveToPoint:NSMakePoint(x, y)];
    [p lineToPoint:NSMakePoint(a, b)];
    p.lineWidth = w;
    [p stroke];
}
static void label(NSString *s, double y, NSFont *f, NSColor *c, CGFloat space) {
    NSDictionary *d = @{
        NSFontAttributeName : f,
        NSForegroundColorAttributeName : c,
        NSKernAttributeName : @(space)
    };
    [s drawAtPoint:NSMakePoint(round((660 - [s sizeWithAttributes:d].width) / 2), y)
        withAttributes:d];
}
int main() {
    @autoreleasepool {
        for (int scale = 1; scale <= 2; scale++) {
            NSBitmapImageRep *r =
                [[NSBitmapImageRep alloc] initWithBitmapDataPlanes:NULL
                                                        pixelsWide:660 * scale
                                                        pixelsHigh:400 * scale
                                                     bitsPerSample:8
                                                   samplesPerPixel:4
                                                          hasAlpha:YES
                                                          isPlanar:NO
                                                    colorSpaceName:NSCalibratedRGBColorSpace
                                                       bytesPerRow:0
                                                      bitsPerPixel:0];
            [NSGraphicsContext
                setCurrentContext:[NSGraphicsContext graphicsContextWithBitmapImageRep:r]];
            CGContextScaleCTM(NSGraphicsContext.currentContext.CGContext, scale, scale);
            NSColor *cyan = color(0x30eaff), *pink = color(0xff388c), *gold = color(0xffae31);
            [[NSGradient.alloc initWithStartingColor:color(0x100b22) endingColor:color(0x080d1a)]
                drawInRect:NSMakeRect(0, 0, 660, 400)
                     angle:90];
            for (int j = 0; j < 2; j++) {
                NSColor *c = j ? pink : cyan;
                [[NSGradient.alloc initWithStartingColor:[c colorWithAlphaComponent:0.24]
                                             endingColor:[c colorWithAlphaComponent:0]]
                    drawFromCenter:NSMakePoint(j ? 516 : 144, 207)
                            radius:0
                          toCenter:NSMakePoint(j ? 516 : 144, 207)
                            radius:186
                           options:0];
                for (int i = 0; i < 28; i++) {
                    double x = j ? 465 + 6 * i : 195 - 6 * i,
                           h = (5 + 24 * pow(sin(i * 0.47), 2) + 15 * pow(cos(i * 1.81), 2)) *
                               (1 - i / 34.);
                    line(x, 337 - h / 2, x, 337 + h / 2, [c colorWithAlphaComponent:1 - i / 28.],
                         3);
                }
            }
            for (int i = 0; i <= 660; i += 22)
                line(330 + (i - 330) * 0.37, 84, i - 330 + (i - 330) * 0.35 + 330, 0,
                     [color(0x6356aa) colorWithAlphaComponent:0.24], 0.8);
            for (int i = 0; i < 11; i++)
                line(0, 84 - i * i, 660, 84 - i * i, [color(0x6356aa) colorWithAlphaComponent:0.24],
                     0.8);
            for (int i = 0; i < 4; i++) {
                NSBezierPath *p = [NSBezierPath bezierPath];
                [p moveToPoint:NSMakePoint(276 + 27 * i, 233)];
                [p lineToPoint:NSMakePoint(297 + 27 * i, 208)];
                [p lineToPoint:NSMakePoint(276 + 27 * i, 183)];
                p.lineWidth = 9;
                NSColor *c = (@[ cyan, color(0x9479ff), pink, gold ])[i];
                [NSGraphicsContext saveGraphicsState];
                NSShadow *sh = [NSShadow new];
                sh.shadowOffset = NSZeroSize;
                sh.shadowBlurRadius = 14;
                sh.shadowColor = c;
                [sh set];
                [c setStroke];
                [p stroke];
                [NSGraphicsContext restoreGraphicsState];
            }
            label(@"YarixAmp", 313, [NSFont systemFontOfSize:39 weight:NSFontWeightHeavy],
                  color(0xf4f7ff), -1.1);
            label(@"Drag YarixAmp to Applications", 275,
                  [NSFont systemFontOfSize:20 weight:NSFontWeightSemibold], color(0xf1f6ff), 0);
            // Finder paints the actual file names in black over a custom background.
            for (int i = 0; i < 2; i++) {
                CGFloat center = i ? 516 : 144;
                NSBezierPath *plate =
                    [NSBezierPath bezierPathWithRoundedRect:NSMakeRect(center - 99, 114, 198, 36)
                                                    xRadius:12
                                                    yRadius:12];
                [color(i ? 0xffe1f3 : 0xd0f8ff) setFill];
                [plate fill];
                [(i ? pink : cyan) setStroke];
                plate.lineWidth = 1.5;
                [plate stroke];
            }

            for (int x = 0; x < 660; x++)
                line(x, 398, x, 400,
                     x < 330 ? [cyan blendedColorWithFraction:x / 330. ofColor:pink]
                             : [pink blendedColorWithFraction:(x - 330) / 330. ofColor:gold],
                     1);
            [[r representationUsingType:NSBitmapImageFileTypePNG
                             properties:@{}] writeToFile:scale == 1 ? @"assets/macos/Install.png"
                                                                    : @"assets/macos/Install@2x.png"
                                              atomically:YES];
            [NSGraphicsContext setCurrentContext:nil];
        }
    }
}
