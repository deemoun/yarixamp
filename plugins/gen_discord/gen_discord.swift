import Foundation

private enum Constants {
    /// The YarixAmp application on the Discord Developer Portal: its name and icon are what friends see
    static let clientID = "1582395504904503298"
    /// A change must stay this long before it goes out: skipping tracks doesn't hit Discord's rate limit (5 per 20 s)
    static let settleSeconds = 1.0
    /// Discord's limits for `details` and `state`
    static let textRange = 2...128
    /// Discord's sockets: discord-ipc-0 ... discord-ipc-9 in the temporary folder
    static let socketCount = 10
    /// A reply that doesn't come in this long is given up; quit must still finish within YarixAmp's 1 second
    static let replyTimeout = timeval(tv_sec: 0, tv_usec: 500_000)
    /// Bigger frames than this aren't Discord's
    static let maxFrame = 1 << 16
    /// Activity type "Listening": "Listening to YarixAmp"
    static let listening = 2
}

/// Discord's local RPC: frames of [opcode, length] (little-endian UInt32) and JSON, over a Unix socket
final class DiscordIPC {
    enum Op: UInt32 { case handshake = 0, frame = 1, close = 2, ping = 3, pong = 4 }
    private var fd: Int32 = -1

    static func socketPaths(environment: [String: String] = ProcessInfo.processInfo.environment) -> [String] {
        let folders = ["XDG_RUNTIME_DIR", "TMPDIR", "TMP", "TEMP"].compactMap { environment[$0] } + ["/tmp"]
        var seen = Set<String>()
        return folders.map { ($0 as NSString).standardizingPath }.filter { seen.insert($0).inserted }
            .flatMap { folder in (0..<Constants.socketCount).map { "\(folder)/discord-ipc-\($0)" } }
    }

    /// Sends one command, connecting first (or again, after Discord restarted); false when Discord isn't there
    @discardableResult
    func send(_ payload: [String: Any]) -> Bool {
        for attempt in 0..<2 {
            if fd < 0, !connect() { return false }
            if write(.frame, payload), drainReply() { return true }
            close()
            if attempt == 1 { return false }
        }
        return false
    }

    func close() {
        if fd >= 0 { Darwin.close(fd) }
        fd = -1
    }

    private func connect() -> Bool {
        for path in Self.socketPaths() where FileManager.default.fileExists(atPath: path) {
            let socket = Darwin.socket(AF_UNIX, SOCK_STREAM, 0)
            guard socket >= 0 else { continue }
            var on: Int32 = 1
            setsockopt(socket, SOL_SOCKET, SO_NOSIGPIPE, &on, socklen_t(MemoryLayout<Int32>.size))
            var timeout = Constants.replyTimeout
            setsockopt(socket, SOL_SOCKET, SO_RCVTIMEO, &timeout, socklen_t(MemoryLayout<timeval>.size))
            var address = sockaddr_un()
            address.sun_family = sa_family_t(AF_UNIX)
            let bytes = Array(path.utf8)
            guard bytes.count < MemoryLayout.size(ofValue: address.sun_path) else { Darwin.close(socket); continue }
            withUnsafeMutableBytes(of: &address.sun_path) { $0.copyBytes(from: bytes) }
            let connected = withUnsafePointer(to: &address) {
                $0.withMemoryRebound(to: sockaddr.self, capacity: 1) { Darwin.connect(socket, $0, socklen_t(MemoryLayout<sockaddr_un>.size)) }
            }
            guard connected == 0 else { Darwin.close(socket); continue }
            fd = socket
            if write(.handshake, ["v": 1, "client_id": Constants.clientID]), let (op, body) = readFrame(), op == .frame,
               (try? JSONSerialization.jsonObject(with: body) as? [String: Any])?["evt"] as? String == "READY" {
                return true
            }
            close()
        }
        return false
    }

    private func write(_ op: Op, _ payload: [String: Any]) -> Bool {
        guard fd >= 0, let body = try? JSONSerialization.data(withJSONObject: payload) else { return false }
        var frame = Data()
        withUnsafeBytes(of: op.rawValue.littleEndian) { frame.append(contentsOf: $0) }
        withUnsafeBytes(of: UInt32(body.count).littleEndian) { frame.append(contentsOf: $0) }
        frame.append(body)
        return frame.withUnsafeBytes { buffer in
            var sent = 0
            while sent < buffer.count {
                let n = Darwin.write(fd, buffer.baseAddress! + sent, buffer.count - sent)
                if n <= 0 { return false }
                sent += n
            }
            return true
        }
    }

    private func read(_ count: Int) -> Data? {
        var data = Data(count: count)
        var got = 0
        let ok = data.withUnsafeMutableBytes { buffer -> Bool in
            while got < count {
                let n = Darwin.read(fd, buffer.baseAddress! + got, count - got)
                if n <= 0 { return false }
                got += n
            }
            return true
        }
        return ok ? data : nil
    }

    private func readFrame() -> (Op, Data)? {
        guard let header = read(8) else { return nil }
        let op = header.prefix(4).withUnsafeBytes { UInt32(littleEndian: $0.loadUnaligned(as: UInt32.self)) }
        let length = Int(header.suffix(4).withUnsafeBytes { UInt32(littleEndian: $0.loadUnaligned(as: UInt32.self)) })
        guard length <= Constants.maxFrame, let op = Op(rawValue: op), let body = length == 0 ? Data() : read(length) else { return nil }
        return (op, body)
    }

    /// Reads Discord's answer so replies don't pile up in the socket; its errors go to the log
    private func drainReply() -> Bool {
        guard let (op, body) = readFrame() else { return false }
        switch op {
        case .close: return false
        case .ping: return write(.pong, (try? JSONSerialization.jsonObject(with: body) as? [String: Any]) ?? [:])
        default:
            if let reply = try? JSONSerialization.jsonObject(with: body) as? [String: Any], reply["evt"] as? String == "ERROR" {
                FileHandle.standardError.write(Data("Discord: \(reply["data"] ?? "error")\n".utf8))
            }
            return true
        }
    }
}

struct Track: Equatable {
    var url = ""
    var title = ""
    var artist = ""
    var album = ""
    var duration = 0.0
    var stream = false
}

/// What Discord shows for a track: "Listening to YarixAmp", the title, the artist, and the time
enum Presence {
    static func activity(_ track: Track, position: Double, now: Date) -> [String: Any] {
        // An untagged entry can have an empty title: fall back to its file or stream name
        let title = track.title.isEmpty ? (track.url as NSString).lastPathComponent : track.title
        var activity: [String: Any] = ["type": Constants.listening, "details": fit(title)]
        if !track.artist.isEmpty { activity["state"] = fit(track.artist) }
        if !track.album.isEmpty { activity["assets"] = ["large_text": fit(track.album)] }
        let start = now.timeIntervalSince1970 - position
        var timestamps: [String: Any] = ["start": Int64(start * 1000)]
        // A file shows a bar to its end; a radio stream only the time since it started
        if !track.stream, track.duration > 0 { timestamps["end"] = Int64((start + track.duration) * 1000) }
        activity["timestamps"] = timestamps
        return activity
    }

    /// Discord refuses shorter text and cuts nothing itself
    static func fit(_ text: String) -> String {
        var text = String(text.prefix(Constants.textRange.upperBound))
        // A one-letter title ("X") gets a blank Braille cell, which Discord doesn't trim
        while text.count < Constants.textRange.lowerBound { text += "\u{2800}" }
        return text
    }
}

private final class NowPlaying {
    private let queue = DispatchQueue(label: "YarixAmpDiscord")
    private let ipc = DiscordIPC()
    private var track: Track?
    private var playing = false
    private var offline = true
    /// Where playback was at `anchorTime`: from `state` and `seek`
    private var position = 0.0
    private var anchorTime = Date()
    /// What Discord shows now, so a repeated `track` or `state` doesn't send it again
    private var shown: (track: Track, start: Int64)?
    private var cleared = true
    private var work: DispatchWorkItem?

    func run() {
        while let line = readLine() {
            guard let data = line.data(using: .utf8),
                  let event = try? JSONSerialization.jsonObject(with: data) as? [String: Any] else { continue }
            // Quit doesn't wait for Discord: closing the socket clears the status by itself
            if event["event"] as? String == "quit" { return }
            queue.async { self.handle(event) }
        }
    }

    private func handle(_ event: [String: Any]) {
        switch event["event"] as? String {
        case "hello", "settings":
            offline = event["offline"] as? Bool ?? true
        case "track":
            guard let url = event["url"] as? String else { return }
            track = Track(url: url, title: event["title"] as? String ?? "", artist: event["artist"] as? String ?? "",
                          album: event["album"] as? String ?? "", duration: event["duration"] as? Double ?? 0,
                          stream: event["stream"] as? Bool ?? false)
        case "state":
            playing = event["state"] as? String == "playing"
            moveTo(event["position"] as? Double ?? 0)
        case "seek":
            moveTo(event["position"] as? Double ?? 0)
        default:
            return
        }
        schedule()
    }

    private func moveTo(_ seconds: Double) {
        position = seconds
        anchorTime = Date()
    }

    private func schedule() {
        work?.cancel()
        let work = DispatchWorkItem { [weak self] in self?.update() }
        self.work = work
        queue.asyncAfter(deadline: .now() + Constants.settleSeconds, execute: work)
    }

    private func update() {
        work = nil
        guard playing, !offline, let track else {
            // Paused, stopped or offline: no status (a pause would leave Discord's timer running)
            if !cleared, ipc.send(command(activity: nil)) { cleared = true; shown = nil }
            return
        }
        let now = Date()
        let activity = Presence.activity(track, position: position + now.timeIntervalSince(anchorTime), now: now)
        let start = (activity["timestamps"] as? [String: Any])?["start"] as? Int64 ?? 0
        // Within a second of what's shown is the same moment: no resend for a repeated event
        if let shown, shown.track == track, abs(shown.start - start) < 1000 { return }
        if ipc.send(command(activity: activity)) {
            shown = (track, start)
            cleared = false
        }
    }

    private func command(activity: [String: Any]?) -> [String: Any] {
        var args: [String: Any] = ["pid": Int(ProcessInfo.processInfo.processIdentifier)]
        if let activity { args["activity"] = activity }
        return ["cmd": "SET_ACTIVITY", "args": args, "nonce": UUID().uuidString]
    }
}

if CommandLine.arguments.contains("--self-test") {
    var track = Track(url: "/Music/Song.mp3", title: "Song", artist: "Artist", album: "Album", duration: 200)
    let now = Date(timeIntervalSince1970: 1_000)
    let file = Presence.activity(track, position: 50, now: now)
    let times = file["timestamps"] as! [String: Any]
    precondition(file["type"] as? Int == 2 && file["details"] as? String == "Song" && file["state"] as? String == "Artist")
    precondition(times["start"] as? Int64 == 950_000 && times["end"] as? Int64 == 1_150_000, "a file: start and end")
    track.stream = true
    track.artist = ""
    let radio = Presence.activity(track, position: 50, now: now)
    precondition((radio["timestamps"] as! [String: Any])["end"] == nil && radio["state"] == nil, "a stream: no end, no empty artist")
    precondition(Presence.fit("X") == "X\u{2800}" && Presence.fit(String(repeating: "a", count: 300)).count == 128)
    precondition(Presence.activity(Track(url: "/Music/Untitled.mp3"), position: 0, now: now)["details"] as? String == "Untitled.mp3")
    let paths = DiscordIPC.socketPaths(environment: ["TMPDIR": "/var/folders/x/T/", "TMP": "/var/folders/x/T"])
    precondition(paths.first == "/var/folders/x/T/discord-ipc-0" && paths.count == 2 * 10, "the temporary folder once, then /tmp")
    print("ok")
    exit(0)
}

setvbuf(stdout, nil, _IOLBF, 0)
NowPlaying().run()
