import Foundation

// Radio Recorder: saves the radio stream YarixAmp plays to files, one file per song (like Streamripper for Winamp).
// It opens its own connection to the station and splits where that stream's ICY title changes (where the station
// sends none, at YarixAmp's `track` event).

private enum Constants {
    static let defaultFolder = "~/Music/YarixAmp Radio"
    /// What YarixAmp's player sends to SHOUTcast / Icecast servers, so stations treat the recorder the same way
    static let userAgent = "WinampMPEG/2.9"
    static let requestTimeout: TimeInterval = 15
    /// A station's server that fails (HTTP 5xx, a dropped connection) is tried again this many times, this far apart
    static let retries = 3
    static let retryDelay: TimeInterval = 2
    /// A station whose title doesn't change (or that sends none) gets a new file this often
    static let maxFileDuration: TimeInterval = 3600
    /// Stream Content-Type → saved file's extension
    static let extensions = ["audio/mpeg": "mp3", "audio/mp3": "mp3", "audio/aac": "aac", "audio/aacp": "aac",
                             "audio/x-aac": "aac", "audio/ogg": "ogg", "application/ogg": "ogg", "audio/opus": "opus",
                             "audio/flac": "flac"]
    static let fallbackExtension = "mp3"
    /// Playlists and HLS can't be saved as one byte stream
    static let unrecordableTypes = ["mpegurl", "scpls", "x-mpequrl", "text/", "application/json"]
    /// Characters Finder won't take in a file name
    static let unsafeNameCharacters = CharacterSet(charactersIn: "/:\\").union(.controlCharacters).union(.newlines)
    static let nameLimit = 120
    /// How far into a stream to look for the first audio frame header
    static let sniffBytes = 4096
    static let timestampFormat = "yyyy-MM-dd HH.mm.ss"
    static let skinCapability = "window.skin"
    static let skinWindow = "@skin"
    /// The display's clock ticks this often, only while recording with the window open
    static let displayTick: TimeInterval = 1
}

private struct Settings {
    var folder = Constants.defaultFolder
    var split = true
    /// REC in the window: off keeps the plug-in on without recording
    var record = true
    var offline = true

    mutating func update(from event: [String: Any]) {
        if let offline = event["offline"] as? Bool { self.offline = offline }
        guard let values = event["settings"] as? [String: Any] else { return }
        if let folder = values["folder"] as? String { self.folder = folder }
        if let split = values["split"] as? Bool { self.split = split }
        if let record = values["record"] as? Bool { self.record = record }
    }

    var folderURL: URL {
        let path = folder.trimmingCharacters(in: .whitespaces)
        return URL(fileURLWithPath: ((path.isEmpty ? Constants.defaultFolder : path) as NSString).expandingTildeInPath, isDirectory: true)
    }
}

private final class Recorder: NSObject, URLSessionDataDelegate {
    private let queue = DispatchQueue(label: "YarixAmpRadioRecorder")
    private lazy var session: URLSession = {
        let operations = OperationQueue()
        operations.underlyingQueue = queue
        operations.maxConcurrentOperationCount = 1
        return URLSession(configuration: .ephemeral, delegate: self, delegateQueue: operations)
    }()
    private var settings = Settings()
    private var playing = false
    private var streamURL: String?
    private var station = ""
    /// "Artist - Title" of the song playing now; nil until the station reports one
    private var song: String?
    private var task: URLSessionDataTask?
    private var fileExtension = Constants.fallbackExtension
    private var file: FileHandle?
    private var fileURL: URL?
    private var fileBytes = 0
    private var fileStarted = Date()
    /// The connection's first bytes were checked for MP3 vs AAC
    private var sniffed = false
    /// Reconnects left before the station's audio comes through again
    private var retriesLeft = Constants.retries
    /// The station's `icy-metaint`: its own song titles come every this many audio bytes (0: none, YarixAmp's are used)
    private var metaInterval = 0
    private var audioLeft = 0
    /// Bytes of the title block still to come; -1: its length byte is next
    private var metaLeft = -1
    private var metadata = Data()
    /// YarixAmp draws our skinned window (0.16+), whether it is open, the display's clock and what it shows now
    private var hasSkin = false
    private var windowVisible = false
    private var ticker: DispatchSourceTimer?
    private var shown: [String: String] = [:]
    /// Why this station isn't being recorded (HLS, an HTTP error), for the display; cleared by the next station
    private var failure: String?

    func run() {
        while let line = readLine() {
            guard let data = line.data(using: .utf8),
                  let event = try? JSONSerialization.jsonObject(with: data) as? [String: Any] else { continue }
            if !queue.sync(execute: { handle(event) }) { break }
        }
        queue.sync { stop() }
    }

    private func handle(_ event: [String: Any]) -> Bool {
        switch event["event"] as? String {
        case "hello", "settings":
            if event["event"] as? String == "hello" {
                hasSkin = (event["supports"] as? [String])?.contains(Constants.skinCapability) == true
            }
            // SPLIT SONGS applies from the next song change (or the hourly cut): the file being written goes on
            settings.update(from: event)
            if settings.offline || !settings.record { stop() }
            startIfNeeded()
        case "track":
            track(event)
        case "state":
            playing = event["state"] as? String == "playing"
            playing ? startIfNeeded() : stop()
        case "window_shown", "window_hidden":
            guard event["window"] as? String == Constants.skinWindow else { break }
            windowVisible = event["event"] as? String == "window_shown"
        case "quit":
            return false
        default:
            break
        }
        refreshDisplay()
        return true
    }

    private func track(_ event: [String: Any]) {
        guard event["stream"] as? Bool == true, let url = event["url"] as? String else {
            stop()
            streamURL = nil
            return
        }
        let title = event["title"] as? String ?? ""
        let artist = event["artist"] as? String ?? ""
        if url != streamURL {
            // A station's first `track` carries its playlist title (the station name); songs come after
            stop()
            streamURL = url
            failure = nil
            retriesLeft = Constants.retries
            // A link added by hand has its file name as the title ("144", "stream128"): the station's own name comes later
            let link = URL(string: url)
            station = title.isEmpty || title == url || title == link?.lastPathComponent ? "" : title
            song = nil
            startIfNeeded()
            return
        }
        // A station that sends its titles in its own stream is split there, at the exact byte (YarixAmp shows them later,
        // when the audio buffered before them has played)
        guard metaInterval == 0, !title.isEmpty else { return }
        songChanged(artist.isEmpty ? title : "\(artist) - \(title)")
    }

    private func songChanged(_ next: String) {
        guard !next.isEmpty, next != song else { return }
        let first = song == nil
        song = next
        refreshDisplay()
        guard settings.split else { return }
        // What came before the station's first title is the start of that song: the file takes its name
        first ? renameFile(to: next) : reopenFile()
    }

    private func startIfNeeded() {
        guard playing, settings.record, !settings.offline, task == nil, let streamURL, let url = URL(string: streamURL),
              ["http", "https"].contains(url.scheme?.lowercased() ?? "") else { return }
        var request = URLRequest(url: url)
        request.timeoutInterval = Constants.requestTimeout
        request.setValue(Constants.userAgent, forHTTPHeaderField: "User-Agent")
        request.setValue("1", forHTTPHeaderField: "Icy-MetaData")
        let task = session.dataTask(with: request)
        self.task = task
        sniffed = false
        task.resume()
    }

    private func retry() {
        guard retriesLeft > 0 else { return }
        retriesLeft -= 1
        let url = streamURL
        queue.asyncAfter(deadline: .now() + Constants.retryDelay) { [self] in
            if streamURL == url { startIfNeeded() }
        }
    }

    private func stop() {
        task?.cancel()
        task = nil
        closeFile()
    }

    // MARK: The window's display

    /// The song being recorded (or the station, or where files go) over what the recorder is doing
    static func displayLines(record: Bool, offline: Bool, recording: Bool, stream: Bool, song: String?, station: String,
                             folder: String, seconds: Int, bytes: Int, failure: String? = nil) -> (top: String, bottom: String) {
        let top = song ?? (station.isEmpty ? folder : station)
        if !record { return (folder, "STANDBY · PRESS REC TO RECORD") }
        if offline { return (folder, "OFFLINE: NOT RECORDING") }
        guard recording else { return (stream ? top : folder, stream ? failure ?? "CONNECTING…" : "READY: PLAY A RADIO STATION") }
        let size = ByteCountFormatter.string(fromByteCount: Int64(bytes), countStyle: .file)
        return (top, String(format: "REC  %d:%02d  ·  %@", seconds / 60, seconds % 60, size))
    }

    /// Sends what changed; the clock runs only while there's something to count and someone to see it
    private func refreshDisplay() {
        guard hasSkin else { return }
        let lines = Self.displayLines(record: settings.record, offline: settings.offline, recording: file != nil,
                                      stream: streamURL != nil && playing, song: song, station: station,
                                      folder: settings.folder, seconds: Int(Date().timeIntervalSince(fileStarted)), bytes: fileBytes,
                                      failure: failure)
        for (id, text) in [("song", lines.top), ("info", lines.bottom)] where shown[id] != text {
            shown[id] = text
            send(["cmd": "skin_text", "id": id, "text": text])
        }
        let counting = windowVisible && file != nil
        if counting, ticker == nil {
            let ticker = DispatchSource.makeTimerSource(queue: queue)
            ticker.schedule(deadline: .now() + Constants.displayTick, repeating: Constants.displayTick)
            ticker.setEventHandler { [weak self] in self?.refreshDisplay() }
            self.ticker = ticker
            ticker.resume()
        } else if !counting, let ticker {
            ticker.cancel()
            self.ticker = nil
        }
    }

    private func send(_ command: [String: Any]) {
        guard var data = try? JSONSerialization.data(withJSONObject: command, options: [.sortedKeys]) else { return }
        data.append(0x0a)
        FileHandle.standardOutput.write(data)
    }

    // MARK: Files

    /// `timestamped`: named by the station and time, not the song (an hour went by with no new title)
    private func reopenFile(timestamped: Bool = false) {
        guard file != nil else { return }
        closeFile()
        openFile(timestamped: timestamped)
    }

    private func openFile(timestamped: Bool = false) {
        let folder = settings.folderURL.appendingPathComponent(Self.safeName(station), isDirectory: true)
        let stamp = DateFormatter()
        stamp.dateFormat = Constants.timestampFormat
        let base = (settings.split && !timestamped ? song : nil) ?? "\(station) \(stamp.string(from: Date()))"
        do {
            try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
            let url = Self.freeURL(in: folder, name: Self.safeName(base), ext: fileExtension)
            guard FileManager.default.createFile(atPath: url.path, contents: nil) else { throw CocoaError(.fileWriteUnknown) }
            file = try FileHandle(forWritingTo: url)
            fileURL = url
            fileBytes = 0
            fileStarted = Date()
            refreshDisplay()
        } catch {
            log("can't write to \(folder.path): \(error.localizedDescription)")
            stop()
        }
    }

    private func renameFile(to name: String) {
        guard let fileURL else { return }
        // The open handle follows the file: writing goes on into the renamed one
        let renamed = Self.freeURL(in: fileURL.deletingLastPathComponent(), name: Self.safeName(name), ext: fileExtension)
        if (try? FileManager.default.moveItem(at: fileURL, to: renamed)) != nil { self.fileURL = renamed }
    }

    private func closeFile() {
        try? file?.close()
        file = nil
        // A connection that brought nothing leaves no empty file behind
        if let fileURL, fileBytes == 0 { try? FileManager.default.removeItem(at: fileURL) }
        fileURL = nil
        refreshDisplay()
    }

    static func safeName(_ name: String) -> String {
        let cleaned = name.components(separatedBy: Constants.unsafeNameCharacters).joined(separator: "_")
            .trimmingCharacters(in: CharacterSet.whitespacesAndNewlines.union(CharacterSet(charactersIn: ".")))
        return cleaned.isEmpty ? "Radio" : String(cleaned.prefix(Constants.nameLimit))
    }

    /// `name.ext`, or `name (2).ext` and on when a song repeats
    static func freeURL(in folder: URL, name: String, ext: String) -> URL {
        var url = folder.appendingPathComponent(name).appendingPathExtension(ext)
        var n = 2
        while FileManager.default.fileExists(atPath: url.path) {
            url = folder.appendingPathComponent("\(name) (\(n))").appendingPathExtension(ext)
            n += 1
        }
        return url
    }

    /// The station's name from its `icy-name` header (URLSession reads header bytes as Latin-1; stations send UTF-8)
    static func stationName(_ response: URLResponse) -> String? {
        guard let raw = (response as? HTTPURLResponse)?.value(forHTTPHeaderField: "icy-name")?.trimmingCharacters(in: .whitespaces),
              !raw.isEmpty else { return nil }
        return raw.data(using: .isoLatin1).flatMap { String(data: $0, encoding: .utf8) } ?? raw
    }

    /// `StreamTitle` from an ICY block, as YarixAmp reads it: UTF-8 or CP1251, up to a line break, no server reply in JSON
    /// (101.ru sends `Radio101 - {"status":1,…}` in a song's place); nil when it carries no song
    static func streamTitle(_ block: Data) -> String? {
        let text = String(data: block, encoding: .utf8) ?? String(data: block, encoding: .windowsCP1251) ?? ""
        guard let start = text.range(of: "StreamTitle='"), let end = text[start.upperBound...].range(of: "';") else { return nil }
        let title = String(text[start.upperBound..<end.lowerBound].prefix { !$0.isNewline }).trimmingCharacters(in: .whitespaces)
        if let open = title.firstIndex(of: "{"), title.hasSuffix("}"),
           (try? JSONSerialization.jsonObject(with: Data(title[open...].utf8))) is [String: Any] { return nil }
        return title.isEmpty ? nil : title
    }

    static func fileExtension(contentType: String?, url: URL?) -> String? {
        let type = (contentType ?? "").lowercased().components(separatedBy: ";")[0].trimmingCharacters(in: .whitespaces)
        if Constants.unrecordableTypes.contains(where: type.contains) { return nil }
        if let ext = Constants.extensions[type] { return ext }
        let pathExtension = url?.pathExtension.lowercased() ?? ""
        if ["m3u", "m3u8", "pls"].contains(pathExtension) { return nil }
        return Constants.extensions.values.contains(pathExtension) ? pathExtension : Constants.fallbackExtension
    }

    /// Some stations label MP3 as AAC (101.ru) or the other way round: the first frame header decides
    static func sniffedExtension(_ data: Data) -> String? {
        let bytes = [UInt8](data.prefix(Constants.sniffBytes))
        guard bytes.count > 1 else { return nil }
        for i in 0..<(bytes.count - 1) where bytes[i] == 0xFF {
            let b = bytes[i + 1]
            if b & 0xF6 == 0xF0 { return "aac" }                     // ADTS: 12-bit sync, layer 00
            if b & 0xE0 == 0xE0, (b >> 1) & 0x3 == 0x1 { return "mp3" } // MPEG audio layer III
        }
        return nil
    }

    private func correctExtension(firstBytes data: Data) {
        guard ["mp3", "aac"].contains(fileExtension), let sniffed = Self.sniffedExtension(data), sniffed != fileExtension,
              let fileURL else { return }
        fileExtension = sniffed
        renameFile(to: fileURL.deletingPathExtension().lastPathComponent)
    }

    // MARK: URLSessionDataDelegate (runs on `queue`)

    func urlSession(_ session: URLSession, dataTask: URLSessionDataTask, didReceive response: URLResponse,
                    completionHandler: @escaping (URLSession.ResponseDisposition) -> Void) {
        guard dataTask === task else { return completionHandler(.cancel) }
        let status = (response as? HTTPURLResponse)?.statusCode ?? 200
        guard status == 200 else {
            log("not recording \(streamURL ?? ""): HTTP \(status)\(status >= 500 ? ", trying again" : "")")
            failure = "THE STATION ANSWERS HTTP \(status)"
            task = nil
            if status >= 500 { retry() }
            return completionHandler(.cancel)
        }
        guard let ext = Self.fileExtension(contentType: response.mimeType, url: response.url) else {
            log("not recording \(streamURL ?? ""): an HLS or playlist stream (\(response.mimeType ?? "no type")) can't be saved as a file")
            failure = "THIS STATION CAN'T BE SAVED (HLS / PLAYLIST)"
            task = nil
            return completionHandler(.cancel)
        }
        fileExtension = ext
        metaInterval = Int((response as? HTTPURLResponse)?.value(forHTTPHeaderField: "icy-metaint") ?? "") ?? 0
        audioLeft = metaInterval
        metaLeft = -1
        if station.isEmpty { station = Self.stationName(response) ?? response.url?.host ?? "Radio" }
        openFile()
        completionHandler(file == nil ? .cancel : .allow)
    }

    func urlSession(_ session: URLSession, dataTask: URLSessionDataTask, didReceive data: Data) {
        guard dataTask === task, file != nil else { return }
        guard metaInterval > 0 else { return write(data) }
        // ICY: `metaInterval` audio bytes, then a length byte (×16) and that many bytes of title text, over and over
        var rest = data[...]
        while !rest.isEmpty, file != nil {
            if audioLeft > 0 {
                let audio = rest.prefix(audioLeft)
                audioLeft -= audio.count
                rest = rest.dropFirst(audio.count)
                write(Data(audio))
            } else if metaLeft < 0 {
                metaLeft = Int(rest.removeFirst()) * 16
                metadata.removeAll()
                if metaLeft == 0 { metaLeft = -1; audioLeft = metaInterval }
            } else {
                let block = rest.prefix(metaLeft)
                metaLeft -= block.count
                rest = rest.dropFirst(block.count)
                metadata.append(block)
                if metaLeft == 0 {
                    metaLeft = -1
                    audioLeft = metaInterval
                    if let title = Self.streamTitle(metadata) { songChanged(title) }
                }
            }
        }
    }

    private func write(_ data: Data) {
        guard let file else { return }
        if !sniffed {
            sniffed = true
            retriesLeft = Constants.retries
            correctExtension(firstBytes: data)
        }
        do {
            try file.write(contentsOf: data)
            fileBytes += data.count
            if settings.split, Date().timeIntervalSince(fileStarted) >= Constants.maxFileDuration { reopenFile(timestamped: true) }
        } catch {
            log("write failed: \(error.localizedDescription)")
            stop()
        }
    }

    func urlSession(_ session: URLSession, task finished: URLSessionTask, didCompleteWithError error: Error?) {
        guard finished === task else { return }
        // Only a connection the station dropped gets here: stop() forgets its task before cancelling it
        log("stream ended: \(error?.localizedDescription ?? "the station closed the connection"), trying again")
        task = nil
        closeFile()
        retry()
    }

    private func log(_ text: String) {
        FileHandle.standardError.write(Data((text + "\n").utf8))
    }
}

/// The display's wording, checked at build time (build.sh)
private func selfTest() -> Bool {
    func lines(record: Bool = true, offline: Bool = false, recording: Bool = false, stream: Bool = false, song: String? = nil,
               station: String = "", seconds: Int = 0, bytes: Int = 0, failure: String? = nil) -> (String, String) {
        let l = Recorder.displayLines(record: record, offline: offline, recording: recording, stream: stream, song: song, station: station,
                                      folder: "~/Music/YarixAmp Radio", seconds: seconds, bytes: bytes, failure: failure)
        return (l.top, l.bottom)
    }
    let checks: [(String, (String, String), (String, String))] = [
        ("REC off", lines(record: false, recording: true, song: "A - B"), ("~/Music/YarixAmp Radio", "STANDBY · PRESS REC TO RECORD")),
        ("no radio", lines(), ("~/Music/YarixAmp Radio", "READY: PLAY A RADIO STATION")),
        ("connecting", lines(stream: true, station: "Radio X"), ("Radio X", "CONNECTING…")),
        ("refused", lines(stream: true, station: "Radio X", failure: "THE STATION ANSWERS HTTP 404"), ("Radio X", "THE STATION ANSWERS HTTP 404")),
        ("recording", lines(recording: true, stream: true, song: "A - B", station: "Radio X", seconds: 192, bytes: 4_600_000),
         ("A - B", "REC  3:12  ·  4.6 MB")),
        ("offline", lines(offline: true, stream: true), ("~/Music/YarixAmp Radio", "OFFLINE: NOT RECORDING")),
    ]
    let failed = checks.filter { $0.1 != $0.2 }
    failed.forEach { FileHandle.standardError.write(Data("selftest \($0.0): got \($0.1), expected \($0.2)\n".utf8)) }
    return failed.isEmpty
}

if CommandLine.arguments.contains("--selftest") {
    let ok = selfTest()
    print(ok ? "gen_record self-test passed" : "gen_record self-test FAILED")
    exit(ok ? 0 : 1)
}
Recorder().run()
