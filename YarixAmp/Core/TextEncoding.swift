import Foundation
import YarixAmpCore

public enum TextEncoding {
    private static func text(_ data: Data, repair: Bool) -> String? {
        let result = data.withUnsafeBytes {
            yarixamp_text($0.bindMemory(to: UInt8.self).baseAddress, $0.count, repair)
        }
        return result.copiedData().map { String(decoding: $0, as: UTF8.self) }
    }

    public static func repairCyrillic(_ string: String) -> String {
        text(Data(string.utf8), repair: true) ?? string
    }

    public static func decode(_ data: Data) -> String {
        text(data, repair: false) ?? ""
    }
}
