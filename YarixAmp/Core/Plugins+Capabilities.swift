import Foundation

/// Plug-in kinds that participate in the capability contract (`dsp` is reserved for future audio plug-ins).
enum PluginKind: String, CaseIterable {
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

/// Single source of truth for plug-in capabilities, their status, allowed kinds, and owned commands/events.
/// `hello.supports`, `MacAmpPluginRequires` checks, and `unsupported` vs `unknown_command` all read this table.
struct PluginCapability: Equatable {
    enum Status: String, CaseIterable {
        case stable
        case planned
    }

    let name: String
    let status: Status
    let kinds: Set<PluginKind>
    let commands: [String]
    let events: [String]

    /// Ordered table matching `docs/PLUGIN-API.md` (stable first, then reserved planned names).
    static let all: [PluginCapability] = [
        // Stable since 0.13
        .init(name: "player", status: .stable, kinds: [.general, .dsp],
              commands: ["play", "pause", "stop", "next", "previous", "seek", "fadeout",
                         "stop_after_current", "volume", "enqueue", "status", "get"],
              events: ["hello", "track", "state", "seek", "volume", "settings", "quit"]),
        .init(name: "settings", status: .stable, kinds: [.general, .dsp],
              commands: ["setting"], events: []),
        .init(name: "settings.number", status: .stable, kinds: [.general, .dsp],
              commands: [], events: []),
        .init(name: "cache", status: .stable, kinds: [.general, .dsp],
              commands: [], events: []),
        .init(name: "track.file", status: .stable, kinds: [.general, .dsp],
              commands: [], events: []),
        .init(name: "errors", status: .stable, kinds: [.general, .dsp],
              commands: [], events: ["error"]),
        .init(name: "window", status: .stable, kinds: [.general, .dsp],
              commands: ["window", "window_show", "window_hide"],
              events: ["window_shown", "window_hidden"]),
        .init(name: "window.lines", status: .stable, kinds: [.general, .dsp],
              commands: ["window_lines", "window_select", "window_style"],
              events: ["window_click"]),
        // Stable since 0.14
        .init(name: "notify", status: .stable, kinds: [.general, .dsp],
              commands: ["notify"], events: []),
        .init(name: "track.gain", status: .stable, kinds: [.general, .dsp],
              commands: ["gain"], events: ["prepare"]),
        .init(name: "playlist.read", status: .stable, kinds: [.general, .dsp],
              commands: [], events: ["playlist"]),
        .init(name: "settings.qr", status: .stable, kinds: [.general, .dsp],
              commands: [], events: []),
        .init(name: "player.options", status: .stable, kinds: [.general, .dsp],
              commands: ["options", "balance"], events: ["options", "balance"]),
        .init(name: "player.eq", status: .stable, kinds: [.general, .dsp], commands: ["eq"], events: ["eq"]),
        .init(name: "skin.colors", status: .stable, kinds: [.general, .dsp], commands: [], events: ["skin"]),
        // Stable since 0.16
        .init(name: "audio.process", status: .stable, kinds: [.dsp],
              commands: ["audio_subscribe", "audio_unsubscribe"], events: ["audio_ready", "audio_flush"]),
        // Its own skinned window: Contents/Resources/skin.json (PluginSkin); nothing to send, Configure opens it
        .init(name: "window.skin", status: .stable, kinds: [.general, .dsp], commands: ["skin_text"], events: []),
        // Stable since 0.18
        .init(name: "settings.secret", status: .stable, kinds: [.general, .dsp], commands: [], events: []),
        // Buttons, edits, checks and labels around a lines window, as Winamp 2.9's wa_dlg.h skinned them
        .init(name: "window.controls", status: .stable, kinds: [.general, .dsp],
              commands: ["window_controls", "window_set"], events: ["window_control"]),
        // Stable since 0.19: a plug-in that wrote a file's tags has the playlist read them again
        .init(name: "tags.reread", status: .stable, kinds: [.general, .dsp], commands: ["reread"], events: []),
        // Stable since 0.19: `enqueue` of the plug-in's own plugin:// entries, each one's stream asked for when it plays
        .init(name: "track.resolve", status: .stable, kinds: [.general, .dsp],
              commands: ["resolved"], events: ["resolve"]),
        // Stable since 0.19: a skinned window lays its controls out by what they mean now (an effect hides an unused slider),
        // with bars, pictures and keys of the plug-in's own (a chart, a cover, a play key: `skin_click`)
        .init(name: "window.skin.layout", status: .stable, kinds: [.general, .dsp], commands: ["skin_set"], events: ["skin_click"]),
        // Stable since 0.19: a push button in Configure, with a warning first if it deletes something (Reset statistics)
        .init(name: "settings.button", status: .stable, kinds: [.general, .dsp], commands: [], events: ["button"]),
        // Stable since 0.19: the plug-in's own section in the Library, its folders and searches asked for page by page
        .init(name: "library.source", status: .stable, kinds: [.general, .dsp],
              commands: ["items", "library_changed"], events: ["browse", "search"]),
        // Stable since 0.20: items of the plug-in's own at the bottom of the playlist's item menu, the selected entries sent when one is picked
        .init(name: "menu.items", status: .stable, kinds: [.general, .dsp], commands: ["menu"], events: ["menu_click"]),
        // Stable since 0.20: the selected playlist entries each time the selection settles, to plug-ins that require it
        .init(name: "playlist.selection", status: .stable, kinds: [.general, .dsp], commands: [], events: ["selection"]),
        // Stable since 0.20: what the plug-in knows about one of its plugin:// entries, for the File info box
        .init(name: "track.info", status: .stable, kinds: [.general, .dsp], commands: ["track_info"], events: ["track_info"]),

        // Planned (reserved names — commands return `unsupported`, never `unknown_command`)
        .init(name: "window.assets", status: .planned, kinds: [.general, .dsp],
              commands: ["window_assets"], events: []),
        .init(name: "window.surface", status: .planned, kinds: [.general, .dsp],
              commands: ["surface_present"], events: []),
        .init(name: "window.frame.none", status: .planned, kinds: [.general, .dsp],
              commands: [], events: []),
        .init(name: "window.resize", status: .planned, kinds: [.general, .dsp],
              commands: [], events: []),
        .init(name: "audio.tap", status: .planned, kinds: [.dsp],
              commands: [], events: []),
        .init(name: "audio.mix", status: .planned, kinds: [.dsp],
              commands: [], events: []),
        .init(name: "vis.data", status: .planned, kinds: [.general, .dsp],
              commands: [], events: []),
        .init(name: "playlist.edit", status: .planned, kinds: [.general, .dsp],
              commands: [], events: []),
        .init(name: "hotkeys", status: .planned, kinds: [.general, .dsp],
              commands: [], events: []),
    ]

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
