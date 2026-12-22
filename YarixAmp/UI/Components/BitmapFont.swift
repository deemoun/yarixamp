import YarixAmpCore
import Foundation
import CoreGraphics
import AppKit
import Combine

public struct BitmapFont {
    public static let charWidth: CGFloat = AppConstants.Font.charWidth
    public static let charHeight: CGFloat = AppConstants.Font.charHeight
    
    
    private struct Font: Decodable {
        let cells: [String: [Int]]
        let tall, short: [String: [UInt8]]
    }

    private static let font: Font = {
        guard let data = yarixamp_font().copiedData(),
              let font = try? JSONDecoder().decode(Font.self, from: data) else {
            preconditionFailure("Invalid built-in bitmap font")
        }
        return font
    }()

    private struct TextColorProfile {
        let rowColors: [CGColor]
        let spaceGlyph: CGImage?
        let is5PixelFont: Bool
    }
    
    private static var cachedProfile: TextColorProfile?
    private static var cachedSheetId: ObjectIdentifier?
    
    /// Samples text styling directly from TEXT.BMP of the active skin.
    ///
    /// Authentic Winamp 2.x skins vary wildly: some are green on black, some are white on dark blue,
    /// some are dark brown on tan sepia, and some (like reptal) feature a distinct vertical amber color gradient
    /// across rows 0..4.
    ///
    /// By scanning letters 'H' (row 0, col 7) and 'E' (row 0, col 4), we sample continuous vertical stems
    /// at columns x=0 and x=3 on every scanline alongside the space glyph (row 0, col 30).
    /// This captures the authentic stroke color, vertical gradient, and automatically detects
    /// whether the skin uses a 5px or 6px font height (baseline detection).
    private static func sampleTextColorProfile(from sheet: CGImage, scale: CGFloat) -> TextColorProfile {
        let w = Int(charWidth)
        let h = Int(charHeight)
        let colorSpace = CGColorSpaceCreateDeviceRGB()
        
        func extractBuffer(col: Int, row: Int = 0) -> [UInt8]? {
            let rect = CGRect(x: CGFloat(col) * charWidth, y: CGFloat(row) * charHeight, width: charWidth, height: charHeight)
            guard let cropped = sheet.cropping(to: rect.applying(CGAffineTransform(scaleX: scale, y: scale))) else { return nil }
            // The context owns its pixels: a pointer from `&array` is only valid during the init call
            guard let ctx = CGContext(
                data: nil,
                width: w,
                height: h,
                bitsPerComponent: 8,
                bytesPerRow: w * 4,
                space: colorSpace,
                bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue
            ), let base = ctx.data else { return nil }
            ctx.draw(cropped, in: CGRect(x: 0, y: 0, width: w, height: h))
            return Array(UnsafeBufferPointer(start: base.bindMemory(to: UInt8.self, capacity: w * h * 4), count: w * h * 4))
        }
        
        let spaceRect = CGRect(x: 30 * w, y: 0, width: w, height: h)
        let spaceGlyph = sheet.cropping(to: spaceRect.applying(CGAffineTransform(scaleX: scale, y: scale)))
        
        let cells = [30, 7, 4].flatMap { extractBuffer(col: $0) ?? [UInt8](repeating: 0, count: 120) }
        precondition(cells.count == 360)
        var colors = [UInt32](repeating: 0, count: 6)
        let short = yarixamp_font_profile(cells, &colors)
        let rows = colors.map {
            CGColor(red: CGFloat($0 >> 16) / 255, green: CGFloat(($0 >> 8) & 255) / 255,
                    blue: CGFloat($0 & 255) / 255, alpha: 1)
        }
        return TextColorProfile(rowColors: rows, spaceGlyph: spaceGlyph, is5PixelFont: short)
    }

    private static func getTextColorProfile(from sheet: CGImage, scale: CGFloat) -> TextColorProfile {
        let sheetId = ObjectIdentifier(sheet)
        if let cached = cachedProfile, cachedSheetId == sheetId {
            return cached
        }
        let profile = sampleTextColorProfile(from: sheet, scale: scale)
        cachedProfile = profile
        cachedSheetId = sheetId
        return profile
    }
    
    /// Draws a single glyph character using TEXT.BMP font with Cyrillic pixel-art fallback
    public static func drawGlyph(char: Character, in context: CGContext, at origin: CGPoint) {
        guard let (textSheet, density) = SkinManager.shared.sheetWithScale("TEXT") else { return }
        let scale = CGFloat(density)
        let transform = CGAffineTransform(scaleX: scale, y: scale)
        
        // 1. Direct match in TEXT.BMP (Latin, digits, lookalike Cyrillic: А, В, Е, К, М, Н, О, Р, С, Т, У, Х, З, І)
        let key = String(char.uppercased().prefix(1))
        if let cell = font.cells[key] {
            let (row, col) = (cell[0], cell[1])
            let srcRect = CGRect(
                x: CGFloat(col) * charWidth,
                y: CGFloat(row) * charHeight,
                width: charWidth,
                height: charHeight
            )
            if let glyph = textSheet.cropping(to: srcRect.applying(transform)) {
                let destRect = CGRect(x: origin.x, y: origin.y, width: charWidth, height: charHeight)
                context.drawSkinImage(glyph, in: destRect)
            }
            return
        }
        
        // 2. Custom pixel-art Cyrillic glyphs matching skin text color & gradient from letters 'H' & 'E'
        let profile = getTextColorProfile(from: textSheet, scale: scale)
        let glyphMap = profile.is5PixelFont ? font.short : font.tall
        let mask = glyphMap[key]
        if let mask = mask {
            let destRect = CGRect(x: origin.x, y: origin.y, width: charWidth, height: charHeight)
            
            // 2a. Draw authentic space background beneath custom glyph so skin background doesn't shine through
            if let spaceGlyph = profile.spaceGlyph {
                context.drawSkinImage(spaceGlyph, in: destRect)
            }
            
            // 2b. Draw custom foreground pixels using per-row stroke colors from H & E
            for y in 0..<6 {
                let row = mask[y]
                guard row != 0 else { continue }
                context.setFillColor(profile.rowColors[y])
                for x in 0..<5 {
                    if (row & (1 << (4 - x))) != 0 {
                        context.fill(CGRect(x: origin.x + CGFloat(x), y: origin.y + CGFloat(y), width: 1, height: 1))
                    }
                }
            }
            return
        }
        
        // 3. Fallback to space
        let (row, col) = (0, 30)
        let srcRect = CGRect(
            x: CGFloat(col) * charWidth,
            y: CGFloat(row) * charHeight,
            width: charWidth,
            height: charHeight
        )
        if let glyph = textSheet.cropping(to: srcRect.applying(transform)) {
            let destRect = CGRect(x: origin.x, y: origin.y, width: charWidth, height: charHeight)
            context.drawSkinImage(glyph, in: destRect)
        }
    }
    
    /// Draws a string using the classic TEXT.BMP bitmap font into the provided CGContext.
    public static func draw(string: String, in context: CGContext, at origin: CGPoint) {
        var currentX = origin.x
        for char in string {
            drawGlyph(char: char, in: context, at: CGPoint(x: currentX, y: origin.y))
            currentX += charWidth
        }
    }
    
    /// Fills the given width with authentic space glyphs from TEXT.BMP.
    /// In Winamp/Webamp, the marquee background is always covered with space glyphs.
    public static func drawSpaceBackground(in context: CGContext, width: CGFloat, height: CGFloat = charHeight) {
        guard let (textSheet, density) = SkinManager.shared.sheetWithScale("TEXT") else { return }
        let scale = CGFloat(density)
        let transform = CGAffineTransform(scaleX: scale, y: scale)
        let spaceRect = CGRect(x: 30.0 * charWidth, y: 0, width: charWidth, height: charHeight)
        guard let spaceGlyph = textSheet.cropping(to: spaceRect.applying(transform)) else { return }
        
        var x: CGFloat = 0
        while x < width {
            context.drawSkinImage(spaceGlyph, in: CGRect(x: x, y: 0, width: charWidth, height: height))
            x += charWidth
        }
    }
    
    /// Draws mini time display digits without painting over the baked-in skin colon.
    /// In Winamp 2.x, TITLEBAR.BMP and PLEDIT.BMP already contain the green colon separator.
    /// Digits: m1 at origin.x+7, m2 at origin.x+12, s1 at origin.x+20, s2 at origin.x+25.
    /// The 3px gap (origin.x+17..19) allows the background colon to shine through steadily without jumping.
    public static func drawMiniTime(
        minutes: Int,
        seconds: Int,
        isNegative: Bool = false,
        status: PlayerStatus,
        isBlinkVisible: Bool,
        in context: CGContext,
        at origin: CGPoint
    ) {
        guard status != .stopped else { return }
        
        // Minus sign at offset 1
        if isNegative {
            if isBlinkVisible || status != .paused {
                drawGlyph(char: "-", in: context, at: CGPoint(x: origin.x + AppConstants.TimeDisplay.MiniOffsets.minusX, y: origin.y))
            }
        }
        
        // When paused and blink is off, do not draw digits - let the background colon show steadily!
        if status == .paused && !isBlinkVisible {
            return
        }
        
        let m1 = Character(String((minutes / 10) % 10))
        let m2 = Character(String(minutes % 10))
        let s1 = Character(String((seconds / 10) % 10))
        let s2 = Character(String(seconds % 10))
        
        drawGlyph(char: m1, in: context, at: CGPoint(x: origin.x + AppConstants.TimeDisplay.MiniOffsets.minuteTensX, y: origin.y))
        drawGlyph(char: m2, in: context, at: CGPoint(x: origin.x + AppConstants.TimeDisplay.MiniOffsets.minuteOnesX, y: origin.y))
        // Background colon at origin.x+17..19 shines through without jumping
        drawGlyph(char: s1, in: context, at: CGPoint(x: origin.x + AppConstants.TimeDisplay.MiniOffsets.secondTensX, y: origin.y))
        drawGlyph(char: s2, in: context, at: CGPoint(x: origin.x + AppConstants.TimeDisplay.MiniOffsets.secondOnesX, y: origin.y))
    }
}
