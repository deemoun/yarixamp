import Foundation
import YarixAmpCore

public struct EQPreset: Codable, Identifiable, Equatable {
    public var id: String { name }
    public let name: String
    public let preampDb: Float
    public let bandsDb: [Float] // 10 values in dB (-12.0 ... +12.0)
    
    public init(name: String, preampDb: Float, bandsDb: [Float]) {
        self.name = name
        self.preampDb = preampDb
        self.bandsDb = bandsDb
    }
}

public class EqualizerPresetsManager {
    public static let shared = EqualizerPresetsManager()
    public let builtInPresets = EqualizerPresetsManager.decode(yarixamp_eq_builtins())

    private static func decode(_ buffer: YarixAmpBuffer) -> [EQPreset] {
        guard let data = buffer.copiedData() else { return [] }
        return (try? JSONDecoder().decode([EQPreset].self, from: data)) ?? []
    }

    private let path: String
    public private(set) var userPresets: [EQPreset]

    init(directory: URL = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0]
        .appendingPathComponent("YarixAmp")) {
        path = directory.appendingPathComponent("eq_presets.json").path
        userPresets = Self.decode(yarixamp_eq_users(path, nil, 0))
    }

    public func saveUserPreset(_ preset: EQPreset) throws {
        let json = try JSONEncoder().encode(preset)
        let data = json.withUnsafeBytes {
            yarixamp_eq_users(path, $0.bindMemory(to: UInt8.self).baseAddress, $0.count).copiedData()
        }
        guard let data else { throw CocoaError(.fileWriteUnknown) }
        userPresets = try JSONDecoder().decode([EQPreset].self, from: data)
    }

    func preset(forGenre genre: String) -> EQPreset? {
        guard let json = try? JSONEncoder().encode(userPresets) else { return nil }
        let data = json.withUnsafeBytes {
            yarixamp_eq_genre(genre, $0.bindMemory(to: UInt8.self).baseAddress, $0.count).copiedData()
        }
        return data.flatMap { try? JSONDecoder().decode(EQPreset.self, from: $0) }
    }

    public static let flatPreset = EQPreset(name: "Flat", preampDb: 0.0, bandsDb: Array(repeating: 0.0, count: 10))
    
    public func loadEQF(from url: URL) -> [EQPreset] {
        guard let data = try? Data(contentsOf: url, options: .mappedIfSafe) else { return [] }
        return data.withUnsafeBytes {
            Self.decode(yarixamp_eq_load($0.bindMemory(to: UInt8.self).baseAddress, $0.count))
        }
    }

    public func saveEQF(presets: [EQPreset], to url: URL) throws {
        let json = try JSONEncoder().encode(presets)
        let data = json.withUnsafeBytes {
            yarixamp_eq_save($0.bindMemory(to: UInt8.self).baseAddress, $0.count).copiedData()
        }
        guard let data else { throw CocoaError(.fileWriteUnknown) }
        try data.write(to: url, options: .atomic)
    }
}
