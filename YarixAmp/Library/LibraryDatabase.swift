import Foundation
import YarixAmpCore

/// The Rust handle serializes database access across UI and scanner threads.
public final class LibraryDatabase: @unchecked Sendable {
    private struct Migration: Codable {
        let version: Int32
        let sql: String
    }

    public static let defaultMigrations: [(Int32, String)] = {
        guard let data = yarixamp_library_migrations().copiedData(),
              let steps = try? JSONDecoder().decode([Migration].self, from: data) else { return [] }
        return steps.map { ($0.version, $0.sql) }
    }()
    public static let currentSchemaVersion = defaultMigrations.last?.0 ?? 0
    private var handle: OpaquePointer?
    private let snapshotLock = NSLock()
    private var loadFailed = false

    public static let shared = LibraryDatabase(
        url: PersistenceManager.shared.baseDir.appendingPathComponent("library.sqlite"),
        legacyJSONURL: PersistenceManager.shared.baseDir.appendingPathComponent("library.json")
    )

    public let url: URL
    public private(set) var isReadOnly = true
    public private(set) var schemaVersion: Int32 = 0
    public struct LibrarySnapshot: Decodable {
        public var items: [MediaLibraryItem]
        public var folders: [URL]
        public var views: [LibraryView]
        public var playlists: [LibraryPlaylist]
    }

    public struct RadioSourceMeta: Equatable {
        public let providerId: String
        public let updatedAt: Date
        public let stationCount: Int
        public let lastError: String
    }

    public init(url: URL, legacyJSONURL: URL? = nil, migrations: [(Int32, String)] = LibraryDatabase.defaultMigrations) {
        self.url = url
        let existedBefore = FileManager.default.fileExists(atPath: url.path)
        try? FileManager.default.createDirectory(at: url.deletingLastPathComponent(), withIntermediateDirectories: true)
        let steps = migrations.map { Migration(version: $0.0, sql: $0.1) }
        guard let data = try? JSONEncoder().encode(steps) else { return }
        handle = yarixamp_library_open(url.path, String(decoding: data, as: UTF8.self), &schemaVersion, &isReadOnly)
        if !existedBefore, !isReadOnly, let legacyJSONURL,
           let json = try? Data(contentsOf: legacyJSONURL),
           let old = try? JSONDecoder().decode(LibrarySnapshot.self, from: json) {
            saveLibrary(items: old.items, folders: old.folders, views: old.views, playlists: old.playlists)
        }
    }

    deinit { yarixamp_library_close(handle) }

    @discardableResult
    private func call<T: Decodable>(_ op: String, _ input: some Encodable, _ type: T.Type) -> T? {
        guard let handle, let data = try? JSONEncoder().encode(input) else { return nil }
        let result = data.withUnsafeBytes {
            yarixamp_library_call(handle, op, $0.bindMemory(to: UInt8.self).baseAddress, $0.count)
        }
        guard let bytes = result.copiedData() else { return nil }
        return try? JSONDecoder().decode(type, from: bytes)
    }

    // SQLite stores local paths verbatim and remote URLs in their encoded form.
    private struct Item: Codable {
        let id, url, title, artist, album: String
        let length: Double
        let trackNumber: Int
        let genre, year, comment: String
        let isVideo: Bool
        let modified: Double?
    }
    private struct Track: Codable {
        let url, title, artist: String
        let duration: Double
    }
    private struct View: Codable {
        let id, name, query: String
        let artistAlbumBrowser: Bool
    }
    private struct Playlist: Codable {
        let id: String
        let name: String
        let tracks: [Track]
    }
    private struct Snapshot: Codable {
        let items: [Item]
        let folders: [String]
        let views: [View]
        let playlists: [Playlist]
    }

    public func loadLibrary() -> LibrarySnapshot {
        snapshotLock.lock()
        defer { snapshotLock.unlock() }
        guard let data = call("load", "", Snapshot.self) else {
            // Never persist an empty fallback over an unreadable library.
            loadFailed = true
            return LibrarySnapshot(items: [], folders: [], views: [], playlists: [])
        }
        loadFailed = false
        let items = data.items.map { row in
            var item = MediaLibraryItem(url: Self.storedURL(row.url), title: row.title, artist: row.artist,
                                        album: row.album, trackNumber: row.trackNumber, genre: row.genre,
                                        year: row.year, comment: row.comment, isVideo: row.isVideo, modified: row.modified)
            item.length = row.length
            return item
        }
        let playlists = data.playlists.map { list in
            LibraryPlaylist(id: UUID(uuidString: list.id) ?? UUID(), name: list.name, tracks: list.tracks.map {
                TrackItem(url: Self.storedURL($0.url), title: $0.title, artist: $0.artist, duration: $0.duration)
            })
        }
        let views = data.views.map {
            LibraryView(id: UUID(uuidString: $0.id) ?? UUID(), name: $0.name, query: $0.query,
                        artistAlbumBrowser: $0.artistAlbumBrowser)
        }
        return LibrarySnapshot(items: items, folders: data.folders.map { URL(fileURLWithPath: $0) },
                               views: views, playlists: playlists)
    }

    @discardableResult
    public func saveLibrary(items: [MediaLibraryItem], folders: [URL], views: [LibraryView], playlists: [LibraryPlaylist]) -> Bool {
        snapshotLock.lock()
        defer { snapshotLock.unlock() }
        guard !isReadOnly, !loadFailed else { return false }
        let rows = items.map {
            Item(id: $0.id, url: Self.storageString($0.url), title: $0.title, artist: $0.artist, album: $0.album,
                 length: $0.length, trackNumber: $0.trackNumber, genre: $0.genre, year: $0.year,
                 comment: $0.comment, isVideo: $0.isVideo, modified: $0.modified)
        }
        let lists = playlists.map { list in
            Playlist(id: list.id.uuidString, name: list.name, tracks: list.tracks.map {
                Track(url: Self.storageString($0.url), title: $0.title, artist: $0.artist, duration: $0.duration)
            })
        }
        let storedViews = views.map {
            View(id: $0.id.uuidString, name: $0.name, query: $0.query, artistAlbumBrowser: $0.artistAlbumBrowser)
        }
        let snapshot = Snapshot(items: rows, folders: folders.map { $0.standardizedFileURL.path },
                                views: storedViews, playlists: lists)
        return call("save", snapshot, Bool.self) == true
    }

    @discardableResult
    public func replaceStations(_ stations: [RadioStation], forProvider providerId: String, updatedAt: Date = Date()) -> Bool {
        struct Replacement: Encodable {
            let provider: String
            let updated: Double
            let stations: [RadioStation]
        }
        return call("replace", Replacement(provider: providerId, updated: updatedAt.timeIntervalSince1970, stations: stations), Bool.self) == true
    }

    public func recordSourceError(_ message: String, forProvider providerId: String) {
        call("error", [providerId, message], Bool.self)
    }

    public func sourceMeta(for providerId: String) -> RadioSourceMeta? {
        struct Source: Decodable {
            let updated: Double
            let count: Int
            let error: String
        }
        guard let meta = call("meta", providerId, Source.self) else { return nil }
        return RadioSourceMeta(providerId: providerId, updatedAt: Date(timeIntervalSince1970: meta.updated),
                               stationCount: meta.count, lastError: meta.error)
    }

    func hasLanguages(forProvider providerId: String) -> Bool {
        call("languages", providerId, Bool.self) == true
    }

    public func queryStations(
        search: String = "",
        providers: [String] = [],
        favoritesOnly: Bool = false,
        genre: String = "",
        languages: [String] = [],
        bandwidth: RadioDirectory.Bandwidth = .any
    ) -> [RadioStation] {
        struct Filter: Encodable {
            let providers: [String]
            let favoritesOnly: Bool
            let genre: String
            let languages, unlabeled: [String]
            let min, max: Int?
            let search: String
        }
        let filter = Filter(providers: providers, favoritesOnly: favoritesOnly, genre: genre, languages: languages,
                            unlabeled: RadioProviderID.allCases.filter { !$0.reportsLanguage }.map(\.rawValue),
                            min: bandwidth.minBitrate, max: bandwidth.maxBitrate, search: search)
        return call("query", filter, [RadioStation].self) ?? []
    }

    public func radioGenres(providers: [String] = []) -> [String] {
        call("genres", providers, [String].self) ?? []
    }

    public func favoriteKeys() -> Set<String> {
        call("favorites", "", Set<String>.self) ?? []
    }

    public func setFavorite(providerId: String, stationId: String, isFavorite: Bool) {
        struct Favorite: Encodable {
            let provider, station: String
            let added: Double?
        }
        let favorite = Favorite(provider: providerId, station: stationId, added: isFavorite ? Date().timeIntervalSince1970 : nil)
        call("favorite", favorite, Bool.self)
    }

    private static func storageString(_ url: URL) -> String {
        url.isFileURL ? url.path : url.absoluteString
    }

    private static func storedURL(_ raw: String) -> URL {
        raw.contains("://") ? (URL(string: raw) ?? URL(fileURLWithPath: raw)) : URL(fileURLWithPath: raw)
    }
}
