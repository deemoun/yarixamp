import Foundation
import AVFoundation

enum Constants {
    static let windowID = "autotag"
    static let windowTitle = "Auto-Tag"
    static let windowHeight = 406
    static let userAgent = "YarixAmp-AutoTag/1.0 ( https://github.com/deemoun/yarixamp )"
    static let searchURL = "https://musicbrainz.org/ws/2/recording"
    static let resultLimit = 100 // a song has dozens of recordings (live, remasters); the canonical one is rarely first
    static let minScore = 80
    static let durationTolerance: TimeInterval = 3
    static let requestGap: TimeInterval = 1.1 // MusicBrainz allows one request a second
    static let retryDelay: TimeInterval = 3 // then 6, 9: MusicBrainz answers 503 while a client goes too fast
    static let attempts = 4
    static let requestTimeout: TimeInterval = 20
    /// A search answer of `resultLimit` recordings is well under a MB; past this the server is broken or hostile
    static let maxResponseBytes = 8 << 20
    static let maxFiles = 1000 // two lines a file within YarixAmp's 2,000-line limit
    static let lineLimit = 200
    static let redrawGap: TimeInterval = 0.5
    static let commandGap: TimeInterval = 0.1 // reread per file, under YarixAmp's 20 commands a second
    static let id3Padding = 2048
    static let flacPadding = 4096
    static let copyChunk = 1 << 20
    static let writable: Set<String> = ["mp3", "flac", "m4a"]
    static let vendor = "YarixAmp Auto-Tag"
}

struct Failure: LocalizedError {
    let message: String
    init(_ message: String) { self.message = message }
    var errorDescription: String? { message }
}

private final class Output: @unchecked Sendable {
    private let lock = NSLock()

    func send(_ object: [String: Any]) {
        guard JSONSerialization.isValidJSONObject(object),
              var data = try? JSONSerialization.data(withJSONObject: object, options: [.sortedKeys]) else { return }
        data.append(0x0a)
        lock.lock()
        FileHandle.standardOutput.write(data)
        lock.unlock()
    }
}

private func log(_ text: String) {
    FileHandle.standardError.write(Data("gen_autotag: \(text)\n".utf8))
}

// MARK: - Tags

struct Tags: Equatable {
    var title = ""
    var artist = ""
    var album = ""
    var year = ""
    var track = 0
    var total = 0

    var trackText: String { track > 0 ? (total > 0 ? "\(track)/\(total)" : "\(track)") : "" }

    var summary: String {
        var text = "\(artist) - \(title)"
        if !album.isEmpty { text += " · \(album)" }
        if !year.isEmpty { text += " (\(year))" }
        if track > 0 { text += " #\(track)" }
        return text
    }
}

// MARK: - MusicBrainz

enum MusicBrainz {
    struct Query: Equatable {
        let title: String
        let artist: String
        let duration: TimeInterval
    }

    /// From the playlist's artist and title; an untagged file by its name: "03 - Artist - Title.mp3" or yt-dlp's
    /// "Title (Artist) [id].mp3". Nil without an artist.
    static func query(title: String, artist: String, path: String, duration: TimeInterval) -> Query? {
        if !artist.isEmpty, !title.isEmpty { return Query(title: title, artist: artist, duration: duration) }
        var name = URL(fileURLWithPath: path).deletingPathExtension().lastPathComponent
        if let number = name.range(of: #"^\d{1,3}[\s._-]+"#, options: .regularExpression) { name.removeSubrange(number) }
        if let videoID = name.range(of: #"\s*\[[A-Za-z0-9_-]{11}\]$"#, options: .regularExpression) { name.removeSubrange(videoID) }
        let found: Query
        let parts = name.components(separatedBy: " - ")
        if parts.count >= 2 {
            found = Query(title: parts.dropFirst().joined(separator: " - ").trimmingCharacters(in: .whitespaces),
                          artist: parts[0].trimmingCharacters(in: .whitespaces), duration: duration)
        } else if let open = name.range(of: #"\([^()]+\)$"#, options: .regularExpression) {
            // "(Artist, words by X)": the artist is before the first comma; "(Live)" finds no such artist and stays untouched
            let credit = name[open].dropFirst().dropLast()
            found = Query(title: name[..<open.lowerBound].trimmingCharacters(in: .whitespaces),
                          artist: (credit.split(separator: ",").first.map(String.init) ?? "").trimmingCharacters(in: .whitespaces),
                          duration: duration)
        } else {
            return nil
        }
        return found.title.isEmpty || found.artist.isEmpty ? nil : found
    }

    static func request(_ query: Query) -> URLRequest {
        func phrase(_ text: String) -> String {
            "\"" + text.replacingOccurrences(of: "\\", with: "\\\\").replacingOccurrences(of: "\"", with: "\\\"") + "\""
        }
        var lucene = "recording:\(phrase(query.title)) AND artist:\(phrase(query.artist))"
        if query.duration > 0 {
            let milliseconds = Int(query.duration * 1000), tolerance = Int(Constants.durationTolerance * 1000)
            lucene += " AND dur:[\(milliseconds - tolerance) TO \(milliseconds + tolerance)]"
        }
        var components = URLComponents(string: Constants.searchURL)!
        components.queryItems = [
            URLQueryItem(name: "query", value: lucene),
            URLQueryItem(name: "fmt", value: "json"),
            URLQueryItem(name: "limit", value: "\(Constants.resultLimit)"),
        ]
        // URLComponents leaves "+" alone, and the server reads it as a space
        components.percentEncodedQuery = components.percentEncodedQuery?.replacingOccurrences(of: "+", with: "%2B")
        var request = URLRequest(url: components.url!, timeoutInterval: Constants.requestTimeout)
        request.setValue(Constants.userAgent, forHTTPHeaderField: "User-Agent")
        request.setValue("application/json", forHTTPHeaderField: "Accept")
        return request
    }

    /// Letters and digits only, case and accents folded, "(Remastered)" and "[Live]" parts dropped
    static func normalize(_ text: String) -> String {
        let plain = text.replacingOccurrences(of: #"\([^)]*\)|\[[^\]]*\]"#, with: "", options: .regularExpression)
            .folding(options: [.caseInsensitive, .diacriticInsensitive], locale: nil)
        return String(plain.filter { $0.isLetter || $0.isNumber })
    }

    /// Release kinds for `pick`, lower first; an unofficial release comes after every official one
    private enum Rank {
        static let album = 0
        static let singleOrEP = 1
        static let secondaryType = 2 // compilation, soundtrack, remix...
        static let otherType = 3
        static let live = 4
        static let unofficial = 10
        static let noRelease = 99 // a recording on no release at all: only when nothing else matches
        static let undated = "9999" // after every real date
    }

    /// The best release of the recordings that match title, artist and length: an official studio album first, then
    /// singles and EPs, compilations, live; of those the recording on the most releases (the well-known one, not a
    /// compilation's copy), then the earliest. Nil when nothing matches for sure.
    static func pick(_ data: Data, for query: Query) -> Tags? {
        guard let root = try? JSONSerialization.jsonObject(with: data) as? [String: Any],
              let recordings = root["recordings"] as? [[String: Any]] else { return nil }
        let wantedTitle = normalize(query.title)
        let wantedArtist = normalize(query.artist)
        var best: (rank: (Int, Int, String), tags: Tags)?
        for recording in recordings {
            guard ((recording["score"] as? NSNumber)?.intValue ?? 0) >= Constants.minScore,
                  let title = recording["title"] as? String, normalize(title) == wantedTitle else { continue }
            let artist = (recording["artist-credit"] as? [[String: Any]] ?? [])
                .map { ($0["name"] as? String ?? "") + ($0["joinphrase"] as? String ?? "") }.joined()
            let foundArtist = normalize(artist)
            guard !foundArtist.isEmpty, foundArtist.contains(wantedArtist) || wantedArtist.contains(foundArtist) else { continue }
            if query.duration > 0, let length = (recording["length"] as? NSNumber)?.doubleValue,
               abs(length / 1000 - query.duration) > Constants.durationTolerance { continue }
            let releases = recording["releases"] as? [[String: Any]] ?? []
            if releases.isEmpty, best == nil { best = ((Rank.noRelease, 0, ""), Tags(title: title, artist: artist)) }
            for release in releases {
                let group = release["release-group"] as? [String: Any]
                let primary = group?["primary-type"] as? String
                let secondary = group?["secondary-types"] as? [String] ?? []
                var kind = release["status"] as? String == "Official" ? 0 : Rank.unofficial
                if secondary.isEmpty {
                    kind += primary == "Album" ? Rank.album : (primary == "Single" || primary == "EP") ? Rank.singleOrEP : Rank.otherType
                } else {
                    kind += secondary.contains("Live") ? Rank.live : Rank.secondaryType
                }
                let date = release["date"] as? String ?? ""
                let medium = (release["media"] as? [[String: Any]])?.first
                let offset = (medium?["track-offset"] as? NSNumber)?.intValue
                let tags = Tags(title: title, artist: artist, album: release["title"] as? String ?? "",
                                year: String(date.prefix(4)), track: offset.map { $0 + 1 } ?? 0,
                                total: (medium?["track-count"] as? NSNumber)?.intValue ?? 0)
                let rank = (kind, -releases.count, date.isEmpty ? Rank.undated : date)
                if best.map({ rank < $0.rank }) ?? true { best = (rank, tags) }
            }
        }
        return best?.tags
    }

    /// `session.data(for:)` that gives up past `maxResponseBytes`
    private static func read(_ session: URLSession, _ request: URLRequest) async throws -> (Data, URLResponse) {
        let (bytes, response) = try await session.bytes(for: request)
        defer { bytes.task.cancel() }
        let tooBig = Failure("MusicBrainz's answer is too big")
        guard response.expectedContentLength <= Int64(Constants.maxResponseBytes) else { throw tooBig }
        var data = Data()
        for try await byte in bytes {
            guard data.count < Constants.maxResponseBytes else { throw tooBig }
            data.append(byte)
        }
        return (data, response)
    }

    static func lookup(_ query: Query) async throws -> Tags? {
        let session = URLSession(configuration: .ephemeral)
        for attempt in 1...Constants.attempts {
            let (data, response) = try await read(session, request(query))
            let http = response as? HTTPURLResponse
            let code = http?.statusCode ?? 0
            if code == 503, attempt < Constants.attempts { // busy or too fast: again, a little later each time
                let asked = http?.value(forHTTPHeaderField: "Retry-After").flatMap(TimeInterval.init) ?? 0
                try await Task.sleep(for: .seconds(max(asked, Constants.retryDelay * Double(attempt))))
                continue
            }
            guard code == 200 else { throw Failure("MusicBrainz answered \(code)") }
            return pick(data, for: query)
        }
        throw Failure("MusicBrainz is busy")
    }
}

// MARK: - Plug-in

private final class AutoTagPlugin: @unchecked Sendable {
    struct Entry {
        let path: String
        let title: String
        let artist: String
        let duration: TimeInterval
    }

    enum Result {
        case found(Tags, checked: Bool)
        case none(String)
        case written
        case failed(String)
    }

    enum Work { case lookingUp, applying }

    private let output = Output()
    private let queue = DispatchQueue(label: "YarixAmpAutoTag")
    private var offline = true
    private var entries: [Entry] = []
    private var results: [String: Result] = [:]
    private var lineEntries: [Int] = []
    private var work: Work?
    private var task: Task<Void, Never>?
    private var status = ""
    private var lastDraw: TimeInterval = 0

    func run() {
        while let line = readLine() {
            guard let data = line.data(using: .utf8),
                  let event = try? JSONSerialization.jsonObject(with: data) as? [String: Any],
                  let name = event["event"] as? String else { continue }
            if name == "quit" { break }
            queue.sync { handle(name, event) }
        }
        exit(0)
    }

    private func handle(_ name: String, _ event: [String: Any]) {
        switch name {
        case "hello":
            offline = event["offline"] as? Bool ?? true
            output.send(["cmd": "window", "id": Constants.windowID, "title": Constants.windowTitle, "height": Constants.windowHeight])
            output.send(["cmd": "window_controls", "window": Constants.windowID, "controls": [
                ["id": "lookup", "type": "button", "text": "Look up"],
                ["id": "apply", "type": "button", "text": "Apply", "enabled": false],
                ["id": "all", "type": "check", "text": "All", "value": true],
                ["id": "status", "type": "label", "text": "", "bar": "bottom"],
            ]])
        case "settings":
            offline = event["offline"] as? Bool ?? true
            if offline && work == .lookingUp { task?.cancel() }
        case "playlist":
            readPlaylist(event["tracks"] as? [[String: Any]] ?? [])
            if work == nil {
                // Files that left the playlist leave their results; "Wrote 12 files." outlives the rereads it caused
                let paths = Set(entries.map(\.path))
                results = results.filter { paths.contains($0.key) }
                if results.isEmpty { setStatus(idleStatus) }
                updateControls()
            }
            draw(force: true)
        case "window_shown":
            draw(force: true)
        case "window_click":
            guard work == nil, let line = (event["line"] as? NSNumber)?.intValue, lineEntries.indices.contains(line) else { return }
            let path = entries[lineEntries[line]].path
            guard case .found(let tags, let checked)? = results[path] else { return }
            results[path] = .found(tags, checked: !checked)
            draw(force: true)
            updateControls()
        case "window_control":
            control(event["id"] as? String ?? "", values: event["values"] as? [String: Any] ?? [:])
        default:
            break
        }
    }

    private func control(_ id: String, values: [String: Any]) {
        switch id {
        case "lookup" where work == .lookingUp:
            task?.cancel()
        case "lookup" where work == nil:
            startLookup()
        case "apply" where work == nil:
            startApply()
        case "all" where work == nil:
            let on = values["all"] as? Bool ?? true
            for (path, result) in results { if case .found(let tags, _) = result { results[path] = .found(tags, checked: on) } }
            draw(force: true)
            updateControls()
        default:
            break
        }
    }

    /// Local MP3, FLAC and M4A files of the playlist, each once; a file that several entries play (a CUE image) is left out
    private func readPlaylist(_ tracks: [[String: Any]]) {
        var counts: [String: Int] = [:]
        for track in tracks { if let file = track["file"] as? String { counts[file, default: 0] += 1 } }
        var seen = Set<String>()
        entries = tracks.compactMap { track in
            guard track["stream"] as? Bool == false, let file = track["file"] as? String, track["url"] as? String == file,
                  counts[file] == 1, Constants.writable.contains(URL(fileURLWithPath: file).pathExtension.lowercased()),
                  seen.insert(file).inserted else { return nil }
            return Entry(path: file, title: track["title"] as? String ?? "", artist: track["artist"] as? String ?? "",
                         duration: (track["duration"] as? NSNumber)?.doubleValue ?? 0)
        }
        entries = Array(entries.prefix(Constants.maxFiles))
    }

    private var idleStatus: String {
        entries.isEmpty ? "No MP3, FLAC or M4A files in the playlist." : "\(entries.count) files. Look up asks MusicBrainz."
    }

    private func lines() -> [String] {
        lineEntries = []
        var lines: [String] = []
        func add(_ text: String, _ entry: Int) {
            lines.append(String(text.prefix(Constants.lineLimit)))
            lineEntries.append(entry)
        }
        for (index, entry) in entries.enumerated() {
            let name = entry.artist.isEmpty ? entry.title : "\(entry.artist) - \(entry.title)"
            switch results[entry.path] {
            case .found(let tags, let checked)?:
                add("\(checked ? "[x]" : "[  ]") \(name)", index)
                add("      → \(tags.summary)", index)
            case .none(let reason)?:
                add("      \(name)", index)
                add("      \(reason)", index)
            case .written?:
                add("      \(name)", index)
                add("      tags written", index)
            case .failed(let message)?:
                add("      \(name)", index)
                add("      not written: \(message)", index)
            case nil:
                add("      \(name)", index)
            }
        }
        return lines
    }

    /// Lines and status; while working at most every `redrawGap`, so YarixAmp's command limit is never reached
    private func draw(force: Bool = false) {
        let now = ProcessInfo.processInfo.systemUptime
        guard force || now - lastDraw >= Constants.redrawGap else { return }
        lastDraw = now
        output.send(["cmd": "window_lines", "window": Constants.windowID, "lines": lines()])
        output.send(["cmd": "window_set", "window": Constants.windowID, "id": "status", "text": status])
    }

    private func setStatus(_ text: String) {
        status = text
    }

    private var checkedCount: Int {
        results.values.filter { if case .found(_, true) = $0 { true } else { false } }.count
    }

    private func updateControls() {
        output.send(["cmd": "window_set", "window": Constants.windowID, "id": "lookup",
                     "text": work == .lookingUp ? "Stop" : "Look up", "enabled": work != .applying])
        output.send(["cmd": "window_set", "window": Constants.windowID, "id": "apply", "enabled": work == nil && checkedCount > 0])
        output.send(["cmd": "window_set", "window": Constants.windowID, "id": "all", "enabled": work == nil])
    }

    private func startLookup() {
        guard !offline else {
            setStatus("Internet is off in Preferences.")
            draw(force: true)
            return
        }
        guard !entries.isEmpty else { return }
        let todo = Self.toLookUp(entries, results: results)
        for entry in todo { results[entry.path] = nil }
        work = .lookingUp
        updateControls()
        task = Task.detached { [self] in
            var asked = false
            for (number, entry) in todo.enumerated() {
                if Task.isCancelled { break }
                queue.sync {
                    setStatus("Looking up \(number + 1) of \(todo.count)...")
                    draw()
                }
                let result: Result
                if let query = MusicBrainz.query(title: entry.title, artist: entry.artist, path: entry.path, duration: entry.duration) {
                    if asked { try? await Task.sleep(for: .seconds(Constants.requestGap)) }
                    if Task.isCancelled { break }
                    asked = true
                    do {
                        result = try await MusicBrainz.lookup(query).map { .found($0, checked: true) } ?? .none("no match")
                    } catch {
                        if Task.isCancelled { break }
                        log("\(entry.path): \(error.localizedDescription)")
                        result = .none("lookup failed")
                    }
                } else {
                    result = .none("no artist to search by")
                }
                queue.sync { results[entry.path] = result }
            }
            queue.sync {
                let found = results.values.filter { if case .found = $0 { true } else { false } }.count
                work = nil
                task = nil
                setStatus(found == 0 ? "Nothing found." : "Found \(found) of \(entries.count). Click a line to skip it.")
                draw(force: true)
                updateControls()
            }
        }
    }

    /// Look up again keeps what it found or wrote and asks only for the rest (MusicBrainz often answers 503);
    /// with nothing left it starts over
    static func toLookUp(_ entries: [Entry], results: [String: Result]) -> [Entry] {
        let rest = entries.filter { entry in
            switch results[entry.path] {
            case .found?, .written?: false
            default: true
            }
        }
        return rest.isEmpty ? entries : rest
    }

    private func startApply() {
        let todo = entries.compactMap { entry -> (String, Tags)? in
            guard case .found(let tags, true)? = results[entry.path] else { return nil }
            return (entry.path, tags)
        }
        guard !todo.isEmpty else { return }
        work = .applying
        updateControls()
        task = Task.detached { [self] in
            var failed = 0
            for (number, (path, tags)) in todo.enumerated() {
                var result = Result.written
                do {
                    try await TagWriter.write(tags, to: URL(fileURLWithPath: path))
                } catch {
                    log("\(path): \(error.localizedDescription)")
                    result = .failed(error.localizedDescription)
                    failed += 1
                }
                queue.sync {
                    results[path] = result
                    if case .written = result { output.send(["cmd": "reread", "url": path]) }
                    setStatus("Writing \(number + 1) of \(todo.count)...")
                    draw()
                }
                try? await Task.sleep(for: .seconds(Constants.commandGap))
            }
            queue.sync {
                work = nil
                task = nil
                let written = todo.count - failed
                setStatus(failed == 0 ? "Wrote \(written) \(written == 1 ? "file" : "files")." : "Wrote \(written), \(failed) failed.")
                draw(force: true)
                updateControls()
            }
        }
    }
}

// MARK: - Self-test

private func selfTest() async {
    func check(_ condition: Bool, _ what: String) {
        guard !condition else { return }
        FileHandle.standardError.write(Data("gen_autotag selftest FAILED: \(what)\n".utf8))
        exit(1)
    }
    let query = MusicBrainz.query(title: "03 - Daft Punk - One More Time", artist: "", path: "/m/03 - Daft Punk - One More Time.mp3", duration: 320)
    check(query == MusicBrainz.Query(title: "One More Time", artist: "Daft Punk", duration: 320), "a file name gives artist and title")
    check(MusicBrainz.query(title: "track01", artist: "", path: "/m/track01.mp3", duration: 0) == nil, "no artist, no lookup")
    check(MusicBrainz.query(title: "", artist: "", path: "/m/Холодно (Океан Ельзи) [-t-LNYyJ360].mp3", duration: 180)
          == MusicBrainz.Query(title: "Холодно", artist: "Океан Ельзи", duration: 180), "a yt-dlp name gives title and artist")
    check(MusicBrainz.query(title: "", artist: "", path: "/m/Песня (Кино, сл. В. Цой).mp3", duration: 0)
          == MusicBrainz.Query(title: "Песня", artist: "Кино", duration: 0), "the artist is before the comma")
    check(MusicBrainz.query(title: "", artist: "", path: "/m/Daft Punk - One More Time [A1b2C3d4E5f].mp3", duration: 0)
          == MusicBrainz.Query(title: "One More Time", artist: "Daft Punk", duration: 0), "a video id goes from a dash name too")
    check(MusicBrainz.query(title: "", artist: "", path: "/m/(Intro).mp3", duration: 0) == nil, "brackets alone have no title")

    let files = ["/m/a.mp3", "/m/b.mp3", "/m/c.mp3", "/m/d.mp3"].map { AutoTagPlugin.Entry(path: $0, title: "", artist: "", duration: 0) }
    let earlier: [String: AutoTagPlugin.Result] = ["/m/a.mp3": .found(Tags(title: "A", artist: "X"), checked: false),
                                                   "/m/b.mp3": .none("lookup failed"), "/m/c.mp3": .written]
    check(AutoTagPlugin.toLookUp(files, results: earlier).map(\.path) == ["/m/b.mp3", "/m/d.mp3"],
          "Look up again asks only for files without a match")
    check(AutoTagPlugin.toLookUp(Array(files.prefix(1)), results: earlier).map(\.path) == ["/m/a.mp3"],
          "with everything found, Look up starts over")
    check(MusicBrainz.request(MusicBrainz.Query(title: "A+B", artist: "C", duration: 0)).url!.absoluteString.contains("A%2BB"),
          "a plus sign stays a plus sign")
    check(MusicBrainz.request(query!).url!.absoluteString.contains("dur:%5B317000%20TO%20323000%5D"), "the length narrows the search")

    // A live recording; the studio one on its album, a single and a compilation; a compilation's own copy on an earlier
    // "album"; one of a wrong length
    let answer = """
    {"recordings":[
     {"score":100,"title":"One More Time (Live)","length":330000,"artist-credit":[{"name":"Daft Punk","joinphrase":""}],
      "releases":[{"title":"Alive 2007","status":"Official","date":"2007-11-19","release-group":{"primary-type":"Album","secondary-types":["Live"]},"media":[{"track-offset":5,"track-count":12}]}]},
     {"score":98,"title":"One More Time","length":320357,"artist-credit":[{"name":"Daft Punk","joinphrase":""}],
      "releases":[{"title":"One More Time","status":"Official","date":"2000-11-13","release-group":{"primary-type":"Single"},"media":[{"track-offset":0,"track-count":3}]},
                  {"title":"Musique Vol. 1","status":"Official","date":"2006-04-03","release-group":{"primary-type":"Album","secondary-types":["Compilation"]},"media":[{"track-offset":10,"track-count":15}]},
                  {"title":"Discovery","status":"Official","date":"2001-03-12","release-group":{"primary-type":"Album"},"media":[{"track-offset":0,"track-count":14}]}]},
     {"score":100,"title":"One More Time","length":320000,"artist-credit":[{"name":"Daft Punk","joinphrase":""}],
      "releases":[{"title":"Essentials","status":"Official","date":"2000","release-group":{"primary-type":"Album"},"media":[{"track-offset":4,"track-count":20}]}]},
     {"score":95,"title":"One More Time","length":200000,"artist-credit":[{"name":"Daft Punk","joinphrase":""}],
      "releases":[{"title":"Edit","status":"Official","date":"1999","release-group":{"primary-type":"Album"},"media":[{"track-offset":0,"track-count":1}]}]}]}
    """
    let picked = MusicBrainz.pick(Data(answer.utf8), for: query!)
    check(picked == Tags(title: "One More Time", artist: "Daft Punk", album: "Discovery", year: "2001", track: 1, total: 14),
          "the studio album of the recording of this length (\(String(describing: picked)))")
    check(MusicBrainz.pick(Data(answer.utf8), for: MusicBrainz.Query(title: "One More Time", artist: "Justice", duration: 320)) == nil,
          "another artist matches nothing")

    let folder = FileManager.default.temporaryDirectory.appendingPathComponent("gen_autotag-selftest-\(UUID().uuidString)")
    try? FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
    defer { try? FileManager.default.removeItem(at: folder) }
    let tags = Tags(title: "Один раз", artist: "Daft Punk", album: "Discovery", year: "2001", track: 1, total: 14)
    func frames(_ url: URL) -> [String: String] {
        guard let handle = try? FileHandle(forReadingFrom: url), let tag = try? ID3.read(handle) else { return [:] }
        return Dictionary(tag.frames.map { ($0.id, $0.id.hasPrefix("T") ? ID3.text($0.raw) : "\($0.raw.count)") }) { $1 }
    }

    // MP3 without a tag: a new one in front, the audio and the ID3v1 tag at the end after it
    let audio = [UInt8](repeating: 0x55, count: 5000)
    var v1 = [UInt8](repeating: 0, count: 128)
    v1.replaceSubrange(0..<3, with: Array("TAG".utf8))
    let bare = folder.appendingPathComponent("bare.mp3")
    FileManager.default.createFile(atPath: bare.path, contents: Data(audio + v1))
    do { try await TagWriter.write(tags, to: bare) } catch { check(false, "MP3 without a tag: \(error)") }
    var written = frames(bare)
    check(written["TIT2"] == "Один раз" && written["TPE1"] == "Daft Punk" && written["TALB"] == "Discovery"
          && written["TYER"] == "2001" && written["TRCK"] == "1/14", "MP3: a new ID3v2.3 tag (\(written))")
    let bareData = [UInt8](try! Data(contentsOf: bare))
    check(Array(bareData.suffix(128 + audio.count).prefix(audio.count)) == audio, "MP3: the audio is untouched")
    check(String(decoding: bareData.suffix(128)[bareData.count - 128 + 33..<bareData.count - 128 + 42], as: UTF8.self) == "Daft Punk"
          && bareData[bareData.count - 2] == 1, "MP3: the ID3v1 tag follows")

    // MP3 with a tag and padding: written in place, a comment frame stays, the file keeps its size
    let comment = ID3.frame("TXXX", "replaygain", version: 3)
    let old = ID3.frame("TIT2", "Old", version: 3) + comment
    let tagged = folder.appendingPathComponent("tagged.mp3")
    let header: [UInt8] = [0x49, 0x44, 0x33, 3, 0, 0] + ID3.syncsafeBytes(old.count + 1000)
    FileManager.default.createFile(atPath: tagged.path, contents: Data(header + old + [UInt8](repeating: 0, count: 1000) + audio))
    do { try await TagWriter.write(tags, to: tagged) } catch { check(false, "MP3 with a tag: \(error)") }
    written = frames(tagged)
    check(written["TIT2"] == "Один раз" && written["TXXX"] == "replaygain", "MP3: names replaced, other frames kept (\(written))")
    let taggedData = [UInt8](try! Data(contentsOf: tagged))
    check(taggedData.count == header.count + old.count + 1000 + audio.count && Array(taggedData.suffix(audio.count)) == audio,
          "MP3: written in the padding, the audio where it was")

    // FLAC and M4A made by afconvert from a second of tone
    let wav = folder.appendingPathComponent("tone.wav")
    let format = AVAudioFormat(standardFormatWithSampleRate: 44100, channels: 2)!
    let buffer = AVAudioPCMBuffer(pcmFormat: format, frameCapacity: 44100)!
    buffer.frameLength = 44100
    for frame in 0..<44100 { for channel in 0..<2 { buffer.floatChannelData![channel][frame] = Float(sin(Double(frame) * 0.06)) * 0.3 } }
    do {
        let file = try AVAudioFile(forWriting: wav, settings: format.settings)
        try file.write(from: buffer)
    } catch { check(false, "a WAV to convert: \(error)") }
    func convert(_ name: String, _ arguments: [String]) -> URL {
        let url = folder.appendingPathComponent(name)
        let process = Process()
        process.executableURL = URL(fileURLWithPath: "/usr/bin/afconvert")
        process.arguments = arguments + [wav.path, url.path]
        try? process.run()
        process.waitUntilExit()
        check(process.terminationStatus == 0, "afconvert made \(name)")
        return url
    }
    func frames(of url: URL) -> AVAudioFramePosition { (try? AVAudioFile(forReading: url))?.length ?? -1 }

    let flac = convert("tone.flac", ["-f", "flac", "-d", "flac"])
    let flacFrames = frames(of: flac)
    do { try await TagWriter.write(tags, to: flac) } catch { check(false, "FLAC: \(error)") }
    do { try await TagWriter.write(Tags(title: "Again", artist: "Daft Punk"), to: flac) } catch { check(false, "FLAC again: \(error)") }
    let flacHandle = try! FileHandle(forReadingFrom: flac)
    let flacBlocks = try? FLAC.blocks(flacHandle)
    let flacComments = flacBlocks?.blocks.first { $0.type == 4 }.flatMap { try? FLAC.comments($0.body).items } ?? []
    check(flacComments.contains("TITLE=Again") && !flacComments.contains("TITLE=Один раз") && flacComments.contains("ALBUM=Discovery")
          && flacComments.contains("TRACKTOTAL=14"), "FLAC: comments replaced, the rest kept (\(flacComments))")
    check(frames(of: flac) == flacFrames && flacFrames > 0, "FLAC: still plays, as long as before")

    let m4a = convert("tone.m4a", ["-f", "m4af", "-d", "aac"])
    let m4aFrames = frames(of: m4a)
    do { try await TagWriter.write(tags, to: m4a) } catch { check(false, "M4A: \(error)") }
    let metadata = (try? await AVURLAsset(url: m4a).load(.metadata)) ?? []
    var values: [String: String] = [:]
    for item in metadata {
        guard let id = item.identifier else { continue }
        let text = try? await item.load(.stringValue)
        let data = try? await item.load(.dataValue)
        values[id.rawValue] = text ?? data.map { "\([UInt8]($0))" }
    }
    check(values[AVMetadataIdentifier.iTunesMetadataSongName.rawValue] == "Один раз"
          && values[AVMetadataIdentifier.iTunesMetadataAlbum.rawValue] == "Discovery"
          && values[AVMetadataIdentifier.iTunesMetadataTrackNumber.rawValue] == "[0, 0, 0, 1, 0, 14, 0, 0]", "M4A: iTunes tags (\(values))")
    check(abs(frames(of: m4a) - m4aFrames) < 4096 && m4aFrames > 0, "M4A: still plays, as long as before")
    check((try? FileManager.default.contentsOfDirectory(atPath: folder.path).filter { $0.hasPrefix(".") }) == [], "no copies left behind")
    FileHandle.standardError.write(Data("gen_autotag selftest passed\n".utf8))
}

@main
enum Main {
    static func main() {
        if CommandLine.arguments.contains("--selftest") {
            let done = DispatchSemaphore(value: 0)
            Task.detached {
                await selfTest()
                done.signal()
            }
            done.wait()
        } else {
            AutoTagPlugin().run()
        }
    }
}
