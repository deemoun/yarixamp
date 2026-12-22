import YarixAmpCore
import Foundation
import CoreGraphics
import AppKit
import ImageIO

public class SkinLoader {
    public static let shared = SkinLoader()
    
    private init() {}
    
    private struct Settings: Decodable {
        let scale: Int
        let colors: [String: Int]
        let font: String?
        let palette: [Int]
        let masks: RegionParser.Masks
    }

    public func loadSkin(from url: URL) -> Skin? {
        guard url.isFileURL else { return nil }
        let skin = Skin(name: url.deletingPathExtension().lastPathComponent)
        let result = url.withUnsafeFileSystemRepresentation { path in
            yarixamp_skin(path, Unmanaged.passUnretained(skin).toOpaque()) { context, key, size, width, height, buffer in
                guard let context, let key else { yarixamp_free(buffer); return }
                let skin = Unmanaged<Skin>.fromOpaque(context).takeUnretainedValue()
                let name = String(decoding: UnsafeBufferPointer(start: key, count: size), as: UTF8.self)
                if width > 0 {
                    skin.images[name] = BMPDecoder.image(buffer, width: width, height: height)
                } else if let data = buffer.copiedData() {
                    if let animated = SkinLoader.makeAnimatedCursor(fromANI: data) {
                        skin.cursors[name] = animated.frames.first
                        if animated.frames.count > 1 { skin.animatedCursors[name] = animated }
                    } else {
                        skin.cursors[name] = SkinLoader.makeCursor(fromCUR: data)
                    }
                }
            }
        }
        guard let data = result.copiedData(),
              let settings = try? JSONDecoder().decode(Settings.self, from: data) else { return nil }
        skin.pixelScale = settings.scale
        skin.cursors = BuiltInCursors.complete(skin.cursors)
        if !settings.masks.isEmpty { skin.region = RegionParser.region(settings.masks) }
        func color(_ rgb: Int) -> NSColor {
            NSColor(srgbRed: CGFloat(rgb >> 16) / 255, green: CGFloat((rgb >> 8) & 255) / 255,
                    blue: CGFloat(rgb & 255) / 255, alpha: 1)
        }
        var style = PlaylistStyle()
        let colors = settings.colors.mapValues(color)
        style.normalColor = colors["NORMAL"] ?? style.normalColor
        style.currentColor = colors["CURRENT"] ?? style.currentColor
        style.normalBGColor = colors["NORMALBG"] ?? style.normalBGColor
        style.selectedBGColor = colors["SELECTEDBG"] ?? style.selectedBGColor
        style.minibrowserText = colors["MBFG"]
        style.minibrowserBackground = colors["MBBG"]
        style.fontName = settings.font ?? style.fontName
        skin.playlistStyle = style
        if settings.palette.count == 24 { skin.visualizerColors.colors = settings.palette.map(color) }
        return skin
    }

    /// Decodes a .CUR file (ImageIO reads the bitmap; the hotspot comes from the first ICONDIRENTRY).
    /// Applies the 1-bit AND mask when ImageIO drops it on 24-bit DIB cursors.
    static func makeCursor(fromCUR data: Data) -> NSCursor? {
        guard data.count > 22, data[2] == 2, // ICONDIR.type 2 = cursor
              let source = CGImageSourceCreateWithData(data as CFData, nil),
              let rawImage = image(from: source) else {
            return nil
        }
        let image = applyCursorANDMask(rawImage, fromCUR: data) ?? rawImage
        let hotX = CGFloat(Int(data[10]) | Int(data[11]) << 8)
        let hotY = CGFloat(Int(data[12]) | Int(data[13]) << 8)
        let size = NSSize(width: image.width, height: image.height)
        let hotSpot = NSPoint(x: min(hotX, size.width - 1), y: min(hotY, size.height - 1))
        return NSCursor(image: NSImage(cgImage: image, size: size), hotSpot: hotSpot)
    }

    /// macOS ImageIO ignores the 1-bit AND mask on 24-bit DIB .CUR images, leaving transparent pixels opaque black.
    private static func applyCursorANDMask(_ image: CGImage, fromCUR data: Data) -> CGImage? {
        switch image.alphaInfo {
        case .none, .noneSkipLast, .noneSkipFirst: break
        default: return nil
        }
        func le32(_ o: Int) -> UInt32 {
            UInt32(data[o]) | UInt32(data[o + 1]) << 8 | UInt32(data[o + 2]) << 16 | UInt32(data[o + 3]) << 24
        }
        func le16(_ o: Int) -> Int { Int(data[o]) | Int(data[o + 1]) << 8 }
        let imgOffset = Int(le32(18))
        guard imgOffset >= 22, imgOffset + 40 <= data.count else { return nil }
        let biSize = Int(le32(imgOffset))
        let biWidth = Int(Int32(bitPattern: le32(imgOffset + 4)))
        let biHeight = Int(Int32(bitPattern: le32(imgOffset + 8)))
        let biBitCount = le16(imgOffset + 14)
        let biCompression = le32(imgOffset + 16)
        let biClrUsed = Int(le32(imgOffset + 32))
        let width = image.width, height = image.height
        guard biSize >= 40, biCompression == 0, biWidth == width, abs(biHeight) == height * 2,
              biBitCount > 0, biBitCount <= 24 else { return nil }
        let paletteBytes = biBitCount <= 8 ? (biClrUsed > 0 ? biClrUsed : (1 << biBitCount)) * 4 : 0
        let xorStride = ((width * biBitCount + 31) / 32) * 4
        let andStride = ((width + 31) / 32) * 4
        let andOffset = imgOffset + biSize + paletteBytes + xorStride * height
        guard andOffset + andStride * height <= data.count else { return nil }

        // The context owns its pixels: a pointer from `&array` is only valid during the init call (release builds lost the image)
        guard let ctx = CGContext(
            data: nil, width: width, height: height, bitsPerComponent: 8, bytesPerRow: width * 4,
            space: Skin.colorSpace, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue
        ), let base = ctx.data else { return nil }
        ctx.draw(image, in: CGRect(x: 0, y: 0, width: width, height: height))
        let pixels = base.bindMemory(to: UInt8.self, capacity: ctx.bytesPerRow * height)
        let bottomUp = biHeight > 0
        for y in 0..<height {
            let dibRow = bottomUp ? (height - 1 - y) : y
            let rowBase = andOffset + dibRow * andStride
            for x in 0..<width {
                let maskBit = (data[rowBase + (x >> 3)] >> (7 - (x & 7))) & 1
                if maskBit == 1 {
                    let p = (y * width + x) * 4
                    pixels[p] = 0; pixels[p + 1] = 0; pixels[p + 2] = 0; pixels[p + 3] = 0
                }
            }
        }
        return ctx.makeImage()
    }

    /// ANI timing unit (1 jiffy = 1/60 s) and the frame time when the file gives none
    static let aniJiffiesPerSecond = 60.0
    static let aniDefaultJiffies: UInt32 = 10

    /// Decodes a Windows RIFF ACON (.ANI) animated cursor container into frames, per-step durations, and sequence.
    static func makeAnimatedCursor(fromANI data: Data) -> AnimatedSkinCursor? {
        guard data.count >= 12,
              data[0] == 0x52, data[1] == 0x49, data[2] == 0x46, data[3] == 0x46, // "RIFF"
              data[8] == 0x41, data[9] == 0x43, data[10] == 0x4F, data[11] == 0x4E else { // "ACON"
            return nil
        }
        func le32(_ bytes: Data, _ o: Int) -> UInt32 {
            UInt32(bytes[o]) | UInt32(bytes[o + 1]) << 8 | UInt32(bytes[o + 2]) << 16 | UInt32(bytes[o + 3]) << 24
        }
        func tag(_ bytes: Data, _ o: Int) -> String {
            String(decoding: bytes[o..<(o + 4)], as: UTF8.self)
        }
        var defaultJifRate = aniDefaultJiffies
        var rates: [UInt32] = []
        var seq: [Int] = []
        var frames: [NSCursor] = []
        var pos = 12
        while pos + 8 <= data.count {
            let cid = tag(data, pos)
            let csz = Int(le32(data, pos + 4))
            let bodyStart = pos + 8
            guard bodyStart + csz <= data.count else { break }
            switch cid {
            case "anih" where csz >= 36:
                let r = le32(data, bodyStart + 28)
                if r > 0 { defaultJifRate = r }
            case "rate":
                rates = stride(from: 0, to: csz - (csz % 4), by: 4).map { le32(data, bodyStart + $0) }
            case "seq ":
                seq = stride(from: 0, to: csz - (csz % 4), by: 4).map { Int(le32(data, bodyStart + $0)) }
            case "LIST" where csz >= 4 && tag(data, bodyStart) == "fram":
                var p2 = bodyStart + 4
                let listEnd = bodyStart + csz
                while p2 + 8 <= listEnd {
                    let scid = tag(data, p2)
                    let scsz = Int(le32(data, p2 + 4))
                    let sStart = p2 + 8
                    guard sStart + scsz <= listEnd else { break }
                    if scid == "icon", let cursor = makeCursor(fromCUR: Data(data[sStart..<(sStart + scsz)])) {
                        frames.append(cursor)
                    }
                    p2 = sStart + scsz + (scsz & 1)
                }
            default:
                break
            }
            pos = bodyStart + csz + (csz & 1)
        }
        guard !frames.isEmpty else { return nil }
        let sequence = seq.filter { $0 >= 0 && $0 < frames.count }
        let finalSeq = sequence.isEmpty ? Array(frames.indices) : sequence
        let durations = finalSeq.indices.map { i -> TimeInterval in
            let jiffies = i < rates.count && rates[i] > 0 ? rates[i] : defaultJifRate
            return Double(max(1, jiffies)) / aniJiffiesPerSecond
        }
        return AnimatedSkinCursor(frames: frames, durations: durations, sequence: finalSeq)
    }
    
    /// The first image, if its size (read from the header) is one a skin can have: a huge one would be decoded whole
    static func image(from source: CGImageSource) -> CGImage? {
        guard let properties = CGImageSourceCopyPropertiesAtIndex(source, 0, nil) as? [CFString: Any],
              let width = properties[kCGImagePropertyPixelWidth] as? Int, let height = properties[kCGImagePropertyPixelHeight] as? Int,
              width < BMPDecoder.maxSide, height < BMPDecoder.maxSide else { return nil }
        return CGImageSourceCreateImageAtIndex(source, 0, nil)
    }
}
