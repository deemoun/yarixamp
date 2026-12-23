import Foundation
import YarixAmpCore

/// Plug-in kinds that participate in the capability contract.
enum PluginKind: String, CaseIterable, Decodable {
    case general
    case dsp
}

/// Error codes returned by YarixAmp in `{"event":"error", ...}` responses.
enum PluginErrorCode: String, CaseIterable {
    case unknownCommand = "unknown_command"
    case unsupported
    case invalid
    case notFound = "not_found"
    case limit
    case denied
}

/// Rust SDK table for plug-in capabilities, their status, allowed kinds, and owned commands/events.
/// `hello.supports`, `MacAmpPluginRequires` checks, and `unsupported` vs `unknown_command` all read this table.
struct PluginCapability: Equatable, Decodable {
    enum Status: String, CaseIterable, Decodable {
        case stable
        case planned
    }

    let name: String
    let status: Status
    let kinds: Set<PluginKind>
    let commands: [String]
    let events: [String]

    static let all: [PluginCapability] = {
        let buffer = yarixamp_plugin_capabilities()
        defer { yarixamp_free(buffer) }
        guard let bytes = buffer.data else { return [] }
        return (try? JSONDecoder().decode([PluginCapability].self, from: Data(bytes: bytes, count: buffer.len))) ?? []
    }()

    /// `window.content` values that are reserved as `planned` and answer `unsupported` rather than `invalid`.
    static let plannedWindowContents: Set<String> = ["controls", "surface"]
    static let supportedWindowContents: Set<String> = ["lines"]

    /// Capability names sent in `hello.supports`, in table order
    static func supportedNames(for kind: PluginKind) -> [String] {
        all.filter { $0.status == .stable && $0.kinds.contains(kind) }.map(\.name)
    }

    static func isSupported(_ name: String, for kind: PluginKind) -> Bool {
        supportedNames(for: kind).contains(name)
    }

    static func capability(forCommand command: String) -> PluginCapability? {
        all.first { $0.commands.contains(command) }
    }

    static var stableCommands: [String] {
        all.filter { $0.status == .stable }.flatMap(\.commands)
    }

    static var reservedCommands: [String] {
        all.filter { $0.status == .planned }.flatMap(\.commands)
    }

    static var stableEvents: [String] {
        all.filter { $0.status == .stable }.flatMap(\.events)
    }
}
