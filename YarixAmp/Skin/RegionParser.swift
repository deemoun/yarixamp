import YarixAmpCore
import Foundation
import CoreGraphics

public struct SkinRegion {
    public var normalMask: CGPath?
    public var windowShadeMask: CGPath?
    public var equalizerMask: CGPath?
    public var equalizerShadeMask: CGPath?
}

public class RegionParser {
    typealias Masks = [String: [[[Double]]]]

    public static func parse(text: String) -> SkinRegion {
        let bytes = Array(text.utf8)
        guard let data = yarixamp_regions(bytes, bytes.count).copiedData(),
              let masks = try? JSONDecoder().decode(Masks.self, from: data) else { return SkinRegion() }
        return region(masks)
    }

    static func region(_ masks: Masks) -> SkinRegion {
        func path(_ key: String) -> CGPath? {
            guard let polygons = masks[key] else { return nil }
            let path = CGMutablePath()
            for polygon in polygons {
                let points = polygon.compactMap { $0.count == 2 ? CGPoint(x: $0[0], y: $0[1]) : nil }
                guard points.count >= 3 else { continue }
                path.addLines(between: points)
                path.closeSubpath()
            }
            return path.isEmpty ? nil : path
        }
        return SkinRegion(normalMask: path("normal"), windowShadeMask: path("windowshade"),
                          equalizerMask: path("equalizer"),
                          equalizerShadeMask: path("equalizerws") ?? path("equalizerwindowshade"))
    }
}
