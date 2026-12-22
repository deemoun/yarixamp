import Foundation

/// The Library's plug-in sections (`library.source`), watched by the Library tree and pages
@MainActor
final class PluginLibrary: ObservableObject {
    static let shared = PluginLibrary()

    struct Source: Identifiable, Equatable {
        let id: String
        let title: String
    }

    /// Running plug-ins with a Library section, by title
    @Published var sources: [Source] = []
    /// Counts each plug-in's `library_changed`: its page loads again
    @Published var generations: [String: Int] = [:]
    /// Each section's top folders, the tree's branches under it (as Subsonic's playlists)
    @Published private(set) var folders: [String: [PluginLibraryFolder]] = [:]

    /// The tree asks while the Library is open, and again on `library_changed`; an error (signed out) clears them
    func loadFolders(_ id: String, host: GeneralPluginHost? = nil) async {
        let host = host ?? PlayerCoordinator.shared.generalPlugins
        var answer: GeneralPluginHost.LibraryAnswer?
        do { answer = try await host.browse(id) } catch {
            if !Task.isCancelled { host.log.append("Library tree: \(error.localizedDescription)", for: id) }
        }
        guard !Task.isCancelled else { return }
        var seen = Set<String>()
        // A plug-in's ids are untrusted: one row per id
        let found = (answer?.folders ?? []).filter { seen.insert($0.id).inserted }
        if folders[id] != found { folders[id] = found }
        // The open branch follows a rename by its id; gone, the page goes back to the section
        if case .pluginFolder(id, let open) = LibraryNavigation.shared.node, found.first(where: { $0.id == open.id }) != open {
            LibraryNavigation.shared.node = found.first { $0.id == open.id }.map { .pluginFolder(id, $0) } ?? .pluginSource(id)
        }
    }
}

struct PluginLibraryFolder: Identifiable, Hashable {
    let id: String
    let title: String
}

/// `library.source`: a plug-in's own section in the Library. YarixAmp asks it for a folder's items, or a search's, page by
/// page, and draws them as it draws a media server's; the tracks are its own `plugin://` entries (`track.resolve`).
extension GeneralPluginHost {
    struct LibraryAnswer {
        var folders: [PluginLibraryFolder] = []
        var tracks: [MediaLibraryItem] = []
        var more = false
        var count: Int { folders.count + tracks.count }
    }

    /// A `browse` or `search` waiting for the plug-in's `items`
    final class LibraryRequest {
        let id: String
        var answer: Result<LibraryAnswer, PluginResolveError>?

        init(id: String) { self.id = id }
    }

    /// Its own tracks play only through `track.resolve`, so a section needs both
    func isLibrarySource(_ id: String) -> Bool {
        guard let requires = plugins[id]?.requires else { return false }
        return requires.contains(Constants.libraryCapability) && requires.contains(Constants.resolveCapability)
    }

    /// The running plug-ins with a section, for the Library tree
    func sourcesChanged() {
        let sources = processes.keys.filter(isLibrarySource).compactMap { id in plugins[id].map { PluginLibrary.Source(id: id, title: Self.sectionTitle($0.title)) } }
        actions.sourcesChanged(sources.sorted { $0.title.localizedCaseInsensitiveCompare($1.title) == .orderedAscending })
    }

    /// The tree shows "Plex" for "YarixAmp Plex 1.0 [gen_plex]": Winamp's title without the app's name, version and tool
    static func sectionTitle(_ title: String) -> String {
        let name = title.replacingOccurrences(of: #"^YarixAmp\s+"#, with: "", options: .regularExpression)
            .replacingOccurrences(of: #"\s*\[[^\]]*\]\s*$"#, with: "", options: .regularExpression)
            .replacingOccurrences(of: #"\s+v?\d+(\.\d+)*\s*$"#, with: "", options: .regularExpression)
        return name.isEmpty ? title : name
    }

    /// A folder's items ("" is the plug-in's top) or, with a query, a search's: every page the plug-in has, up to
    /// `libraryItemLimit`; each page waits up to `timeout`
    func browse(_ id: String, folder: String = "", query: String? = nil, timeout: TimeInterval = Constants.libraryTimeout) async throws -> LibraryAnswer {
        var result = LibraryAnswer()
        repeat {
            guard isLibrarySource(id), let process = processes[id] else { throw PluginResolveError.notRunning(id) }
            nextLibraryRequest += 1
            let number = nextLibraryRequest
            let request = LibraryRequest(id: id)
            libraryRequests[number] = request
            defer { libraryRequests[number] = nil }
            var event: [String: Any] = ["event": query == nil ? "browse" : "search", "request": number, "offset": result.count]
            if let query { event["query"] = query } else { event["folder"] = folder }
            process.send(event)
            let deadline = Date().addingTimeInterval(timeout)
            // A crashed plug-in comes back as a new process, which was never asked
            while request.answer == nil, processes[id] === process, Date() < deadline {
                try await Task.sleep(for: .milliseconds(20))
            }
            guard let answer = request.answer else {
                guard processes[id] === process else { throw PluginResolveError.notRunning(id) }
                log.append("no items answer within \(timeout) s for request \(number)", for: id)
                throw PluginResolveError.timedOut(id)
            }
            let page = try answer.get()
            result.folders += page.folders
            result.tracks += page.tracks
            result.more = page.more && page.count > 0
        } while result.more && result.count < Constants.libraryItemLimit
        result.tracks = Array(result.tracks.prefix(max(0, Constants.libraryItemLimit - result.folders.count)))
        return result
    }

    /// Play or Enqueue on a folder: its tracks, then each subfolder's, in the plug-in's order, up to `libraryItemLimit`
    /// tracks or folders; a folder met again is skipped
    func tracks(_ id: String, in folder: String, timeout: TimeInterval = Constants.libraryTimeout) async throws -> [MediaLibraryItem] {
        var tracks: [MediaLibraryItem] = []
        var pending = [folder]
        var seen = Set<String>()
        while tracks.count < Constants.libraryItemLimit, seen.count < Constants.libraryItemLimit, let next = pending.popLast() {
            guard seen.insert(next).inserted else { continue }
            let answer = try await browse(id, folder: next, timeout: timeout)
            tracks += answer.tracks
            pending += answer.folders.reversed().map(\.id)
        }
        return Array(tracks.prefix(Constants.libraryItemLimit))
    }

    /// The `items` command; returns the refusal, if any. One bad item refuses the whole answer, and the page says so
    func receiveItems(_ command: [String: Any], from id: String) -> (code: PluginErrorCode, message: String)? {
        guard let key = number(command["request"]).flatMap({ Int(exactly: $0) }),
              let request = libraryRequests[key], request.id == id, request.answer == nil else {
            return (.notFound, "no browse or search is waiting for this request")
        }
        func refuse(_ message: String) -> (code: PluginErrorCode, message: String) {
            request.answer = .failure(.refused("Invalid answer: \(message)"))
            return (.invalid, message)
        }
        switch (command["items"], command["error"]) {
        case (nil, let text as String) where !text.isEmpty:
            request.answer = .failure(.refused(String(text.prefix(Constants.statusLimit))))
            return nil
        case (let raw as [Any], nil):
            guard let more = PluginManager.strictBool(command["more"] ?? false) else { return refuse("more must be a boolean") }
            var page = LibraryAnswer(more: more)
            for item in raw {
                guard let item = item as? [String: Any] else { return refuse("each item must be an object") }
                switch (item["folder"], item["url"]) {
                case (let folder as String, nil):
                    guard !folder.isEmpty, folder.count <= Constants.libraryFolderLimit else { return refuse("invalid folder") }
                    guard let title = item["title"] as? String, !title.isEmpty else { return refuse("a folder needs a title") }
                    page.folders.append(PluginLibraryFolder(id: folder, title: String(title.prefix(Constants.statusLimit))))
                case (nil, let raw as String):
                    guard let url = URL(string: raw), isOwnEntry(url, of: id) else { return refuse("a track's url is this plug-in's plugin:// entry") }
                    guard let title = (item["title"] ?? "") as? String, let artist = (item["artist"] ?? "") as? String,
                          let album = (item["album"] ?? "") as? String else { return refuse("title, artist and album must be strings") }
                    guard let duration = number(item["duration"] ?? 0), (0..<AppConstants.Audio.maxTrackSeconds).contains(duration) else {
                        return refuse("invalid duration")
                    }
                    var track = MediaLibraryItem(url: url, title: String((title.isEmpty ? url.lastPathComponent : title).prefix(Constants.statusLimit)))
                    track.artist = String(artist.prefix(Constants.statusLimit))
                    track.album = String(album.prefix(Constants.statusLimit))
                    track.length = duration
                    page.tracks.append(track)
                default:
                    return refuse("each item has a folder or a url")
                }
            }
            request.answer = .success(page)
            return nil
        default:
            return refuse("items needs items or an error")
        }
    }

    /// `library_changed`: the plug-in's page loads again (after a sign-in, a new playlist...)
    func receiveLibraryChanged(from id: String) -> (code: PluginErrorCode, message: String)? {
        guard isLibrarySource(id) else {
            return (.invalid, "library_changed needs \(Constants.libraryCapability) and \(Constants.resolveCapability) in MacAmpPluginRequires")
        }
        actions.libraryChanged(id)
        return nil
    }

    /// The cover the plug-in gave with the stream of its entry (`resolved`'s `art`)
    func cover(for entry: URL) async -> Data? {
        await covers.last(where: { $0.entry == entry.absoluteString })?.image.value
    }

    func image(_ art: URL, from id: String) async -> Data? {
        guard hasNetworkAccess(id), !YarixAmpNetwork.isOffline else { return nil }
        var request = URLRequest(url: art)
        request.setValue(AppConstants.App.apiUserAgent, forHTTPHeaderField: "User-Agent")
        return try? await YarixAmpNetwork.data(for: request, limit: YarixAmpNetwork.maxImageBytes).0
    }
}
