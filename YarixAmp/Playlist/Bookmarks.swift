import Foundation
import YarixAmpCore

/// A Winamp bookmark: a file or stream with its display title (winamp.bm kept the same two fields).
public struct Bookmark: Codable, Equatable, Identifiable {
    public var id = UUID()
    public var title: String
    public var url: URL

    public init(title: String, url: URL) {
        self.title = title
        self.url = url
    }
}

/// Bookmarks menu / Preferences ▸ Bookmarks, saved with the session.
@MainActor
public final class BookmarkStore: ObservableObject {
    public static let shared = BookmarkStore()

    @Published public private(set) var items: [Bookmark]
    private var persistence: PersistenceManager { PersistenceManager.shared }

    init() {
        items = PersistenceManager.shared.state.bookmarks
    }

    /// Winamp "Add current as bookmark" / "Bookmark item(s)"; a file already bookmarked isn't added twice.
    public func add(_ tracks: [TrackItem]) {
        struct Candidate: Encodable {
            let id = UUID()
            let url: URL
            let title, display: String
        }
        apply("add", tracks.map { Candidate(url: $0.url, title: $0.title, display: $0.displayName) })
    }

    public func remove(_ ids: Set<UUID>) {
        apply("remove", ids)
    }

    public func update(_ bookmark: Bookmark) {
        apply("update", bookmark)
    }

    private struct Request<Payload: Encodable>: Encodable {
        let items: [Bookmark]
        let edit: [String: Payload]
    }

    private func apply(_ operation: String, _ payload: some Encodable) {
        let request = Request(items: items, edit: [operation: payload])
        guard let data = try? JSONEncoder().encode(request) else { return }
        let result = data.withUnsafeBytes {
            yarixamp_bookmarks($0.bindMemory(to: UInt8.self).baseAddress, $0.count)
        }
        guard let json = result.copiedData(),
              let updated = try? JSONDecoder().decode([Bookmark].self, from: json),
              updated != items else { return }
        items = updated
        persistence.state.bookmarks = items
        persistence.saveSession()
        MainMenuManager.shared.updateStates()
    }
}
