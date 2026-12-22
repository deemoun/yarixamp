import SwiftUI

/// A plug-in's section (`library.source`), drawn as a media server's: its folders, one opened in another, above their
/// tracks; Search asks the plug-in
struct PluginSourcePage: View {
    /// Redraws with the new skin's colours: GenexTheme.current is read in body and is not observable by itself
    @ObservedObject private var skinManager = SkinManager.shared
    @ObservedObject private var library = PluginLibrary.shared
    let source: PluginLibrary.Source
    /// A top folder picked in the tree: the page opens in it, without ".." above it
    var root: PluginLibraryFolder? = nil
    @State private var path: [PluginLibraryFolder] = []
    @State private var answer = GeneralPluginHost.LibraryAnswer()
    @State private var selection = Set<String>()
    @State private var status = ""
    @State private var search = ""
    /// A plug-in's folder id is never empty
    static let upRow = PluginLibraryFolder(id: "", title: "..")
    /// Typing: one search once it stops
    static let searchDelay: Duration = .milliseconds(300)

    private struct Load: Equatable {
        let folder: String
        let query: String
        let generation: Int
    }

    var body: some View {
        let theme = GenexTheme.current
        let searching = !search.isEmpty
        let folders = (path.isEmpty || searching ? [] : [Self.upRow]) + answer.folders
        VStack(spacing: 3) {
            SearchBar(text: $search)
            HStack(spacing: 4) {
                Text(searching ? "\(source.title) / Search" : ([source.title] + ([root].compactMap { $0 } + path).map(\.title)).joined(separator: " / "))
                    .foregroundColor(theme.windowText).lineLimit(1).truncationMode(.head)
                Spacer(minLength: 4)
                Text(status).font(.system(size: 10)).foregroundColor(theme.windowText).lineLimit(1)
            }
            if !folders.isEmpty {
                MediaListView(rows: folders, columns: [("Folder", 300, .leading, { $0.title })], selection: $selection,
                              autosave: "PluginFolders", pinsFirstRow: !path.isEmpty && !searching, fitsRows: !answer.tracks.isEmpty,
                              menu: folderMenu) { rows, _ in
                    guard let row = rows.first else { return }
                    if row.id == Self.upRow.id { _ = path.popLast() } else { path.append(row) }
                    search = ""
                }
            }
            if !answer.tracks.isEmpty { MediaListPage(items: answer.tracks, searchable: false) }
            if folders.isEmpty && answer.tracks.isEmpty { Spacer() }
        }
        .task(id: Load(folder: folder, query: search, generation: library.generations[source.id] ?? 0)) { await load() }
    }

    /// Right-click on folders: Play / Enqueue every track in them and their subfolders
    private func folderMenu(_ rows: [PluginLibraryFolder]) -> NSMenu? {
        let ids = rows.map(\.id).filter { !$0.isEmpty }
        guard !ids.isEmpty else { return nil }
        let menu = NSMenu()
        for (title, enqueue) in [("Play", false), ("Enqueue", true)] {
            menu.addItem(Win32ClosureMenuItem(title: title) { [source] in LibraryActions.playPluginFolders(source.id, ids, enqueue: enqueue) })
        }
        return menu
    }

    /// The open folder: "" is the plug-in's top
    private var folder: String { path.last?.id ?? root?.id ?? "" }

    private func load() async {
        let query = search
        // Cleared at once: the last folder's tracks never show under "Search" while typing settles
        answer = .init()
        selection = []
        status = "Loading..."
        if !query.isEmpty {
            do { try await Task.sleep(for: Self.searchDelay) } catch { return }
        }
        do {
            let result = try await PlayerCoordinator.shared.generalPlugins.browse(source.id, folder: folder, query: query.isEmpty ? nil : query)
            // A late answer for the folder just left never replaces the one opened now
            try Task.checkCancellation()
            answer = result
            status = answer.more ? "First \(answer.count) items" : ""
        } catch is CancellationError {
        } catch {
            status = "[Error] \(error.localizedDescription)"
        }
    }
}
