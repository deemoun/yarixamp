import Foundation

/// A made-up plex.tv and two addresses of one server, answering inside this process
private final class FakePlex: URLProtocol {
    static var requests: [URLRequest] = []
    static var dead: Set<String> = []
    static var signedIn = false
    static let lock = NSLock()
    static let audio = Data((0..<200_000).map { UInt8(truncatingIfNeeded: $0 &* 31) })
    static let cover = Data([0xFF, 0xD8, 0xFF, 0xE0, 1, 2, 3])
    static let devices = """
    [{"name":"TV","clientIdentifier":"tv","provides":"client,player","owned":true,"connections":[]},
     {"name":"Friend","clientIdentifier":"friend","provides":"server","owned":false,"connections":[]},
     {"name":"Home","clientIdentifier":"home1","provides":"server","owned":true,"accessToken":"server-token","connections":[
       {"uri":"https://home.test:32400","local":true,"relay":false},{"uri":"http://192.0.2.5:32400","local":true,"relay":false},
       {"uri":"https://away.test:32400","local":false,"relay":false},{"uri":"https://relay.test","local":false,"relay":true}]}]
    """
    static let track = #"{"ratingKey":"42","title":"Группа крови","grandparentTitle":"Кино","parentTitle":"Album","duration":3500,"parentThumb":"/library/metadata/7/thumb/1","index":1,"parentIndex":2,"parentYear":1988,"Genre":[{"tag":"Rock"}],"Media":[{"bitrate":912,"audioChannels":2,"audioCodec":"flac","Part":[{"key":"/library/parts/9/16/file.FLAC","file":"/music/file.flac","size":200000,"Stream":[{"streamType":4},{"streamType":2,"samplingRate":48000}]}]}]}"#
    static let guest = #"{"ratingKey":"43","title":"Duet","originalTitle":"Guest","grandparentTitle":"Various Artists","Media":[{"Part":[{"key":"/library/parts/10/16/file.ogg"}]}]}"#

    override class func canInit(with request: URLRequest) -> Bool { true }
    override class func canonicalRequest(for request: URLRequest) -> URLRequest { request }
    override func stopLoading() {}

    override func startLoading() {
        let url = request.url!
        let (isDead, isSignedIn) = Self.lock.withLock {
            Self.requests.append(request)
            return (Self.dead.contains(url.host!), Self.signedIn)
        }
        if isDead { client?.urlProtocol(self, didFailWithError: URLError(.timedOut)); return }
        func list(_ items: String, total: Int) -> Data { Data(#"{"MediaContainer":{"totalSize":\#(total),"Metadata":[\#(items)]}}"#.utf8) }
        let start = URLComponents(url: url, resolvingAgainstBaseURL: false)!.queryItems?.first { $0.name == "X-Plex-Container-Start" }?.value
        let query = url.query ?? ""
        var status = 200, headers: [String: String] = [:], body = Data()
        switch url.path {
        case "/api/v2/pins": body = Data(#"{"id":5,"code":"c0de","authToken":null}"#.utf8)
        case "/api/v2/pins/5":
            body = Data(#"{"id":5,"code":"c0de","authToken":\#(isSignedIn ? #""account-token""# : "null")}"#.utf8)
            Self.lock.withLock { Self.signedIn = true }
        case "/api/v2/resources": body = Data(Self.devices.utf8)
        case "/identity": body = Data(#"{"MediaContainer":{"machineIdentifier":"home1"}}"#.utf8)
        case "/library/sections":
            body = Data(#"{"MediaContainer":{"Directory":[{"key":"1","title":"Movies","type":"movie"},{"key":"3","title":"Music","type":"artist"}]}}"#.utf8)
        case "/library/sections/3/all" where query.contains("type=8"):
            body = list(start == "0" ? #"{"ratingKey":"1","title":"Antígona"}"# : #"{"ratingKey":"2","title":"Кино"}"#, total: 2)
        case "/library/sections/3/all" where query.contains("type=9"): body = list(#"{"ratingKey":"7","title":"Album","year":1988}"#, total: 1)
        case "/library/sections/3/all": body = list(Self.track, total: 1)
        case "/library/metadata/7/children": body = list(Self.track + "," + Self.guest, total: 2)
        case "/library/metadata/42": body = list(Self.track, total: 1)
        case "/library/metadata/43": body = list(Self.guest, total: 1)
        case "/playlists": body = list(#"{"ratingKey":"90","title":"Дорога"}"#, total: 1)
        case "/playlists/90/items": body = list(Self.guest + "," + Self.track, total: 2)
        case "/photo/:/transcode": body = Self.cover
        case "/library/metadata/302": (status, headers) = (302, ["Location": "https://elsewhere.test/"])
        case "/library/parts/9/16/file.FLAC":
            body = Self.audio
            headers = ["Content-Type": "audio/flac", "Accept-Ranges": "bytes"]
            if let range = request.value(forHTTPHeaderField: "Range") {
                let ends = range.dropFirst("bytes=".count).split(separator: "-").compactMap { Int($0) }
                let last = ends.count > 1 ? ends[1] : body.count - 1
                headers["Content-Range"] = "bytes \(ends[0])-\(last)/\(body.count)"
                (status, body) = (206, body.subdata(in: ends[0]..<(last + 1)))
            }
        default: status = 404
        }
        headers["Content-Length"] = String(body.count)
        client?.urlProtocol(self, didReceive: HTTPURLResponse(url: url, statusCode: status, httpVersion: "HTTP/1.1", headerFields: headers)!, cacheStoragePolicy: .notAllowed)
        client?.urlProtocol(self, didLoad: body)
        client?.urlProtocolDidFinishLoading(self)
    }
}

@main @MainActor
struct Checks {
    static func expect(_ condition: Bool, _ what: String, line: Int = #line) {
        guard !condition else { return }
        print("FAILED at line \(line): \(what)")
        try? Login.remove()
        exit(1)
    }

    static func failure(_ work: () async throws -> Void) async -> String {
        do { try await work(); return "" } catch { return PlexError.describe(error) }
    }

    static func main() async throws {
        Web.protocols = [FakePlex.self]
        // An item of the test's own, first of all: a failed check removes it
        Login.service = "\(pluginID).checks.\(UUID().uuidString)"
        defer { try? Login.remove() }

        // Sign-in: the page opens, then plex.tv is asked until the user allowed it
        var opened: URL?
        let login = try await Account.signIn(clientID: "mac", poll: .milliseconds(1)) { opened = $0 }
        expect(opened!.absoluteString.hasPrefix("https://app.plex.tv/auth#?clientID=mac&code=c0de&"), "Plex's own page: \(opened!)")
        expect(login.account == "account-token" && login.token == "server-token" && login.serverName == "Home", "The user's own server, not a shared one or a player")
        expect(login.addresses == ["https://home.test:32400", "https://away.test:32400"], "HTTPS only, no relay")
        let devices = try JSONDecoder().decode([PlexDevice].self, from: Data(FakePlex.devices.utf8))
        expect(try Account.pick(devices, id: "friend").name == "Friend", "The server signed in to, by its id")
        expect((try? Account.pick([devices[0]])) == nil, "An account without a server: an error")

        expect((try? Account.token(for: devices[1], account: "account-token")) == nil, "The account's token never goes to a friend's server")

        // The Keychain
        expect(try Login.load() == nil, "Nothing saved yet")
        try login.save()
        expect(try Login.load() == login, "Saved and read back")

        // The Library
        let server = PlexServer(login)
        let top = try await server.browse("", offset: 0)
        expect(top.items.compactMap { $0["folder"] as? String } == ["lib/3", "list/90"] && !top.more, "Music libraries, then playlists")
        let first = try await server.browse("lib/3", offset: 0), second = try await server.browse("lib/3", offset: 1)
        expect(first.more && !second.more && second.items[0]["folder"] as? String == "artist/3/2", "Artists, page by page")
        expect(try await server.browse("artist/3/2", offset: 0).items[0]["title"] as? String == "Album (1988)", "Albums with their year")
        let tracks = try await server.browse("album/7", offset: 0).items
        expect(tracks.map { $0["artist"] as? String } == ["Кино", "Guest"], "A compilation's track has its own artist")
        let entry = tracks[0]["url"] as! String
        expect(entry == "plugin://\(pluginID)/\(login.scope)/42" && tracks[0]["duration"] as? Double == 3.5, "The entry names the track only")
        expect(try await server.browse("list/90", offset: 0).items.map { $0["title"] as? String } == ["Duet", "Группа крови"], "A playlist's own order")
        expect(try await server.search("a+b & кино").count == 1, "Search")
        expect(FakePlex.requests.last!.url!.query!.contains("artist.title=a%2Bb%20%26%20"), "The text escaped, + too")

        // Folder ids and entries come back from outside
        for bad in ["lib", "lib/", "lib/3/../../prefs", "lib/3?x=1", "album/٣", "nowhere/1", "/", "artist/3"] {
            expect(await failure { _ = try await server.browse(bad, offset: 0) } == PlexError.notFound.message, "Not a folder: \(bad)")
        }
        for bad in ["", "/", "/..%2Fprefs", "/42?x=1", "/42/children", "/42.flac"] {
            expect(await failure { _ = try await server.track("plugin://\(pluginID)/\(login.scope)\(bad)") } == PlexError.notFound.message, "Not a track: \(bad)")
        }
        expect(await failure { _ = try await server.track("plugin://\(pluginID)/0011223344556677/42") }.contains("another Plex server"), "Ids repeat between servers")
        expect(await failure { _ = try await server.track(tracks[1]["url"] as! String) } == "Can't play OGG files from Plex", "A type YarixAmp would play as radio")
        expect(await failure { _ = try await server.open("/library/metadata/302") }.contains("302"), "A redirect isn't followed")
        expect(!FakePlex.requests.contains { $0.url!.host == "elsewhere.test" }, "So the token stays with the server")

        // Playing: YarixAmp gets an address on this Mac
        let relay = Relay()
        let answer = try await relay.add(try await server.track(entry), on: server)
        let stream = answer["stream"] as! String, art = answer["art"] as! String
        expect(stream.hasPrefix("http://127.0.0.1:") && stream.hasSuffix("/audio.flac") && !"\(answer)".contains("token"), "No token in it: \(answer)")
        func get(_ address: String, range: String? = nil, method: String = "GET") async throws -> (Data, HTTPURLResponse) {
            var request = URLRequest(url: URL(string: address)!, cachePolicy: .reloadIgnoringLocalCacheData)
            request.httpMethod = method
            request.setValue(range, forHTTPHeaderField: "Range")
            let (data, response) = try await URLSession.shared.data(for: request)
            return (data, response as! HTTPURLResponse)
        }
        let whole = try await get(stream)
        expect(whole.0 == FakePlex.audio && whole.1.statusCode == 200 && whole.1.mimeType == "audio/flac", "The whole file")
        let part = try await get(stream, range: "bytes=70000-199999")
        expect(part.0 == FakePlex.audio.subdata(in: 70_000..<200_000) && part.1.statusCode == 206
            && part.1.value(forHTTPHeaderField: "Content-Range") == "bytes 70000-199999/200000", "A part, for seeking")
        let rest = try await get(stream, range: "bytes=199990-")
        expect(rest.0 == FakePlex.audio.suffix(10), "An open-ended part")
        let cover = try await get(art)
        expect(cover.0 == FakePlex.cover, "The album's cover when the track has none")
        for bad in [stream + "x", art + "/../audio.flac", String(stream.prefix { $0 != "a" }) + "/"] {
            expect(try await get(bad).1.statusCode == 404, "Nothing else is served: \(bad)")
        }

        // File info
        let info = try await server.info(entry)
        let expected: JSON = ["title": "Группа крови", "artist": "Кино", "album": "Album", "duration": 3.5, "track": 1, "disc": 2, "year": 1988, "genre": "Rock",
                              "format": "FLAC", "bitrate": 912, "channels": 2, "size": 200_000, "sampleRate": 48000, "path": "/music/file.flac"]
        expect(info.fields as NSDictionary == expected as NSDictionary, "What the server knows: \(info.fields)")
        expect(try await server.info(tracks[1]["url"] as! String).fields["size"] == nil, "What it doesn't is left out")
        for _ in 0..<6 {
            let art = try await relay.cover(info.track, on: server)!
            expect(try await get(art).0 == FakePlex.cover, "Its cover")
            expect(try await get(art.replacingOccurrences(of: "/cover", with: "/audio.")).1.statusCode == 404, "And nothing to play")
        }
        expect(try await get(stream, range: "bytes=0-9").0.count == 10, "The playing track is still served after six looks")

        // The Mac moved to another network: the address in use stops answering, another one takes over
        let used = FakePlex.requests.last { $0.url!.path.hasPrefix("/library/parts/") }!.url!.host!
        FakePlex.lock.withLock { FakePlex.dead = [used] }
        expect(try await get(stream, range: "bytes=0-9").0 == FakePlex.audio.prefix(10), "The playing track goes on")
        FakePlex.lock.withLock { FakePlex.dead = ["home.test", "away.test"] }
        expect(await failure { _ = try await server.browse("", offset: 0) } == PlexError.unreachable.message, "No address answers")
        expect(try await get(stream).1.statusCode == 502, "And the stream says so")
        FakePlex.lock.withLock { FakePlex.dead = [] }

        // An old address from last time: plex.tv knows the new ones
        var old = login
        old.addresses = ["https://old.test"]
        FakePlex.lock.withLock { FakePlex.dead = ["old.test"] }
        let moved = PlexServer(old)
        _ = try await moved.browse("", offset: 0)
        expect(try moved.login.addresses == login.addresses && Login.load() == moved.login, "The new addresses, saved")
        moved.close()
        expect(await failure { _ = try await moved.browse("", offset: 0) } == PlexError.signedOut.message, "Signed out: nothing is asked")

        server.offline = true
        let asked = FakePlex.requests.count
        expect(await failure { _ = try await server.browse("", offset: 0) } == PlexError.offline.message && FakePlex.requests.count == asked, "Offline: nothing is asked")

        relay.stop()
        expect((try? await get(stream)) == nil, "Nor served")

        for request in FakePlex.requests {
            let token = request.value(forHTTPHeaderField: "X-Plex-Token"), host = request.url!.host!
            expect(!request.url!.absoluteString.contains("-token"), "No token in an address")
            expect(request.url!.path != "/identity" || token == nil, "Looking for the server sends no token")
            expect(token != "server-token" || ["home.test", "away.test"].contains(host), "The server's token goes to the server only")
            expect(token != "account-token" || host == "plex.tv", "The account's token goes to plex.tv only")
        }
        print("Plex sign-in, Keychain, browsing, search, entries, relay and address checks passed")
    }
}
