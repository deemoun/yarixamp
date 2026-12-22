import CoreGraphics
import Foundation
import ImageIO

/// A plug-in's own window skin (`window.skin`), drawn the same under every player skin, as DFX and MP3 Remix had in
/// Winamp: `Contents/Resources/skin.json` with `skin.png` (1x) and optionally `skin@2x.png` / `skin@4x.png`. Its controls are the
/// plug-in's settings: moving a slider is `setSetting`, so the plug-in hears it as a `settings` event. Coordinates are
/// 1x points from the top left. Everything is checked on loading (the bundle is the plug-in author's, not ours).
struct PluginSkin {
    enum Constants {
        static let file = "skin.json"
        static let version = 1
        static let sideRange = 16...1_000
        static let maxImageSide = 4_096
        static let maxControls = 200 // a chart: a column a day for a month, and its list
        static let maxTitleLength = 80
        /// Sharper copies of the image, the sharpest first: 4x is the HD skins' density (Retina at Double Size)
        static let densities: [(suffix: String, scale: CGFloat)] = [("@4x", 4), ("@2x", 2)]
        static let resources = "Contents/Resources"
        static let textSizes: ClosedRange<Double> = 4...40
        static let maxTextLength = 200
        static let maxIDLength = 32
        static let idCharacters = CharacterSet(charactersIn: "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789_-")
        /// An `image` control's picture (`skin_set`): a cover thumbnail, not a photo album
        static let maxPictureBytes = 256 << 10
        static let maxPictureSide = 512
        static let maxButtonTitleLength = 80
    }

    /// `bar`, `image` and `button` (since 0.19) are the plug-in's by `id`: a level it sets, a picture it sends, a key it hears
    enum Kind: String {
        case slider, toggle, choice, close, text, bar, image, button

        /// Clicked or dragged; the rest is only drawn
        var isInteractive: Bool { ![.text, .bar, .image].contains(self) }
    }

    /// A `text` control: lettering the plug-in sets (`skin_text`), e.g. a timer's time left
    struct TextStyle {
        let id: String
        let color: CGColor
        let size: Double
        let alignment: PluginTextAlignment
        let bold: Bool
        /// Shown until the plug-in sends its own
        let initial: String
    }

    struct Control {
        let kind: Kind
        /// Where it sits in the window; the plug-in can move it (`skin_set`), its size stays
        var rect: CGRect
        let setting: String?
        /// `choice`: the value this button picks
        let value: String?
        /// Slider: the thumb; toggle / choice: how it looks when on (the size of `rect`)
        let sprite: CGRect?
        /// The same while the mouse holds it
        let pressed: CGRect?
        /// Slider: the lit track, the size of `rect`, shown up to the thumb
        let fill: CGRect?
        var text: TextStyle? = nil
        /// Slider: the unlit track, the size of `rect`, under the fill (so it moves and hides with the slider)
        var track: CGRect? = nil
        /// Off (`skin_set`): not drawn, not clicked, not read by VoiceOver
        var visible = true
        /// Off (`skin_set`): drawn but deaf to the mouse, the wheel and VoiceOver's actions
        var enabled = true
        /// Toggle / choice / button: how it looks while off (`enabled`), the size of `rect`; without it, as the background has it
        var disabled: CGRect? = nil
        /// Text / bar / image / button: the plug-in's name for it (`skin_set`, `skin_click`)
        var id: String? = nil
        /// Bar: how full, 0...1 (`skin_set` `value`)
        var level = 0.0
        /// Image: the plug-in's picture (`skin_set` `image`)
        var picture: CGImage? = nil
        /// Button: what VoiceOver calls it
        var title: String? = nil
        /// Any control: its tooltip, and VoiceOver's help (`skin_set` `tip`)
        var tip: String? = nil

        var isVertical: Bool { rect.height > rect.width }
        private var thumb: CGSize { sprite?.size ?? .zero }
        private var travel: CGFloat { max(1, isVertical ? rect.height - thumb.height : rect.width - thumb.width) }

        /// The thumb at 0...1: a vertical slider's 0 is at the bottom, as Winamp's EQ
        func thumbRect(fraction: Double) -> CGRect {
            let f = CGFloat(min(1, max(0, fraction)))
            return isVertical
                ? CGRect(x: (rect.midX - thumb.width / 2).rounded(), y: (rect.maxY - thumb.height - f * travel).rounded(),
                         width: thumb.width, height: thumb.height)
                : CGRect(x: (rect.minX + f * travel).rounded(), y: (rect.midY - thumb.height / 2).rounded(),
                         width: thumb.width, height: thumb.height)
        }

        /// The fraction that puts the thumb under `point`, held `grab` points from its top / left edge
        func fraction(at point: CGPoint, grab: CGFloat) -> Double {
            let f = isVertical ? (rect.maxY - thumb.height - (point.y - grab)) / travel : (point.x - grab - rect.minX) / travel
            return Double(min(1, max(0, f)))
        }

        /// Where the mouse holds the thumb: on it the grab point stays, elsewhere the thumb's centre jumps to it
        func grab(at point: CGPoint, fraction: Double) -> CGFloat {
            let thumbRect = thumbRect(fraction: fraction)
            if thumbRect.contains(point) { return isVertical ? point.y - thumbRect.minY : point.x - thumbRect.minX }
            return isVertical ? thumb.height / 2 : thumb.width / 2
        }
    }

    struct LoadError: Error, CustomStringConvertible {
        let message: String
        var description: String { "skin.json: \(message)" }
    }

    let title: String
    let size: CGSize
    let background: CGRect
    var controls: [Control]
    /// Optional: the title bar unlit, drawn at the window's top left over the background while the window isn't focused
    /// (as the player's title bars, Preferences ▸ Display ▸ "Dim titlebars when inactive")
    let titleInactive: CGRect?
    /// The sharpest image there is (`@4x` or `@2x` when the bundle has it) and its pixels per point
    let image: CGImage
    let imageScale: CGFloat

    static func url(in bundle: URL) -> URL {
        bundle.appendingPathComponent(Constants.resources).appendingPathComponent(Constants.file)
    }

    static func exists(in bundle: URL) -> Bool { FileManager.default.fileExists(atPath: url(in: bundle).path) }

    /// The control under a point (the last one declared wins where they overlap); text is only lettering
    func control(at point: CGPoint) -> Int? { controls.lastIndex { $0.kind.isInteractive && $0.visible && $0.rect.contains(point) } }

    /// The `text` controls' ids, for `skin_text`
    var textIDs: Set<String> { Set(controls.compactMap { $0.text?.id }) }

    /// A part of the image in points, cut at the image's own resolution
    func sprite(_ rect: CGRect) -> CGImage? {
        image.cropping(to: CGRect(x: rect.minX * imageScale, y: rect.minY * imageScale,
                                  width: rect.width * imageScale, height: rect.height * imageScale))
    }

    static func load(bundle: URL, settings: [PluginManager.GeneralSetting], defaultTitle: String) throws -> PluginSkin {
        let fileURL = url(in: bundle)
        guard let data = try? Data(contentsOf: fileURL),
              let json = try? JSONSerialization.jsonObject(with: data) as? [String: Any] else { throw LoadError(message: "not a JSON object") }
        guard PluginManager.strictInt(json["version"]) == Constants.version else { throw LoadError(message: "version must be \(Constants.version)") }
        guard let name = json["image"] as? String, !name.isEmpty, !name.contains("/"), name.hasSuffix(".png") else {
            throw LoadError(message: "image must be a .png file name next to skin.json")
        }
        let folder = fileURL.deletingLastPathComponent()
        guard let base = image(folder.appendingPathComponent(name)) else { throw LoadError(message: "can't read \(name)") }
        guard base.width <= Constants.maxImageSide, base.height <= Constants.maxImageSide else { throw LoadError(message: "\(name) is too big") }
        var best = base, scale: CGFloat = 1
        for (suffix, factor) in Constants.densities {
            let sharpName = String(name.dropLast(4)) + suffix + ".png"
            guard FileManager.default.fileExists(atPath: folder.appendingPathComponent(sharpName).path) else { continue }
            guard let sharp = image(folder.appendingPathComponent(sharpName)),
                  sharp.width == base.width * Int(factor), sharp.height == base.height * Int(factor) else {
                throw LoadError(message: "\(sharpName) must be exactly \(factor == 2 ? "twice" : "four times") the size of \(name)")
            }
            if factor > scale { (best, scale) = (sharp, factor) }
        }
        let sheet = CGRect(x: 0, y: 0, width: base.width, height: base.height)

        guard let sizeValues = ints(json["size"], count: 2), sizeValues.allSatisfy(Constants.sideRange.contains) else {
            throw LoadError(message: "size must be [width, height], \(Constants.sideRange.lowerBound)...\(Constants.sideRange.upperBound)")
        }
        let size = CGSize(width: sizeValues[0], height: sizeValues[1])
        let window = CGRect(origin: .zero, size: size)
        guard let origin = point(json["background"]) else { throw LoadError(message: "background must be [x, y]") }
        let background = CGRect(origin: origin, size: size)
        guard sheet.contains(background) else { throw LoadError(message: "background lies outside \(name)") }
        var titleInactive: CGRect?
        if let value = json["titleInactive"] {
            guard let rect = ints(value, count: 4), rect[2] > 0, rect[3] > 0 else { throw LoadError(message: "titleInactive must be [x, y, width, height]") }
            titleInactive = CGRect(x: rect[0], y: rect[1], width: rect[2], height: rect[3])
            guard sheet.contains(titleInactive!) else { throw LoadError(message: "titleInactive lies outside \(name)") }
            guard window.contains(CGRect(origin: .zero, size: titleInactive!.size)) else { throw LoadError(message: "titleInactive is bigger than the window") }
        }
        let title = (json["title"] as? String).map { String($0.prefix(Constants.maxTitleLength)) }.flatMap { $0.isEmpty ? nil : $0 } ?? defaultTitle

        guard let rows = json["controls"] as? [[String: Any]] else { throw LoadError(message: "controls must be a list") }
        guard rows.count <= Constants.maxControls else { throw LoadError(message: "more than \(Constants.maxControls) controls") }
        let controls = try rows.enumerated().map { index, row in
            try control(row, index: index, window: window, sheet: sheet, settings: settings)
        }
        let ids = controls.compactMap(\.id)
        guard Set(ids).count == ids.count else { throw LoadError(message: "two controls have the same id") }
        return PluginSkin(title: title, size: size, background: background, controls: controls, titleInactive: titleInactive,
                          image: best, imageScale: scale)
    }

    private static func control(_ row: [String: Any], index: Int, window: CGRect, sheet: CGRect,
                                settings: [PluginManager.GeneralSetting]) throws -> Control {
        func fail(_ message: String) -> LoadError { LoadError(message: "control \(index + 1): \(message)") }
        guard let kind = (row["type"] as? String).flatMap(Kind.init) else {
            throw fail("type must be slider, toggle, choice, close, text, bar, image or button")
        }
        guard let values = ints(row["rect"], count: 4), values[2] > 0, values[3] > 0 else { throw fail("rect must be [x, y, width, height]") }
        let rect = CGRect(x: values[0], y: values[1], width: values[2], height: values[3])
        guard window.contains(rect) else { throw fail("rect lies outside the window") }
        /// A sprite of `size` at [x, y] inside the image
        func sprite(_ key: String, size: CGSize, required: Bool) throws -> CGRect? {
            guard let value = row[key] else {
                if required { throw fail("\(key) is missing") }
                return nil
            }
            guard let origin = point(value) else { throw fail("\(key) must be [x, y]") }
            let rect = CGRect(origin: origin, size: size)
            guard sheet.contains(rect) else { throw fail("\(key) lies outside the image") }
            return rect
        }
        var id: String?
        if [.text, .bar, .image, .button].contains(kind) {
            guard let value = row["id"] as? String, !value.isEmpty, value.count <= Constants.maxIDLength,
                  value.unicodeScalars.allSatisfy(Constants.idCharacters.contains) else {
                throw fail("id must be 1...\(Constants.maxIDLength) letters, digits, _ or -")
            }
            id = value
        }
        var setting: PluginManager.GeneralSetting?
        if [.slider, .toggle, .choice].contains(kind) {
            guard let key = row["setting"] as? String, let found = settings.first(where: { $0.key == key }) else {
                throw fail("setting must name one of the plug-in's settings")
            }
            let wanted: PluginManager.GeneralSetting.Kind = switch kind {
            case .slider: .number
            case .toggle: .checkbox
            default: .choice
            }
            guard found.kind == wanted else { throw fail("a \(kind.rawValue) needs a \(wanted.rawValue) setting, \(key) is \(found.kind.rawValue)") }
            setting = found
        }
        switch kind {
        case .slider:
            guard let thumbValues = ints(row["thumb"], count: 4), thumbValues[2] > 0, thumbValues[3] > 0 else {
                throw fail("thumb must be [x, y, width, height]")
            }
            let thumb = CGRect(x: thumbValues[0], y: thumbValues[1], width: thumbValues[2], height: thumbValues[3])
            guard sheet.contains(thumb) else { throw fail("thumb lies outside the image") }
            guard thumb.width <= rect.width, thumb.height <= rect.height else { throw fail("thumb is bigger than rect") }
            return Control(kind: kind, rect: rect, setting: setting?.key, value: nil, sprite: thumb,
                           pressed: try sprite("thumbPressed", size: thumb.size, required: false),
                           fill: try sprite("fill", size: rect.size, required: false),
                           track: try sprite("track", size: rect.size, required: false))
        case .toggle, .choice:
            var value: String?
            if kind == .choice {
                guard let picked = row["value"] as? String, setting?.choices.contains(picked) == true else {
                    throw fail("value must be one of the choices of \(setting?.key ?? "")")
                }
                value = picked
            }
            return Control(kind: kind, rect: rect, setting: setting?.key, value: value,
                           sprite: try sprite("on", size: rect.size, required: true),
                           pressed: try sprite("pressed", size: rect.size, required: false), fill: nil,
                           disabled: try sprite("disabled", size: rect.size, required: false))
        case .close:
            return Control(kind: kind, rect: rect, setting: nil, value: nil, sprite: nil,
                           pressed: try sprite("pressed", size: rect.size, required: false), fill: nil)
        case .bar:
            guard row["value"] == nil || (row["value"] as? NSNumber).map({ (0...1).contains($0.doubleValue) }) == true else {
                throw fail("value must be a number from 0 to 1")
            }
            return Control(kind: kind, rect: rect, setting: nil, value: nil, sprite: nil, pressed: nil,
                           fill: try sprite("fill", size: rect.size, required: true),
                           track: try sprite("track", size: rect.size, required: false), id: id,
                           level: (row["value"] as? NSNumber)?.doubleValue ?? 0)
        case .image:
            return Control(kind: kind, rect: rect, setting: nil, value: nil, sprite: nil, pressed: nil, fill: nil, id: id)
        case .button:
            guard row["title"] == nil || row["title"] is String else { throw fail("title must be a string") }
            return Control(kind: kind, rect: rect, setting: nil, value: nil, sprite: nil,
                           pressed: try sprite("pressed", size: rect.size, required: false), fill: nil,
                           disabled: try sprite("disabled", size: rect.size, required: false), id: id,
                           title: (row["title"] as? String).map { String($0.prefix(Constants.maxButtonTitleLength)) })
        case .text:
            guard let id else { throw fail("id is missing") }
            guard let color = (row["color"] as? String).flatMap(hexColor) else { throw fail("color must be #rrggbb") }
            guard let size = (row["size"] as? NSNumber)?.doubleValue, Constants.textSizes.contains(size) else {
                throw fail("size must be \(Int(Constants.textSizes.lowerBound))...\(Int(Constants.textSizes.upperBound))")
            }
            guard let alignment = PluginTextAlignment(rawValue: row["align"] as? String ?? "left") else { throw fail("align must be left, center or right") }
            if row["bold"] != nil, PluginManager.strictBool(row["bold"]) == nil { throw fail("bold must be true or false") }
            guard row["text"] == nil || row["text"] is String else { throw fail("text must be a string") }
            let initial = String((row["text"] as? String ?? "").prefix(Constants.maxTextLength))
            return Control(kind: kind, rect: rect, setting: nil, value: nil, sprite: nil, pressed: nil, fill: nil,
                           text: TextStyle(id: id, color: color, size: size, alignment: alignment,
                                           bold: PluginManager.strictBool(row["bold"]) ?? false, initial: initial), id: id)
        }
    }

    /// A `skin_set` picture: base64 PNG or JPEG within the limits; nil when it isn't one
    static func picture(base64: String) -> CGImage? {
        guard base64.count <= (Constants.maxPictureBytes + 2) / 3 * 4, let data = Data(base64Encoded: base64),
              let source = CGImageSourceCreateWithData(data as CFData, nil),
              let type = CGImageSourceGetType(source) as String?, ["public.png", "public.jpeg"].contains(type),
              let image = CGImageSourceCreateImageAtIndex(source, 0, nil),
              image.width <= Constants.maxPictureSide, image.height <= Constants.maxPictureSide else { return nil }
        return image
    }

    private static func hexColor(_ value: String) -> CGColor? {
        guard value.count == 7, value.hasPrefix("#"), let rgb = UInt32(value.dropFirst(), radix: 16) else { return nil }
        return CGColor(srgbRed: CGFloat(rgb >> 16 & 0xFF) / 255, green: CGFloat(rgb >> 8 & 0xFF) / 255, blue: CGFloat(rgb & 0xFF) / 255, alpha: 1)
    }

    private static func image(_ url: URL) -> CGImage? {
        guard let source = CGImageSourceCreateWithURL(url as CFURL, nil) else { return nil }
        return CGImageSourceCreateImageAtIndex(source, 0, nil)
    }

    private static func ints(_ value: Any?, count: Int) -> [Int]? {
        guard let array = value as? [Any], array.count == count else { return nil }
        let numbers = array.compactMap(PluginManager.strictInt)
        return numbers.count == count && numbers.allSatisfy({ $0 >= 0 }) ? numbers : nil
    }

    static func point(_ value: Any?) -> CGPoint? {
        ints(value, count: 2).map { CGPoint(x: $0[0], y: $0[1]) }
    }
}
