import Foundation
import YarixAmpCore

/// Compiled once per saved view or search, then borrowed for each row.
public final class LibraryQuery {
    private let handle: OpaquePointer
    private let search: Bool

    public struct QueryError: Error, CustomStringConvertible {
        public let description: String
    }

    private init(_ text: String, search: Bool) throws {
        var error = YarixAmpBuffer()
        guard !text.utf8.contains(0), let handle = yarixamp_query(text, search, &error) else {
            let message = error.copiedData().flatMap { try? JSONDecoder().decode(String.self, from: $0) }
            throw QueryError(description: message ?? "Invalid query")
        }
        self.handle = handle
        self.search = search
    }

    deinit { yarixamp_query_free(handle) }

    public static func parse(_ text: String) throws -> LibraryQuery {
        try LibraryQuery(text, search: false)
    }

    static func filter(_ items: [MediaLibraryItem], search: String) -> [MediaLibraryItem] {
        guard !search.allSatisfy(\.isWhitespace) else { return items }
        guard let query = try? LibraryQuery(search, search: true) else { return [] }
        return items.filter(query.matches)
    }

    public func matches(_ item: MediaLibraryItem) -> Bool {
        let filename = search ? item.url.lastPathComponent : (item.url.isFileURL ? item.url.path : item.url.absoluteString)
        return yarixamp_matches(handle, filename, item.artist, item.title, item.album, item.genre,
                                item.year, item.comment, item.length, Int64(item.trackNumber), item.isVideo)
    }
}
