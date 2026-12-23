import Cocoa

/// What the Media Library's buttons and menus do with the player.
@MainActor
enum LibraryActions {
    private static var coordinator: PlayerCoordinator { .shared }
    /// The Library rows being dragged, as playlist entries: the Playlist inserts them where they're dropped, streams and
    /// server tracks too, with their titles and lengths
    static var draggedTracks: [TrackItem]?
    /// On the drag pasteboard of a Library list, so the Playlist takes rows that aren't files
    static let dragType = NSPasteboard.PasteboardType("com.yarixamp.library-tracks")

    /// Winamp's Play replaces the playlist and starts the first track; Enqueue appends.
    static func play(_ tracks: [TrackItem], enqueue: Bool, startAt start: Int = 0) {
        guard !tracks.isEmpty else { return }
        let c = coordinator
        if enqueue {
            c.playlist.add(tracks: tracks)
        } else {
            c.audioEngine.stop()
            c.playlist.clear()
            c.playlist.add(tracks: tracks)
            if c.playlist.tracks.indices.contains(start) { c.loadAndPlay(track: c.playlist.tracks[start]) }
        }
        c.plView?.needsDisplay = true
    }

    /// Double-click / Enter: Play or Enqueue (Options ▸ Media Library); ⇧ swaps them, as in gen_ml.
    static func doubleClick(_ tracks: [TrackItem], shift: Bool = false) {
        play(tracks, enqueue: PersistenceManager.shared.state.libraryDoubleClickEnqueues != shift)
    }

    /// Right-click on library items (ml_local: Play / Enqueue selection, Explore item folder, Remove from library)
    static func itemMenu(_ items: [MediaLibraryItem], removable: Bool) -> NSMenu? {
        guard !items.isEmpty else { return nil }
        let menu = NSMenu()
        func add(_ title: String, _ action: @escaping () -> Void) { menu.addItem(Win32ClosureMenuItem(title: title, handler: action)) }
        add("Play selection\tEnter") { play(items.map(\.track), enqueue: false) }
        add("Enqueue selection\t⇧Enter") { play(items.map(\.track), enqueue: true) }
        menu.addItem(.separator())
        add("Explore item folder") { NSWorkspace.shared.activateFileViewerSelecting(items.map(\.url).filter(\.isFileURL)) }
        if removable {
            menu.addItem(.separator())
            add("Remove from library\tDelete") { removeFromLibrary(items) }
        }
        return menu
    }

    static func removeFromLibrary(_ items: [MediaLibraryItem]) {
        MediaLibrary.shared.remove(Set(items.map(\.id)))
    }

    /// Play / Enqueue on a plug-in's folders ("" is its whole section): asked of the plug-in first, the marquee says why not
    static func playPluginFolders(_ source: String, _ folders: [String], enqueue: Bool) {
        Task {
            do {
                var tracks: [TrackItem] = []
                for folder in folders { tracks += try await coordinator.generalPlugins.tracks(source, in: folder).map(\.track) }
                play(tracks, enqueue: enqueue)
            } catch {
                coordinator.mainView?.marquee.showTemporaryMessage(error.localizedDescription, duration: AppConstants.Marquee.noticeDuration)
            }
        }
    }

    static func playStations(_ stations: [RadioStation], enqueue: Bool) {
        play(stationTracks(stations), enqueue: enqueue)
    }

    static func stationTracks(_ stations: [RadioStation]) -> [TrackItem] {
        stations.compactMap { station in station.streamURL.map { TrackItem.entry(url: $0, title: station.name) } }
    }

    /// "N items [h:mm:ss]" under the list.
    static func summary(_ items: [MediaLibraryItem]) -> String {
        let total = items.reduce(0) { $0 + $1.length }
        let h = Int(total) / 3600, m = Int(total) / 60 % 60, s = Int(total) % 60
        let time = h > 0 ? String(format: "%d:%02d:%02d", h, m, s) : String(format: "%d:%02d", m, s)
        return "\(items.count) item\(items.count == 1 ? "" : "s") [\(time)]"
    }

    // MARK: Library button menu (docs/UI-screens/library-menu.png)

    static func showLibraryMenu() {
        let menu = NSMenu()
        func add(_ title: String, _ action: @escaping () -> Void) { menu.addItem(Win32ClosureMenuItem(title: title, handler: action)) }
        add("Compact library (remove missing items)...") {
            let removed = MediaLibrary.shared.compact()
            coordinator.mainView?.marquee.showTemporaryMessage("Library: removed \(removed) missing item(s)")
        }
        menu.addItem(.separator())
        add("Add new view...", addView)
        add("Add new playlist...", createPlaylist)
        menu.addItem(.separator())
        add("Add directory to library...", addDirectory)
        add("Rescan library folders") { Task { await MediaLibrary.shared.rescan() } }
        menu.popUp(positioning: nil, at: NSEvent.mouseLocation, in: nil)
    }

    static func addDirectory() {
        let panel = NSOpenPanel()
        panel.canChooseFiles = false
        panel.canChooseDirectories = true
        panel.allowsMultipleSelection = true
        panel.message = "Add directory to library"
        guard panel.runModal() == .OK else { return }
        let folders = panel.urls
        Task { for folder in folders { await MediaLibrary.shared.addDirectory(folder) } }
    }

    /// Add view: a name and a query (see LibraryQuery), shown as a simple list.
    static func addView() {
        guard let values = Win32Dialog.promptFields(title: "Add view", fields: [("Name", ""), ("Query", "type = 0")], width: 460) else { return }
        let name = values[0].trimmingCharacters(in: .whitespaces), query = values[1].trimmingCharacters(in: .whitespaces)
        guard !name.isEmpty else { return }
        do {
            _ = try LibraryQuery.parse(query)
            MediaLibrary.shared.views.append(LibraryView(name: name, query: query))
            MediaLibrary.shared.save()
        } catch {
            _ = Win32Dialog.confirm(title: "Add view", message: "The query isn't valid: \(error).\n\nExample: type = 0 & artist = \"air\" & length > 360",
                                    confirmTitle: "OK", cancelTitle: "Cancel")
        }
    }

    static func createPlaylist() {
        guard let name = Win32Dialog.prompt(title: "Create playlist", message: "Name:")?.trimmingCharacters(in: .whitespaces),
              !name.isEmpty else { return }
        MediaLibrary.shared.createPlaylist(named: name)
    }

    static func importPlaylistFile() {
        let panel = NSOpenPanel()
        panel.allowedContentTypes = AppConstants.Audio.playlistExtensions.compactMap { .init(filenameExtension: $0) }
        guard panel.runModal() == .OK, let url = panel.url else { return }
        Task { @MainActor in
            let tracks = await PlaylistIO.loadPlaylist(from: url)
            MediaLibrary.shared.createPlaylist(named: url.deletingPathExtension().lastPathComponent, tracks: tracks)
        }
    }

    static func importCurrentPlaylist() {
        let tracks = coordinator.playlist.tracks
        guard !tracks.isEmpty else { return }
        MediaLibrary.shared.createPlaylist(named: "Playlist \(MediaLibrary.shared.playlists.count + 1)", tracks: tracks)
    }
}
