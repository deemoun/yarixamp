import CoreGraphics
import YarixAmpCore

enum BMPDecoder {
    static let maxSide = 8192

    /// The provider keeps the Rust allocation alive for all cropped sprites.
    static func image(_ buffer: YarixAmpBuffer, width: Int, height: Int) -> CGImage? {
        guard let bytes = buffer.data, (1..<maxSide).contains(width), (1..<maxSide).contains(height),
              buffer.len == width * height * 4,
              let provider = CGDataProvider(dataInfo: nil, data: bytes, size: buffer.len, releaseData: { _, data, size in
                  yarixamp_free(YarixAmpBuffer(data: UnsafeMutablePointer(mutating: data.assumingMemoryBound(to: UInt8.self)), len: size))
              }) else {
            yarixamp_free(buffer)
            return nil
        }
        return CGImage(width: width, height: height, bitsPerComponent: 8, bitsPerPixel: 32, bytesPerRow: width * 4,
                       space: Skin.colorSpace,
                       bitmapInfo: CGBitmapInfo(rawValue: CGImageAlphaInfo.premultipliedLast.rawValue | CGBitmapInfo.byteOrder32Big.rawValue),
                       provider: provider, decode: nil, shouldInterpolate: false, intent: .defaultIntent)
    }
}
