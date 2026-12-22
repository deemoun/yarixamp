import Foundation

// SHOUTcast Source: a DSP/Effect plug-in, like Winamp's dsp_sc. It reads what YarixAmp plays from the shared ring
// (`audio.process`) without changing it (YarixAmp plays `in` when `processed` doesn't move), encodes it to MP3 with
// LAME and sends it to a SHOUTcast 1 or Icecast 2 server, with the playing track's title. While YarixAmp is paused or
// stopped it sends silence, so listeners stay connected. A slow server or a lost connection never touches the sound.

private enum Constants {
    static let processStream = "process"
    static let capability = "audio.process"
    // Settings keys (Info.plist)
    static let serverKey = "server"
    static let addressKey = "address"
    static let portKey = "port"
    static let mountKey = "mount"
    static let userKey = "user"
    static let passwordKey = "password"
    static let nameKey = "name"
    static let bitrateKey = "bitrate"
    static let publicKey = "public"
    static let statusKey = "status"
    static let shoutcast = "SHOUTcast 1"

    // The ring's layout (plugins/SDK.md, "audio.process")
    static let magic: UInt32 = 0x5244_414D // "MADR"
    static let version: UInt32 = 1
    static let writtenOffset = 64
    static let dataOffset = 4096

    /// How often the ring is looked at while playing: its half holds over a second
    static let pollMicroseconds: useconds_t = 20_000
    /// Silence is sent in blocks this long while YarixAmp is paused or stopped
    static let silenceSeconds = 0.1
    /// MP3 sample rates; anything else is resampled to the first
    static let mp3Rates = [44_100, 48_000, 32_000]
    /// Seconds of MP3 kept while the server is slow; older data is dropped
    static let backlogSeconds = 10
    /// A connection attempt, or a server's answer, given up after this
    static let timeoutSeconds = 5
    /// Wait before connecting again after a failure
    static let retrySeconds = 10.0
    /// A track change must stay this long before the title goes to the server
    static let titleSettleSeconds = 1.0
    static let replyLimit = 4096
    static let userAgent = "YarixAmp SHOUTcast Source/1.0"
}

private final class Output {
    private let lock = NSLock()

    func send(_ object: [String: Any]) {
        guard JSONSerialization.isValidJSONObject(object),
              var data = try? JSONSerialization.data(withJSONObject: object, options: [.sortedKeys]) else { return }
        data.append(0x0a)
        lock.withLock { FileHandle.standardOutput.write(data) }
    }
}

// MARK: - The shared ring (read only)

/// YarixAmp's ring file mapped into this process; only `in` and `written` are read
final class Ring {
    let channels: Int
    let frames: Int
    let rate: Int
    private let base: UnsafeMutableRawPointer
    private let size: Int
    let input: UnsafePointer<Float>

    init?(path: String) {
        let fd = open(path, O_RDONLY)
        guard fd >= 0 else { return nil }
        defer { close(fd) }
        var info = stat()
        guard fstat(fd, &info) == 0, info.st_size > Constants.dataOffset,
              let map = mmap(nil, Int(info.st_size), PROT_READ, MAP_SHARED, fd, 0), map != MAP_FAILED else { return nil }
        base = map
        size = Int(info.st_size)
        let header = map.assumingMemoryBound(to: UInt32.self)
        channels = Int(header[3])
        frames = Int(header[4])
        rate = Int(header[2])
        guard header[0] == Constants.magic, header[1] == Constants.version, (1...8).contains(channels), rate > 0,
              frames > 0, frames & (frames - 1) == 0,
              Constants.dataOffset + 2 * frames * channels * MemoryLayout<Float>.size <= size else {
            munmap(map, size)
            return nil
        }
        input = UnsafePointer((map + Constants.dataOffset).assumingMemoryBound(to: Float.self))
    }

    deinit { munmap(base, size) }

    var written: UInt64 {
        let value = base.load(fromByteOffset: Constants.writtenOffset, as: UInt64.self)
        OSMemoryBarrier()
        return value
    }

    /// Frames `from..<written` as stereo (mono doubled, extra channels left out); `from` moves to `written`
    func read(from: inout UInt64?) -> [Float] {
        let written = self.written
        var start = from ?? written
        // Behind by more than the ring holds (the Mac slept): start again from what's there
        if written < start || written - start > UInt64(frames / 2) { start = written }
        from = written
        guard written > start else { return [] }
        let mask = UInt64(frames - 1)
        var stereo = [Float](repeating: 0, count: Int(written - start) * 2)
        var i = 0
        for index in start..<written {
            let frame = input + Int(index & mask) * channels
            stereo[i] = frame[0]
            stereo[i + 1] = channels > 1 ? frame[1] : frame[0]
            i += 2
        }
        return stereo
    }
}

// MARK: - MP3

/// LAME, constant bit rate, stereo
final class Encoder {
    let inputRate: Int
    let bitrate: Int
    private let lame: OpaquePointer

    init?(inputRate: Int, bitrate: Int) {
        guard let lame = lame_init() else { return nil }
        self.lame = lame
        self.inputRate = inputRate
        self.bitrate = bitrate
        lame_set_in_samplerate(lame, Int32(inputRate))
        lame_set_out_samplerate(lame, Int32(Constants.mp3Rates.contains(inputRate) ? inputRate : Constants.mp3Rates[0]))
        lame_set_num_channels(lame, 2)
        lame_set_brate(lame, Int32(bitrate))
        lame_set_mode(lame, JOINT_STEREO)
        // No Xing header: it describes a file, not an endless stream
        lame_set_bWriteVbrTag(lame, 0)
        guard lame_init_params(lame) >= 0 else { lame_close(lame); return nil }
    }

    deinit { lame_close(lame) }

    var outputRate: Int { Int(lame_get_out_samplerate(lame)) }

    /// Interleaved stereo floats (-1...1) in, MP3 bytes out (empty until LAME has a whole frame)
    func encode(_ stereo: [Float]) -> Data {
        let frames = stereo.count / 2
        guard frames > 0 else { return Data() }
        var buffer = [UInt8](repeating: 0, count: frames * 5 / 4 + 7200)
        let count = stereo.withUnsafeBufferPointer { pcm in
            lame_encode_buffer_interleaved_ieee_float(lame, pcm.baseAddress, Int32(frames), &buffer, Int32(buffer.count))
        }
        return count > 0 ? Data(buffer.prefix(Int(count))) : Data()
    }
}

// MARK: - Server

struct Server: Equatable {
    var shoutcast = false
    var address = ""
    var port = 8000
    var mount = "/stream"
    var user = "source"
    var password = ""
    var name = "YarixAmp"
    var bitrate = 128
    var listed = false

    var isSet: Bool { !address.isEmpty && !password.isEmpty }
    var mountPath: String { mount.hasPrefix("/") ? mount : "/" + mount }
    var hostPort: String { "\(address.contains(":") ? "[\(address)]" : address):\(port)" }
    /// Where listeners tune in
    var listenURL: String { "http://\(hostPort)" + (shoutcast ? "/" : mountPath) }

    /// The bytes that open a source connection: Icecast's PUT, or SHOUTcast 1's password line (headers follow its OK)
    func greeting() -> String {
        if shoutcast { return password + "\r\n" }
        let credentials = Data("\(user):\(password)".utf8).base64EncodedString()
        return "PUT \(mountPath) HTTP/1.1\r\nHost: \(hostPort)\r\nAuthorization: Basic \(credentials)\r\n"
            + "User-Agent: \(Constants.userAgent)\r\nContent-Type: audio/mpeg\r\n" + streamHeaders(prefix: "Ice-")
            + "Expect: 100-continue\r\n\r\n"
    }

    func streamHeaders(prefix: String) -> String {
        "\(prefix)Name: \(Self.clean(name))\r\n\(prefix)Public: \(listed ? 1 : 0)\r\n\(prefix)Bitrate: \(bitrate)\r\n"
    }

    /// SHOUTcast 1, after its OK: what the stream is
    var shoutcastHeaders: String {
        "icy-name:\(Self.clean(name))\r\nicy-pub:\(listed ? 1 : 0)\r\nicy-br:\(bitrate)\r\ncontent-type:audio/mpeg\r\n\r\n"
    }

    /// The title request: Icecast's admin/metadata with the source login, SHOUTcast 1's admin.cgi with the password
    func titleRequest(_ song: String) -> String {
        var query = URLComponents()
        if shoutcast {
            query.queryItems = [URLQueryItem(name: "pass", value: password), URLQueryItem(name: "mode", value: "updinfo"),
                                URLQueryItem(name: "song", value: song)]
            // DNAS 1 answers only to a browser
            return "GET /admin.cgi?\(Self.escape(query)) HTTP/1.0\r\nHost: \(hostPort)\r\n"
                + "User-Agent: Mozilla/5.0 (\(Constants.userAgent))\r\n\r\n"
        }
        // Without the charset Icecast reads the title as Latin-1
        query.queryItems = [URLQueryItem(name: "mount", value: mountPath), URLQueryItem(name: "mode", value: "updinfo"),
                            URLQueryItem(name: "song", value: song), URLQueryItem(name: "charset", value: "UTF-8")]
        let credentials = Data("\(user):\(password)".utf8).base64EncodedString()
        return "GET /admin/metadata?\(Self.escape(query)) HTTP/1.0\r\nHost: \(hostPort)\r\nAuthorization: Basic \(credentials)\r\n"
            + "User-Agent: \(Constants.userAgent)\r\n\r\n"
    }

    /// The query with `+`, `&` and `=` inside values escaped too
    private static func escape(_ query: URLComponents) -> String {
        var allowed = CharacterSet.urlQueryAllowed
        allowed.remove(charactersIn: "+&=;")
        return (query.queryItems ?? []).map { "\($0.name)=\(($0.value ?? "").addingPercentEncoding(withAllowedCharacters: allowed) ?? "")" }
            .joined(separator: "&")
    }

    /// A header value: one line
    private static func clean(_ text: String) -> String {
        text.replacingOccurrences(of: "\r", with: " ").replacingOccurrences(of: "\n", with: " ")
    }

    /// What the server's answer to the greeting means: nil is OK, else the status line to show
    func refusal(_ reply: String) -> String? {
        let first = reply.components(separatedBy: "\r\n").first ?? ""
        if shoutcast { return first.hasPrefix("OK") ? nil : (first.lowercased().contains("password") ? "Wrong password" : "Server refused: \(first)") }
        let code = first.split(separator: " ").dropFirst().first.flatMap { Int($0) } ?? 0
        switch code {
        case 100, 200: return nil
        case 401: return "Wrong user or password"
        case 403: return "Mount \(mountPath) is busy or not allowed"
        case 0: return "Not an Icecast server"
        default: return "Server refused: \(first)"
        }
    }
}

/// A blocking TCP connection with timeouts
final class Connection {
    private(set) var fd: Int32 = -1

    init?(host: String, port: Int) {
        var hints = addrinfo(ai_flags: 0, ai_family: AF_UNSPEC, ai_socktype: SOCK_STREAM, ai_protocol: 0,
                             ai_addrlen: 0, ai_canonname: nil, ai_addr: nil, ai_next: nil)
        var list: UnsafeMutablePointer<addrinfo>?
        guard getaddrinfo(host, String(port), &hints, &list) == 0 else { return nil }
        defer { freeaddrinfo(list) }
        var entry = list
        while let info = entry?.pointee, fd < 0 {
            entry = info.ai_next
            let socket = Darwin.socket(info.ai_family, info.ai_socktype, info.ai_protocol)
            guard socket >= 0 else { continue }
            var on: Int32 = 1
            setsockopt(socket, SOL_SOCKET, SO_NOSIGPIPE, &on, socklen_t(MemoryLayout<Int32>.size))
            var timeout = timeval(tv_sec: Constants.timeoutSeconds, tv_usec: 0)
            setsockopt(socket, SOL_SOCKET, SO_SNDTIMEO, &timeout, socklen_t(MemoryLayout<timeval>.size))
            setsockopt(socket, SOL_SOCKET, SO_RCVTIMEO, &timeout, socklen_t(MemoryLayout<timeval>.size))
            // connect() has no timeout of its own: non-blocking, then wait for it
            let flags = fcntl(socket, F_GETFL)
            _ = fcntl(socket, F_SETFL, flags | O_NONBLOCK)
            var result = Darwin.connect(socket, info.ai_addr, info.ai_addrlen)
            if result != 0, errno == EINPROGRESS {
                var poll = pollfd(fd: socket, events: Int16(POLLOUT), revents: 0)
                var error: Int32 = 0
                var length = socklen_t(MemoryLayout<Int32>.size)
                result = Darwin.poll(&poll, 1, Int32(Constants.timeoutSeconds * 1000)) == 1
                    && getsockopt(socket, SOL_SOCKET, SO_ERROR, &error, &length) == 0 && error == 0 ? 0 : -1
            }
            _ = fcntl(socket, F_SETFL, flags)
            if result == 0 { fd = socket } else { Darwin.close(socket) }
        }
        if fd < 0 { return nil }
    }

    deinit { if fd >= 0 { Darwin.close(fd) } }

    func write(_ data: Data) -> Bool {
        data.withUnsafeBytes { buffer in
            var sent = 0
            while sent < buffer.count {
                let n = Darwin.write(fd, buffer.baseAddress! + sent, buffer.count - sent)
                if n <= 0 { return false }
                sent += n
            }
            return true
        }
    }

    /// The server's answer up to its blank line (or its first line, for SHOUTcast's bare "OK2")
    func readReply() -> String? {
        var reply = Data()
        var byte: UInt8 = 0
        while reply.count < Constants.replyLimit, Darwin.read(fd, &byte, 1) == 1 {
            reply.append(byte)
            if reply.suffix(4) == Data("\r\n\r\n".utf8) { break }
            if let text = String(data: reply, encoding: .utf8), text.hasSuffix("\r\n"), !text.hasPrefix("OK"), !text.hasPrefix("HTTP") { break }
        }
        return reply.isEmpty ? nil : String(decoding: reply, as: UTF8.self)
    }
}

// MARK: - The plug-in

private final class Plugin {
    private let output = Output()
    private let condition = NSCondition()
    // Guarded by `condition`
    private var ring: Ring?
    private var playing = false
    private var offline = true
    private var server = Server()
    private var title = ""
    /// Bumped on every settings change: the connection starts again with the new ones
    private var generation = 0
    private var onAir = false
    private var backlog: [Data] = []
    private var backlogBytes = 0
    private var shownStatus = ""
    private var sentTitle = ""
    private let titleQueue = DispatchQueue(label: "YarixAmpShoutcastTitle")
    private var titleWork: DispatchWorkItem?

    func run() {
        while let line = readLine() {
            guard let data = line.data(using: .utf8),
                  let event = try? JSONSerialization.jsonObject(with: data) as? [String: Any] else { continue }
            if !handle(event) { break }
        }
    }

    private func handle(_ event: [String: Any]) -> Bool {
        switch event["event"] as? String {
        case "hello":
            update(event)
            // Started with the settings in hand, so the first status is the real one
            Thread.detachNewThread { [self] in audioLoop() }
            Thread.detachNewThread { [self] in sendLoop() }
            if (event["supports"] as? [String] ?? []).contains(Constants.capability) {
                output.send(["cmd": "audio_subscribe", "stream": Constants.processStream])
            } else {
                output.send(["cmd": "status", "text": "SHOUTcast Source needs YarixAmp 0.18 or newer"])
            }
        case "settings":
            update(event)
        case "state":
            condition.withLock {
                playing = event["state"] as? String == "playing"
                condition.broadcast()
            }
        case "track":
            let artist = event["artist"] as? String ?? "", name = event["title"] as? String ?? ""
            let song = artist.isEmpty ? name : "\(artist) - \(name)"
            condition.withLock { title = song }
            scheduleTitle()
        case "audio_ready":
            guard event["stream"] as? String == Constants.processStream, let path = event["path"] as? String else { break }
            let mapped = Ring(path: path)
            if mapped == nil { output.send(["cmd": "status", "text": "SHOUTcast Source: can't open the sound ring"]) }
            condition.withLock {
                ring = mapped
                condition.broadcast()
            }
        case "quit":
            return false
        default:
            break
        }
        return true
    }

    private func update(_ event: [String: Any]) {
        let values = event["settings"] as? [String: Any] ?? [:]
        var new = Server()
        new.shoutcast = values[Constants.serverKey] as? String == Constants.shoutcast
        new.address = (values[Constants.addressKey] as? String ?? "").trimmingCharacters(in: .whitespaces)
        new.port = values[Constants.portKey] as? Int ?? new.port
        new.mount = (values[Constants.mountKey] as? String).flatMap { $0.isEmpty ? nil : $0 } ?? new.mount
        new.user = (values[Constants.userKey] as? String).flatMap { $0.isEmpty ? nil : $0 } ?? new.user
        new.password = values[Constants.passwordKey] as? String ?? ""
        new.name = values[Constants.nameKey] as? String ?? new.name
        new.bitrate = (values[Constants.bitrateKey] as? String).flatMap { Int($0.prefix { $0.isNumber }) } ?? new.bitrate
        new.listed = values[Constants.publicKey] as? Bool ?? false
        let offline = event["offline"] as? Bool ?? true
        condition.withLock {
            guard new != server || offline != self.offline else { return }
            server = new
            self.offline = offline
            generation += 1
            condition.broadcast()
        }
    }

    private func status(_ text: String) {
        let changed = condition.withLock { () -> Bool in
            guard text != shownStatus else { return false }
            shownStatus = text
            return true
        }
        if changed { output.send(["cmd": "setting", "key": Constants.statusKey, "value": text]) }
    }

    // MARK: Sound to MP3

    /// Reads the ring while YarixAmp plays, makes silence while it doesn't, and queues MP3 while on air
    private func audioLoop() {
        var encoder: Encoder?
        var current: Ring?
        var position: UInt64?
        var silenceStart = Date()
        var silenceFrames = 0
        while true {
            condition.lock()
            while !onAir { condition.wait() }
            let ring = self.ring, playing = self.playing, bitrate = server.bitrate
            condition.unlock()

            let rate = (playing ? ring?.rate : nil) ?? encoder?.inputRate ?? Constants.mp3Rates[0]
            if encoder == nil || encoder!.inputRate != rate || encoder!.bitrate != bitrate {
                encoder = Encoder(inputRate: rate, bitrate: bitrate)
            }
            guard let encoder else { status("Can't start the MP3 encoder"); return }
            if playing, let ring {
                if current !== ring { current = ring; position = nil }
                let samples = ring.read(from: &position)
                silenceFrames = 0
                if samples.isEmpty { usleep(Constants.pollMicroseconds) } else { queue(encoder.encode(samples)) }
            } else {
                // As many silent frames as real time asks for, so the server's clock keeps going
                if silenceFrames == 0 { silenceStart = Date() }
                position = nil
                let due = Int(Date().timeIntervalSince(silenceStart) * Double(rate)) + Int(Constants.silenceSeconds * Double(rate))
                if due > silenceFrames {
                    queue(encoder.encode([Float](repeating: 0, count: (due - silenceFrames) * 2)))
                    silenceFrames = due
                }
                usleep(useconds_t(Constants.silenceSeconds * 1_000_000))
            }
        }
    }

    private func queue(_ data: Data) {
        guard !data.isEmpty else { return }
        condition.withLock {
            backlog.append(data)
            backlogBytes += data.count
            // The server can't keep up: drop the oldest rather than fall further behind
            let limit = server.bitrate * 1000 / 8 * Constants.backlogSeconds
            while backlogBytes > limit, !backlog.isEmpty { backlogBytes -= backlog.removeFirst().count }
            condition.broadcast()
        }
    }

    // MARK: MP3 to the server

    private func sendLoop() {
        while true {
            condition.lock()
            while !(server.isSet && !offline) {
                onAir = false
                let text = offline ? "Offline: Preferences ▸ Setup ▸ Internet settings" : "Set the server's address and password"
                condition.unlock()
                status(text)
                condition.lock()
                if !(server.isSet && !offline) { condition.wait() }
            }
            let server = self.server, generation = self.generation
            condition.unlock()

            status("Connecting to \(server.hostPort)...")
            guard let connection = open(server) else {
                waitBeforeRetry(generation)
                continue
            }
            condition.withLock {
                backlog.removeAll()
                backlogBytes = 0
                onAir = true
                sentTitle = ""
                condition.broadcast()
            }
            status("On air: \(server.listenURL)")
            scheduleTitle()
            var lost = false
            while !lost {
                condition.lock()
                while backlog.isEmpty, self.generation == generation { condition.wait() }
                let changed = self.generation != generation
                let chunks = backlog
                backlog.removeAll()
                backlogBytes = 0
                condition.unlock()
                if changed { break }
                for chunk in chunks where !connection.write(chunk) { lost = true; break }
            }
            condition.withLock { onAir = false }
            if lost {
                status("Connection to \(server.hostPort) lost, trying again")
                waitBeforeRetry(generation)
            }
        }
    }

    /// Connects and says hello; nil after showing why not
    private func open(_ server: Server) -> Connection? {
        guard let connection = Connection(host: server.address, port: server.shoutcast ? server.port + 1 : server.port) else {
            status("Can't reach \(server.hostPort), trying again")
            return nil
        }
        guard connection.write(Data(server.greeting().utf8)), let reply = connection.readReply() else {
            status("\(server.hostPort) didn't answer, trying again")
            return nil
        }
        if let refusal = server.refusal(reply) {
            status(refusal)
            return nil
        }
        if server.shoutcast, !connection.write(Data(server.shoutcastHeaders.utf8)) { return nil }
        return connection
    }

    /// Sleeps before the next attempt, waking at once when the settings change
    private func waitBeforeRetry(_ generation: Int) {
        let until = Date().addingTimeInterval(Constants.retrySeconds)
        condition.lock()
        while self.generation == generation, condition.wait(until: until) {}
        condition.unlock()
    }

    // MARK: Title

    private func scheduleTitle() {
        titleQueue.async { [self] in
            titleWork?.cancel()
            let work = DispatchWorkItem { [weak self] in self?.sendTitle() }
            titleWork = work
            titleQueue.asyncAfter(deadline: .now() + Constants.titleSettleSeconds, execute: work)
        }
    }

    private func sendTitle() {
        let (server, song, due) = condition.withLock { (self.server, title, onAir && !title.isEmpty && title != sentTitle) }
        guard due, let connection = Connection(host: server.address, port: server.port) else { return }
        guard connection.write(Data(server.titleRequest(song).utf8)), connection.readReply() != nil else { return }
        condition.withLock { sentTitle = song }
    }
}

// MARK: - Self-check (build.sh)

private func selfTest() -> Bool {
    // Encoder: a second of a tone becomes MP3 frames (sync word 0xFFE) of about the bit rate
    guard let encoder = Encoder(inputRate: 44_100, bitrate: 128) else { return false }
    var tone = [Float](repeating: 0, count: 44_100 * 2)
    for n in 0..<44_100 { tone[2 * n] = Float(0.5 * sin(2 * Double.pi * 440 * Double(n) / 44_100)); tone[2 * n + 1] = tone[2 * n] }
    let mp3 = encoder.encode(tone)
    guard mp3.count > 10_000, mp3.count < 20_000, mp3[0] == 0xFF, mp3[1] & 0xE0 == 0xE0 else { return false }
    // A 96 kHz ring is resampled to 44.1 kHz, which MP3 has
    guard Encoder(inputRate: 96_000, bitrate: 128)?.outputRate == 44_100 else { return false }

    var server = Server(address: "radio.example", port: 8000, mount: "live", user: "source", password: "p@ss:w", name: "My\r\nRadio", bitrate: 128)
    let put = server.greeting()
    guard put.hasPrefix("PUT /live HTTP/1.1\r\n"), put.contains("Authorization: Basic \(Data("source:p@ss:w".utf8).base64EncodedString())"),
          put.contains("Ice-Name: My  Radio\r\n"), put.hasSuffix("\r\n\r\n"),
          server.refusal("HTTP/1.1 100 Continue\r\n\r\n") == nil, server.refusal("HTTP/1.1 401 Unauthorized\r\n\r\n") == "Wrong user or password",
          server.listenURL == "http://radio.example:8000/live",
          server.titleRequest("A & B - C+D").contains("song=A%20%26%20B%20-%20C%2BD"), server.titleRequest("x").contains("mount=/live") else { return false }
    server.shoutcast = true
    guard server.greeting() == "p@ss:w\r\n", server.refusal("OK2\r\nicy-caps:11\r\n\r\n") == nil,
          server.refusal("invalid password\r\n") == "Wrong password", server.listenURL == "http://radio.example:8000/",
          server.titleRequest("x").hasPrefix("GET /admin.cgi?pass=p@ss:w&mode=updinfo&song=x HTTP/1.0\r\n") else { return false }
    return true
}

if CommandLine.arguments.contains("--selftest") {
    let ok = selfTest()
    print(ok ? "dsp_sc self-test passed" : "dsp_sc self-test FAILED")
    exit(ok ? 0 : 1)
}
Plugin().run()
