import CryptoKit
import Foundation
import Security

let pluginID = "com.yarixamp.plugin.plex"
typealias JSON = [String: Any]

struct PlexError: LocalizedError, Equatable {
    let message: String
    var errorDescription: String? { message }

    static let signedOut = PlexError(message: "Sign in first: Preferences, Plug-ins, General Purpose, Configure")
    static let expired = PlexError(message: "Plex sign-in is no longer valid: sign in again in Configure")
    static let offline = PlexError(message: "YarixAmp is offline")
    static let notFound = PlexError(message: "Not found on the Plex server")
    static let unreachable = PlexError(message: "Can't reach the Plex server")
    static let badReply = PlexError(message: "Not a Plex reply")

    /// For the user: never the address, which a system error can carry
    static func describe(_ error: Error) -> String {
        (error as? PlexError ?? (error is DecodingError ? badReply : unreachable)).message
    }
}

// MARK: What Plex sends

struct PlexFolder: Decodable {
    let ratingKey: String
    let title: String
    var year: Int?
}

/// A library (Plex calls it a section); audiobooks are often a second one with music in it
struct PlexLibrary: Decodable {
    let key: String
    let title: String
    let type: String
}

struct PlexTrack: Decodable {
    struct Version: Decodable { var Part: [File]? }
    struct File: Decodable { let key: String }

    let ratingKey: String
    let title: String
    /// The track's own artist, when it differs from the album's (compilations)
    var originalTitle: String?
    var grandparentTitle: String?
    var parentTitle: String?
    /// Milliseconds
    var duration: Double?
    var thumb: String?
    var parentThumb: String?
    var Media: [Version]?

    /// The file's path on the server: "/library/parts/12/1600000000/file.flac"
    var partKey: String? { Media?.first?.Part?.first?.key }
}

/// What File info shows besides the track. Apart from PlexTrack, so an odd value here can't stop playback
struct PlexDetails: Decodable {
    struct Tag: Decodable { let tag: String }
    struct Version: Decodable {
        var bitrate: Int?
        var audioChannels: Int?
        var audioCodec: String?
        var Part: [File]?
    }
    struct File: Decodable {
        var file: String?
        var size: Int?
        var Stream: [AudioStream]?
    }
    struct AudioStream: Decodable {
        var streamType: Int?
        var samplingRate: Int?
    }
    var index: Int?
    var parentIndex: Int?
    var parentYear: Int?
    var Genre: [Tag]?
    var Media: [Version]?
}

/// A server the account can use, as plex.tv lists it
struct PlexDevice: Decodable {
    struct Connection: Decodable {
        let uri: String
        var relay: Bool?
    }
    let name: String
    let clientIdentifier: String
    let provides: String
    var owned: Bool?
    var accessToken: String?
    var connections: [Connection]?

    /// Only HTTPS, so the token never travels in clear text; no relays, whose bandwidth is limited
    var addresses: [String] {
        (connections ?? []).filter { $0.relay != true && $0.uri.lowercased().hasPrefix("https://") }.map(\.uri)
    }
}

// MARK: The sign-in

/// Everything the plug-in remembers, in the login Keychain only: never in a setting, a playlist entry or the log
struct Login: Codable, Equatable {
    /// How plex.tv knows this Mac
    let clientID: String
    /// The token for plex.tv
    let account: String
    /// The token for the server
    let token: String
    let serverID: String
    let serverName: String
    var addresses: [String]

    /// Names the server in playlist entries: ids repeat between servers
    var scope: String { SHA256.hash(data: Data(serverID.utf8)).prefix(8).map { String(format: "%02x", $0) }.joined() }

    /// Checks use an item of their own, so they never read the user's
    static var service = ProcessInfo.processInfo.environment["YARIXAMP_PLEX_KEYCHAIN"] ?? pluginID
    private static var item: [CFString: Any] {
        [kSecClass: kSecClassGenericPassword, kSecAttrService: service, kSecAttrAccount: "login"]
    }

    static func load() throws -> Login? {
        var query = item
        query[kSecReturnData] = true
        var found: CFTypeRef?
        let status = SecItemCopyMatching(query as CFDictionary, &found)
        if status == errSecItemNotFound { return nil }
        try check(status)
        return try (found as? Data).map { try JSONDecoder().decode(Login.self, from: $0) }
    }

    func save() throws {
        let data = try JSONEncoder().encode(self)
        var status = SecItemUpdate(Self.item as CFDictionary, [kSecValueData: data] as CFDictionary)
        if status == errSecItemNotFound {
            var new = Self.item
            new[kSecValueData] = data
            status = SecItemAdd(new as CFDictionary, nil)
        }
        try Self.check(status)
    }

    static func remove() throws {
        let status = SecItemDelete(item as CFDictionary)
        if status != errSecItemNotFound { try check(status) }
    }

    private static func check(_ status: OSStatus) throws {
        guard status == errSecSuccess else { throw PlexError(message: "The Keychain isn't available (\(status))") }
    }
}

// MARK: Requests

/// A redirect would take the token's header to another address
private final class NoRedirects: NSObject, URLSessionTaskDelegate {
    func urlSession(_ session: URLSession, task: URLSessionTask, willPerformHTTPRedirection response: HTTPURLResponse,
                    newRequest request: URLRequest, completionHandler: @escaping (URLRequest?) -> Void) {
        completionHandler(nil)
    }
}

enum Web {
    static let replyLimit = 16 << 20
    /// Tests answer the requests themselves
    static var protocols: [AnyClass]?
    static let session: URLSession = {
        let configuration = URLSessionConfiguration.ephemeral
        configuration.urlCache = nil
        configuration.httpCookieStorage = nil
        // YarixAmp waits 10 s for an answer, and another address may have to be tried
        configuration.timeoutIntervalForRequest = 5
        if let protocols { configuration.protocolClasses = protocols }
        return URLSession(configuration: configuration, delegate: NoRedirects(), delegateQueue: nil)
    }()

    /// The token goes in a header, so it can't end up in a log or an error that shows the address
    static func request(_ address: String, clientID: String, token: String? = nil) throws -> URLRequest {
        guard let url = URL(string: address), url.scheme?.lowercased() == "https" else { throw PlexError.badReply }
        var request = URLRequest(url: url)
        request.setValue("application/json", forHTTPHeaderField: "Accept")
        request.setValue("YarixAmp", forHTTPHeaderField: "X-Plex-Product")
        request.setValue(clientID, forHTTPHeaderField: "X-Plex-Client-Identifier")
        request.setValue(token, forHTTPHeaderField: "X-Plex-Token")
        return request
    }

    static func open(_ request: URLRequest) async throws -> (URLSession.AsyncBytes, HTTPURLResponse) {
        let (bytes, response) = try await session.bytes(for: request)
        guard let http = response as? HTTPURLResponse else { throw PlexError.badReply }
        switch http.statusCode {
        case 200..<300: return (bytes, http)
        case 401: throw PlexError.expired
        case 404: throw PlexError.notFound
        case let code: throw PlexError(message: "The Plex server answered HTTP \(code)")
        }
    }

    static func read(_ bytes: URLSession.AsyncBytes, limit: Int = replyLimit) async throws -> Data {
        var data = Data()
        for try await byte in bytes {
            guard data.count < limit else { throw PlexError(message: "The Plex server's answer is too long") }
            data.append(byte)
        }
        return data
    }

    static func json<T: Decodable>(_ request: URLRequest) async throws -> T {
        try JSONDecoder().decode(T.self, from: try await read(try await open(request).0))
    }

    static func path(_ path: String, _ query: KeyValuePairs<String, String>) -> String {
        var components = URLComponents()
        components.queryItems = query.map { URLQueryItem(name: $0.key, value: $0.value) }
        // "+" would be read as a space
        return path + "?" + (components.percentEncodedQuery ?? "").replacingOccurrences(of: "+", with: "%2B")
    }
}

// MARK: plex.tv

enum Account {
    static let api = "https://plex.tv/api/v2"

    private struct Pin: Decodable {
        let id: Int
        let code: String
        var authToken: String?
    }

    /// Plex's page where the user allows YarixAmp; the password is typed there, never in YarixAmp
    static func signInPage(code: String, clientID: String) -> URL? {
        URL(string: Web.path("https://app.plex.tv/auth#", ["clientID": clientID, "code": code, "context[device][product]": "YarixAmp"]))
    }

    /// Opens Plex's page, waits until the user signs in there, and finds the account's server
    @MainActor
    static func signIn(clientID: String, poll: Duration = .seconds(1), attempts: Int = 600, open: (URL) -> Void) async throws -> Login {
        var create = try Web.request(api + "/pins?strong=true", clientID: clientID)
        create.httpMethod = "POST"
        let pin: Pin = try await Web.json(create)
        guard let page = signInPage(code: pin.code, clientID: clientID) else { throw PlexError.badReply }
        open(page)
        for _ in 0..<attempts {
            try await Task.sleep(for: poll)
            do {
                let answer: Pin = try await Web.json(Web.request(api + "/pins/\(pin.id)", clientID: clientID))
                guard let account = answer.authToken, !account.isEmpty else { continue }
                let server = try pick(try await devices(account: account, clientID: clientID))
                return Login(clientID: clientID, account: account, token: try token(for: server, account: account),
                             serverID: server.clientIdentifier, serverName: server.name, addresses: server.addresses)
            } catch let error as URLError where error.code != .cancelled {
                // A moment without network while the user is in the browser: ask again
            }
        }
        throw PlexError(message: "Nobody signed in: try again")
    }

    /// The account's own token opens everything it has: never for someone else's server
    static func token(for server: PlexDevice, account: String) throws -> String {
        if let token = server.accessToken, !token.isEmpty { return token }
        guard server.owned == true else { throw PlexError(message: "\(server.name) gave no access to this account") }
        return account
    }

    static func devices(account: String, clientID: String) async throws -> [PlexDevice] {
        try await Web.json(Web.request(api + "/resources?includeHttps=1", clientID: clientID, token: account))
    }

    /// The account's own server, else one shared with it; `id`: the one signed in to.
    /// shortcut: the first one only, let the user choose in Configure if someone has several
    static func pick(_ devices: [PlexDevice], id: String? = nil) throws -> PlexDevice {
        let servers = devices.filter { $0.provides.split(separator: ",").contains("server") && (id == nil || $0.clientIdentifier == id) }
        guard let server = servers.first(where: { $0.owned == true }) ?? servers.first else {
            throw PlexError(message: "No Plex Media Server on this account")
        }
        return server
    }
}

// MARK: The server

@MainActor
final class PlexServer {
    private(set) var login: Login
    /// The address that works from here: the local one at home, the public one away
    private var current: String?
    private var search: Task<String, Error>?
    private var closed = false
    var offline = false

    init(_ login: Login) { self.login = login }

    /// Signed out: nothing more is asked or saved
    func close() {
        closed = true
        search?.cancel()
    }

    /// `failed`: that one stopped answering, look again. Callers at the same time share one search.
    private func address(failed: String? = nil) async throws -> String {
        guard !closed else { throw PlexError.signedOut }
        guard !offline else { throw PlexError.offline }
        if let current, current != failed { return current }
        if let search { return try await search.value }
        current = nil
        let task = Task { try await find() }
        search = task
        defer { search = nil }
        let found = try await task.value
        current = found
        return found
    }

    /// The addresses known from last time, then those plex.tv gives now (the home's public address may have changed)
    private func find() async throws -> String {
        if let found = await firstAnswering(login.addresses) { return found }
        let device = try Account.pick(try await Account.devices(account: login.account, clientID: login.clientID), id: login.serverID)
        guard !closed else { throw PlexError.signedOut }
        if device.addresses != login.addresses {
            login.addresses = device.addresses
            do { try login.save() } catch { note("Couldn't save the server's new addresses: \(PlexError.describe(error))") }
        }
        guard let found = await firstAnswering(device.addresses) else { throw PlexError.unreachable }
        return found
    }

    /// All asked at once, without the token: the first that answers as this server is the nearest
    private func firstAnswering(_ addresses: [String]) async -> String? {
        struct Identity: Decodable {
            struct Container: Decodable { let machineIdentifier: String }
            let MediaContainer: Container
        }
        let login = login
        return await withTaskGroup(of: String?.self) { group in
            for address in addresses {
                group.addTask {
                    guard var request = try? Web.request(address + "/identity", clientID: login.clientID) else { return nil }
                    request.timeoutInterval = 3
                    guard let identity: Identity = try? await Web.json(request),
                          identity.MediaContainer.machineIdentifier == login.serverID else { return nil }
                    return address
                }
            }
            for await found in group {
                if let found { group.cancelAll(); return found }
            }
            return nil
        }
    }

    /// When the address stops answering (the Mac went from home to another network), the server is looked for
    /// again and asked once more
    func open(_ target: String, method: String = "GET", headers: [String: String] = [:]) async throws -> (URLSession.AsyncBytes, HTTPURLResponse) {
        func ask(_ address: String) async throws -> (URLSession.AsyncBytes, HTTPURLResponse) {
            var request = try Web.request(address + target, clientID: login.clientID, token: login.token)
            request.httpMethod = method
            for (name, value) in headers { request.setValue(value, forHTTPHeaderField: name) }
            return try await Web.open(request)
        }
        let address = try await address()
        do { return try await ask(address) } catch let error as URLError where error.code != .cancelled {
            return try await ask(try await self.address(failed: address))
        }
    }

    // MARK: Lists

    nonisolated static let pageSize = 500
    /// As many as YarixAmp takes; also ends a list whose server repeats itself
    static let listLimit = 10_000
    static let searchLimit = 500

    private struct Reply<Item: Decodable>: Decodable {
        struct Container: Decodable {
            var totalSize: Int?
            var Metadata: [Item]?
            var Directory: [Item]?
        }
        let MediaContainer: Container
    }

    private func page<Item: Decodable>(_ path: String, _ offset: Int, size: Int = pageSize) async throws -> (items: [Item], more: Bool) {
        let separator = path.contains("?") ? "&" : "?"
        let target = path + separator + "X-Plex-Container-Start=\(offset)&X-Plex-Container-Size=\(size)"
        let reply = try JSONDecoder().decode(Reply<Item>.self, from: try await Web.read(try await open(target).0)).MediaContainer
        let items = reply.Metadata ?? reply.Directory ?? []
        // Without a total the server sent the whole list at once
        return (items, !items.isEmpty && offset + items.count < reply.totalSize ?? 0)
    }

    private func all<Item: Decodable>(_ path: String) async throws -> [Item] {
        var items: [Item] = []
        while true {
            let page: (items: [Item], more: Bool) = try await page(path, items.count)
            items += page.items
            if !page.more || items.count >= Self.listLimit { return items }
            try Task.checkCancellation()
        }
    }

    private func libraries() async throws -> [PlexLibrary] {
        let all: [PlexLibrary] = try await all("/library/sections")
        return all.filter { $0.type == "artist" }
    }

    /// A folder's items: `lib/<library>` has artists, `artist/<library>/<id>` albums, `album/<id>` and `list/<id>` tracks
    func browse(_ folder: String, offset: Int) async throws -> (items: [JSON], more: Bool) {
        if folder.isEmpty {
            async let libraries = libraries()
            async let playlists: [PlexFolder] = all("/playlists?playlistType=audio")
            return (try await libraries.map { try Self.folder("lib", $0.key, $0.title) }
                + (try await playlists.map { try Self.folder("list", $0.ratingKey, $0.title) }), false)
        }
        let parts = folder.split(separator: "/", omittingEmptySubsequences: false).map(String.init)
        // Folder ids come back from outside: only numbers reach the server's paths
        guard parts.count > 1, parts.dropFirst().allSatisfy(Self.isID) else { throw PlexError.notFound }
        switch (parts[0], parts.count) {
        case ("lib", 2):
            let page: (items: [PlexFolder], more: Bool) = try await page("/library/sections/\(parts[1])/all?type=8", offset)
            return (try page.items.map { try Self.folder("artist/\(parts[1])", $0.ratingKey, $0.title) }, page.more)
        case ("artist", 3):
            // Asked from the library, not from the artist's children: those leave out some albums
            let path = "/library/sections/\(parts[1])/all?type=9&artist.id=\(parts[2])&sort=year,titleSort"
            let page: (items: [PlexFolder], more: Bool) = try await page(path, offset)
            return (try page.items.map { try Self.folder("album", $0.ratingKey, $0.title + ($0.year.map { " (\($0))" } ?? "")) }, page.more)
        case ("album", 2), ("list", 2):
            let path = parts[0] == "album" ? "/library/metadata/\(parts[1])/children" : "/playlists/\(parts[1])/items"
            let page: (items: [PlexTrack], more: Bool) = try await page(path, offset)
            return (try page.items.map(item), page.more)
        default: throw PlexError.notFound
        }
    }

    /// Tracks of every music library whose title, artist or album has the text, in Plex's filter syntax
    func search(_ text: String) async throws -> [JSON] {
        var found: [PlexTrack] = []
        for library in try await libraries() where found.count < Self.searchLimit && Self.isID(library.key) {
            let path = Web.path("/library/sections/\(library.key)/all", [
                "type": "10", "push": "1", "artist.title": text, "or": "1", "album.title": text, "or": "1", "track.title": text, "pop": "1"])
            found += try await page(path, 0, size: Self.searchLimit - found.count).items
        }
        return try found.map(item)
    }

    static func isID(_ text: String) -> Bool { !text.isEmpty && text.utf8.allSatisfy { (48...57).contains($0) } }

    private static func folder(_ kind: String, _ id: String, _ title: String) throws -> JSON {
        guard isID(id) else { throw PlexError.badReply }
        return ["folder": "\(kind)/\(id)", "title": title.isEmpty ? "Untitled" : String(title.prefix(200))]
    }

    // MARK: Tracks

    private func item(_ track: PlexTrack) throws -> JSON {
        guard Self.isID(track.ratingKey) else { throw PlexError.badReply }
        func text(_ value: String?) -> String { String((value ?? "").prefix(200)) }
        return ["url": "plugin://\(pluginID)/\(login.scope)/\(track.ratingKey)", "title": text(track.title),
                "artist": text(track.originalTitle ?? track.grandparentTitle), "album": text(track.parentTitle),
                "duration": min(max(0, track.duration ?? 0) / 1000, 1_000_000)]
    }

    /// Types Core Audio plays from a server; YarixAmp would play anything else as a radio station, over and over
    static let types: Set = ["mp3", "mp2", "m4a", "m4b", "mp4", "aac", "flac", "wav", "aif", "aiff", "aifc", "caf"]

    /// The path of the track behind a playlist entry, which may come from anyone's playlist
    private func path(_ entry: String) throws -> String {
        let start = "plugin://\(pluginID)/"
        let parts = entry.dropFirst(start.count).split(separator: "/", omittingEmptySubsequences: false).map(String.init)
        guard entry.hasPrefix(start), parts.count == 2, Self.isID(parts[1]) else { throw PlexError.notFound }
        guard parts[0] == login.scope else { throw PlexError(message: "This track is on another Plex server") }
        return "/library/metadata/\(parts[1])"
    }

    /// What `track_info` answers, all but the cover's address, and the track
    func info(_ entry: String) async throws -> (fields: JSON, track: PlexTrack) {
        let data = try await Web.read(try await open(try path(entry)).0)
        guard let track = try JSONDecoder().decode(Reply<PlexTrack>.self, from: data).MediaContainer.Metadata?.first else { throw PlexError.notFound }
        var fields = try item(track)
        fields["url"] = nil
        guard let more = try? JSONDecoder().decode(Reply<PlexDetails>.self, from: data).MediaContainer.Metadata?.first else { return (fields, track) }
        let version = more.Media?.first, file = version?.Part?.first
        let numbers = ["track": more.index, "disc": more.parentIndex, "year": more.parentYear, "bitrate": version?.bitrate,
                       "channels": version?.audioChannels, "size": file?.size,
                       "sampleRate": file?.Stream?.first { $0.streamType == 2 }?.samplingRate] // 2: audio
        for case let (name, value?) in numbers where value > 0 { fields[name] = value }
        for case let (name, value?) in ["genre": more.Genre?.first?.tag, "format": version?.audioCodec?.uppercased()] { fields[name] = String(value.prefix(200)) }
        if let path = file?.file { fields["path"] = String(path.prefix(1000)) }
        return (fields, track)
    }

    /// The track to play
    func track(_ entry: String) async throws -> PlexTrack {
        let found: (items: [PlexTrack], more: Bool) = try await page(try path(entry), 0)
        guard let track = found.items.first, let key = track.partKey, key.hasPrefix("/library/parts/") else { throw PlexError.notFound }
        let type = (key as NSString).pathExtension.lowercased()
        guard Self.types.contains(type) else { throw PlexError(message: "Can't play \(type.uppercased()) files from Plex") }
        return track
    }

    /// The path of a track's cover, else its album's, at a size that's enough for the Album Art window at 200%
    static func cover(_ track: PlexTrack) -> String? {
        (track.thumb ?? track.parentThumb).map { Web.path("/photo/:/transcode", ["width": "600", "height": "600", "url": $0]) }
    }
}

/// For the plug-in's log: never an address or a token
func note(_ text: String) { FileHandle.standardError.write(Data((text + "\n").utf8)) }
