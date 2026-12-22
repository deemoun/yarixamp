import AppKit
import UniformTypeIdentifiers

/// Launch Services operations used for file associations; injectable so tests never touch the real system.
public protocol DefaultAppProvider {
    func defaultApplication(for type: UTType) -> URL?
    func applications(for type: UTType) -> [URL]
    func setDefaultApplication(_ app: URL, for type: UTType) async throws
}

/// The real thing: NSWorkspace / Launch Services.
public struct WorkspaceDefaultAppProvider: DefaultAppProvider {
    public init() {}
    public func defaultApplication(for type: UTType) -> URL? {
        NSWorkspace.shared.urlForApplication(toOpen: type)
    }
    public func applications(for type: UTType) -> [URL] {
        NSWorkspace.shared.urlsForApplications(toOpen: type)
    }
    public func setDefaultApplication(_ app: URL, for type: UTType) async throws {
        try await NSWorkspace.shared.setDefaultApplication(at: app, toOpen: type)
    }
}

/// One row of Preferences ▸ Setup ▸ File types (Winamp's "Associated extensions" list).
public struct FileTypeEntry: Identifiable, Equatable {
    public enum Kind { case audio, playlist, skin }
    public let ext: String
    public let kind: Kind
    public var id: String { ext }
    public var type: UTType? { UTType(filenameExtension: ext) }
}

/// Winamp's file type setup for macOS: makes YarixAmp the default app for chosen extensions,
/// remembers which app had them before (to give them back when unchecked) and can re-register on launch.
@MainActor
public final class FileAssociationManager: ObservableObject {
    public static let shared = FileAssociationManager(
        provider: WorkspaceDefaultAppProvider(),
        appURL: Bundle.main.bundleURL,
        bundleIdentifier: Bundle.main.bundleIdentifier ?? "com.deemoun.YarixAmp"
    )

    /// Built-in types, then the formats of installed plug-ins (Winamp 2.95 built its list from every input plug-in)
    @Published public private(set) var entries: [FileTypeEntry] = []
    /// Extensions whose files currently open in YarixAmp
    @Published public private(set) var associated: Set<String> = []
    @Published public private(set) var lastError: String?

    private let provider: DefaultAppProvider
    private let appURL: URL
    private let bundleIdentifier: String
    /// What installed plug-ins play; only formats the Info.plist claims can be associated
    private let pluginExtensions: () -> Set<String>
    private var persistence: PersistenceManager { PersistenceManager.shared }

    public init(provider: DefaultAppProvider, appURL: URL, bundleIdentifier: String,
                pluginExtensions: (() -> Set<String>)? = nil) {
        self.provider = provider
        self.appURL = appURL
        self.bundleIdentifier = bundleIdentifier
        self.pluginExtensions = pluginExtensions ?? { PluginManager.extensions }
        refresh()
    }

    /// Re-reads which extensions open in YarixAmp right now (another app may have taken them since) and which plug-in
    /// formats are installed.
    public func refresh() {
        let plugins = pluginExtensions().intersection(PluginManager.declaredFormats).subtracting(AppConstants.Audio.builtInExtensions)
        let audio = AppConstants.Audio.builtInExtensions.subtracting(["alac"]).union(plugins).sorted()
        entries = audio.map { FileTypeEntry(ext: $0, kind: .audio) }
            + AppConstants.Audio.playlistExtensions.sorted().map { FileTypeEntry(ext: $0, kind: .playlist) }
            + ["wsz", AppConstants.Skins.hdExtension].map { FileTypeEntry(ext: $0, kind: .skin) }
        associated = Set(entries.compactMap { entry in
            guard let type = entry.type, let app = provider.defaultApplication(for: type) else { return nil }
            return isYarixAmp(app) ? entry.ext : nil
        })
    }

    public func isAssociated(_ ext: String) -> Bool { associated.contains(ext) }

    public func setAssociated(_ ext: String, _ enabled: Bool) async {
        await setAssociated(Set([ext]), enabled)
    }

    /// Makes YarixAmp the default app for `exts`, or gives them back to the app that had them before.
    public func setAssociated(_ exts: Set<String>, _ enabled: Bool) async {
        lastError = nil
        var desired = Set(persistence.state.fileAssociations)
        var previous = persistence.state.fileAssociationPrevious
        var failed: [String] = []
        // Extensions sharing a type (aif/aiff, m3u/m3u8) are switched together
        var handledTypes = Set<String>()

        // A removed plug-in's formats aren't listed any more, but can still be given back
        for entry in exts.sorted().map({ ext in entries.first { $0.ext == ext } ?? FileTypeEntry(ext: ext, kind: .audio) }) {
            guard let type = entry.type else { failed.append(entry.ext); continue }
            if enabled { desired.insert(entry.ext) } else { desired.remove(entry.ext) }
            guard handledTypes.insert(type.identifier).inserted else { continue }
            do {
                if enabled {
                    if let current = provider.defaultApplication(for: type), !isYarixAmp(current) {
                        previous[type.identifier] = current.path
                    }
                    try await provider.setDefaultApplication(appURL, for: type)
                } else if let current = provider.defaultApplication(for: type), isYarixAmp(current),
                          let fallback = fallbackApplication(for: type, remembered: previous[type.identifier]) {
                    try await provider.setDefaultApplication(fallback, for: type)
                    previous[type.identifier] = nil
                }
            } catch {
                failed.append(entry.ext)
            }
        }

        persistence.state.fileAssociations = desired.sorted()
        persistence.state.fileAssociationPrevious = previous
        persistence.scheduleSave()
        if !failed.isEmpty {
            lastError = "Could not change: " + failed.map { "." + $0 }.joined(separator: ", ")
        }
        refresh()
    }

    public func selectAll() async {
        await setAssociated(Set(entries.map(\.ext)), true)
    }

    public func selectNone() async {
        await setAssociated(Set(entries.map(\.ext)), false)
    }

    /// "Register types on YarixAmp start": take back the chosen types if another app grabbed them. First, the formats of
    /// a plug-in that was removed (deleted from the Plug-ins folder) go back to the app that had them before.
    public func reapplyOnLaunchIfNeeded() async {
        refresh()
        let listed = Set(entries.map(\.ext))
        let removed = Set(persistence.state.fileAssociations).filter { PluginManager.declaredFormats.contains($0) && !listed.contains($0) }
        if !removed.isEmpty { await setAssociated(removed, false) }
        guard persistence.state.registerFileTypesOnStart else { return }
        let missing = Set(persistence.state.fileAssociations).intersection(listed).subtracting(associated)
        guard !missing.isEmpty else { return }
        await setAssociated(missing, true)
    }

    /// The app that had the type before YarixAmp, if it is still installed; otherwise any other app that can open it.
    private func fallbackApplication(for type: UTType, remembered: String?) -> URL? {
        if let remembered, FileManager.default.fileExists(atPath: remembered) {
            return URL(fileURLWithPath: remembered)
        }
        return provider.applications(for: type).first { !isYarixAmp($0) }
    }

    private func isYarixAmp(_ app: URL) -> Bool {
        if app.standardizedFileURL == appURL.standardizedFileURL { return true }
        return Bundle(url: app)?.bundleIdentifier == bundleIdentifier
    }

    // MARK: - Icons

    /// The original Winamp 2.95 document icons shipped in the app bundle.
    public static func documentIcon(for kind: FileTypeEntry.Kind) -> NSImage? {
        let name: String
        switch kind {
        case .audio: name = "WinampAudioFile"
        case .playlist: name = "WinampPlaylist"
        case .skin: name = "WinampSkin"
        }
        return Bundle.main.image(forResource: name)
    }
}
