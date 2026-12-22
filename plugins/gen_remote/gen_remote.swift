import CryptoKit
import Foundation
import Network
import SystemConfiguration

// YarixAmp Remote: a web page on the local network that shows what YarixAmp plays and controls it. The plug-in is a small
// HTTP server (Network.framework): GET / serves remote.html, GET /events streams YarixAmp's events to the page
// (Server-Sent Events, only when something changes), POST /command passes a checked command to YarixAmp. Only devices on
// the local network with the access code (in the link, then a cookie) get anything. The link goes to the `qr` setting:
// Configure shows it as text to copy and as a QR code for a phone. No timers: idle, it only waits.

private enum Constants {
    static let portKey = "port"
    static let accessKey = "access"
    static let codeKey = "code"
    static let linkKey = "link"
    static let codeModeKey = "codeMode"
    static let tailscaleKey = "tailscale"
    static let tailscaleLinkKey = "tailscaleLink"
    static let skinColorsKey = "skinColors"
    /// Access code modes: the same code until the user changes it, a new one each time the plug-in starts, none
    static let newCodeEachStart = "New on each start"
    static let noCode = "No code"
    static let viewOnly = "View only"
    static let defaultPort = 8095
    static let cookieName = "yarixamp_remote"
    static let cookieMaxAge = 31_536_000
    /// Open connections at most; a new one closes the oldest (a phone that slept may leave its stream open)
    static let maxConnections = 8
    static let maxHeaderBytes = 8 * 1024
    static let maxBodyBytes = 4 * 1024
    static let readChunk = 16 * 1024
    static let codeLength = 8
    static let codeAlphabet = Array("abcdefghjkmnpqrstuvwxyz23456789")
    /// YarixAmp drops a plug-in's lines above 20 a second; the page sends far fewer
    static let commandsPerSecond = 15
    static let keepaliveIdle = 30
    /// While a page is connected it gets a ping this often, so a phone that missed the stream closing notices the
    /// silence and reconnects (the page waits 5 s); nothing runs when no page is open
    static let pingInterval = 2
    /// On quit, how long the pages' "bye" may take before the plug-in exits anyway
    static let byeTimeout = 0.5
    static let pageFile = "remote.html"
    /// Fields of track and playlist entries the page reads; file paths stay on this Mac
    static let trackFields: Set<String> = ["title", "artist", "duration", "index", "stream", "bitrate", "sampleRate", "channels"]
    static let forwardedEvents: Set<String> = ["volume", "options", "balance", "eq"]
    static let maxPresetName = 256
    static let maxSeek = 10_000_000.0
    static let maxIndex = 10_000_000.0
}

// MARK: - HTTP

struct Request {
    var method: String
    var path: String
    var query: [String: String]
    var headers: [String: String]
    var body: Data
}

enum Parsed {
    case incomplete
    case bad(Int)
    case done(Request)
}

/// One HTTP/1.1 request from the bytes read so far, within the header and body limits
func parseRequest(_ input: Data) -> Parsed {
    let data = Data(input) // indices from 0
    guard let end = data.range(of: Data("\r\n\r\n".utf8)) else {
        return data.count > Constants.maxHeaderBytes ? .bad(431) : .incomplete
    }
    guard end.lowerBound <= Constants.maxHeaderBytes else { return .bad(431) }
    guard let head = String(data: data[..<end.lowerBound], encoding: .utf8) else { return .bad(400) }
    var lines = head.components(separatedBy: "\r\n")
    let parts = lines.removeFirst().split(separator: " ", omittingEmptySubsequences: false)
    guard parts.count == 3, parts[2].hasPrefix("HTTP/1."), parts[1].hasPrefix("/"),
          let target = URLComponents(string: String(parts[1])) else { return .bad(400) }
    var headers: [String: String] = [:]
    for line in lines {
        guard let colon = line.firstIndex(of: ":") else { return .bad(400) }
        headers[line[..<colon].lowercased()] = line[line.index(after: colon)...].trimmingCharacters(in: .whitespaces)
    }
    if headers["transfer-encoding"] != nil { return .bad(501) }
    var length = 0
    if let raw = headers["content-length"] {
        guard let value = Int(raw), value >= 0 else { return .bad(400) }
        length = value
    }
    guard length <= Constants.maxBodyBytes else { return .bad(413) }
    guard data.count - end.upperBound >= length else { return .incomplete }
    var query: [String: String] = [:]
    target.queryItems?.forEach { query[$0.name] = $0.value ?? "" }
    return .done(Request(method: String(parts[0]), path: target.path, query: query, headers: headers,
                         body: data.subdata(in: end.upperBound..<end.upperBound + length)))
}

func cookieValue(_ header: String?, name: String) -> String? {
    header?.split(separator: ";").lazy.map { $0.trimmingCharacters(in: .whitespaces) }
        .first { $0.hasPrefix(name + "=") }.map { String($0.dropFirst(name.count + 1)) }
}

/// Compares without stopping at the first difference, so timing tells nothing about the code
func sameCode(_ given: String, _ code: String) -> Bool {
    let a = Array(given.utf8), b = Array(code.utf8)
    guard !b.isEmpty, a.count == b.count else { return false }
    return zip(a, b).reduce(0) { $0 | ($1.0 ^ $1.1) } == 0
}

/// Private IPv4 (10/8, 172.16/12, 192.168/16), link-local, loopback, and IPv6 loopback, link-local, unique local
func isLocalAddress(_ bytes: [UInt8]) -> Bool {
    if bytes.count == 4 {
        let (a, b) = (bytes[0], bytes[1])
        return a == 10 || a == 127 || (a == 172 && (16...31).contains(b)) || (a == 192 && b == 168) || (a == 169 && b == 254)
    }
    guard bytes.count == 16 else { return false }
    if bytes[0..<10].allSatisfy({ $0 == 0 }), bytes[10] == 0xff, bytes[11] == 0xff { return isLocalAddress(Array(bytes[12...])) }
    if bytes[0..<15].allSatisfy({ $0 == 0 }), bytes[15] == 1 { return true }
    return (bytes[0] == 0xfe && bytes[1] & 0xc0 == 0x80) || bytes[0] & 0xfe == 0xfc
}

/// Tailscale's IPv4 range, 100.64.0.0/10 (its IPv6 addresses are already local: fd7a:115c:a1e0::/48). Only devices
/// signed in to the user's tailnet reach the Mac there, over WireGuard; the range is also carrier NAT, so it is opt-in.
func isTailscaleAddress(_ bytes: [UInt8]) -> Bool {
    if bytes.count == 16, bytes[0..<10].allSatisfy({ $0 == 0 }), bytes[10] == 0xff, bytes[11] == 0xff { return isTailscaleAddress(Array(bytes[12...])) }
    return bytes.count == 4 && bytes[0] == 100 && bytes[1] & 0xc0 == 64
}

/// The page was opened by an address or by a name only the local network or the tailnet resolves (IP, .local,
/// .ts.net, localhost). Stops DNS rebinding: a website whose name points at this Mac sends its own name as Host.
func isTrustedHost(_ header: String?) -> Bool {
    guard var host = header?.trimmingCharacters(in: .whitespaces).lowercased(), !host.isEmpty else { return false }
    if host.hasPrefix("[") {
        guard let end = host.firstIndex(of: "]") else { return false }
        return IPv6Address(String(host[host.index(after: host.startIndex)..<end])) != nil
    }
    if let colon = host.lastIndex(of: ":") { host = String(host[..<colon]) }
    if host.hasSuffix(".") { host.removeLast() }
    return host == "localhost" || host.hasSuffix(".local") || host.hasSuffix(".ts.net") || IPv4Address(host) != nil
}

private func strictBool(_ value: Any?) -> Bool? {
    guard let number = value as? NSNumber, CFGetTypeID(number) == CFBooleanGetTypeID() else { return nil }
    return number.boolValue
}

private func number(_ value: Any?) -> Double? {
    guard let number = value as? NSNumber, CFGetTypeID(number) != CFBooleanGetTypeID(), number.doubleValue.isFinite else { return nil }
    return number.doubleValue
}

/// The command for YarixAmp built anew from a page's request: known commands only, values in range, no other fields
func validCommand(_ body: Data) -> [String: Any]? {
    guard let object = try? JSONSerialization.jsonObject(with: body) as? [String: Any],
          let cmd = object["cmd"] as? String else { return nil }
    switch cmd {
    case "pause", "stop", "next", "previous":
        return ["cmd": cmd]
    case "play":
        guard let raw = object["index"] else { return ["cmd": "play"] }
        guard let index = number(raw), index == index.rounded(), (1...Constants.maxIndex).contains(index) else { return nil }
        return ["cmd": "play", "index": Int(index)]
    case "seek":
        guard let seconds = number(object["seconds"]), (0...Constants.maxSeek).contains(seconds) else { return nil }
        return ["cmd": "seek", "seconds": seconds]
    case "volume":
        guard let value = number(object["value"]), (0...100).contains(value) else { return nil }
        return ["cmd": "volume", "value": Int(value.rounded())]
    case "balance":
        guard let value = number(object["value"]), (-100...100).contains(value) else { return nil }
        return ["cmd": "balance", "value": Int(value.rounded())]
    case "options":
        var command: [String: Any] = ["cmd": "options"]
        for key in ["shuffle", "repeat"] where object[key] != nil {
            guard let value = strictBool(object[key]) else { return nil }
            command[key] = value
        }
        return command.count > 1 ? command : nil
    case "eq":
        var command: [String: Any] = ["cmd": "eq"]
        for key in ["on", "auto"] where object[key] != nil {
            guard let value = strictBool(object[key]) else { return nil }
            command[key] = value
        }
        if object["preset"] != nil {
            guard let name = object["preset"] as? String, (1...Constants.maxPresetName).contains(name.count) else { return nil }
            command["preset"] = name
        }
        return command.count > 1 ? command : nil
    default:
        return nil
    }
}

// MARK: - Server

private final class Client {
    let connection: NWConnection
    var buffer = Data()
    var stream = false
    init(_ connection: NWConnection) { self.connection = connection }
}

private final class Remote {
    let queue = DispatchQueue(label: "gen_remote")
    private var listener: NWListener?
    private var listenError: String?
    private var port = 0
    private var code = ""
    /// Without a code anyone on the local network may open the page (the user's choice)
    private var codeRequired = true
    private var viewOnly = false
    private var clients: [Client] = []
    private var page = Data()
    private var csp = ""
    /// Last of each event, as SSE frames, for a page that connects; state is kept as values to move its position on
    private var frames: [String: Data] = [:]
    private var state: (name: String, position: Double, at: TimeInterval)?
    /// The link as YarixAmp has it saved, so it is sent only when it changes
    private var savedLink: String?
    private var savedTailscaleLink: String?
    /// Devices on the user's tailnet may connect too ("Allow Tailscale")
    private var tailscale = false
    private var skinColors = true
    private var lastSkin: [String: Any]?
    private var commandWindow = (start: 0.0, count: 0)
    private let pathMonitor = NWPathMonitor()
    private var pingTimer: DispatchSourceTimer?
    private var closing = false

    init() {
        loadPage()
        pathMonitor.pathUpdateHandler = { [weak self] _ in self?.refreshLink() } // a new Wi-Fi: a new address
    }

    // MARK: YarixAmp

    func handle(_ line: String) {
        guard let object = try? JSONSerialization.jsonObject(with: Data(line.utf8)) as? [String: Any],
              let event = object["event"] as? String else { return }
        switch event {
        case "hello", "settings":
            let offline = object["offline"] as? Bool ?? true
            apply(object["settings"] as? [String: Any] ?? [:], starting: event == "hello", offline: offline)
            if event == "hello" { pathMonitor.start(queue: queue) }
        case "track":
            forward(object.filter { Constants.trackFields.contains($0.key) }.merging(["event": "track"]) { $1 })
        case "state":
            guard let name = object["state"] as? String else { return }
            state = (name, number(object["position"]) ?? 0, ProcessInfo.processInfo.systemUptime)
            broadcast(frame(stateEvent()))
        case "seek":
            guard let position = number(object["position"]) else { return }
            state?.position = position
            state?.at = ProcessInfo.processInfo.systemUptime
            broadcast(frame(object))
        case "playlist":
            let tracks = (object["tracks"] as? [[String: Any]] ?? []).map { $0.filter { Constants.trackFields.contains($0.key) } }
            forward(["event": "playlist", "tracks": tracks])
        case "skin":
            lastSkin = object
            forwardSkin()
        case _ where Constants.forwardedEvents.contains(event):
            forward(object)
        case "quit":
            shutdown()
        default:
            break
        }
    }

    private func apply(_ settings: [String: Any], starting: Bool, offline: Bool) {
        let newPort = number(settings[Constants.portKey]).map(Int.init) ?? Constants.defaultPort
        let newViewOnly = settings[Constants.accessKey] as? String == Constants.viewOnly
        savedLink = settings[Constants.linkKey] as? String
        savedTailscaleLink = settings[Constants.tailscaleLinkKey] as? String
        let newTailscale = strictBool(settings[Constants.tailscaleKey]) ?? false
        let newSkinColors = strictBool(settings[Constants.skinColorsKey]) ?? true
        let skinChanged = newSkinColors != skinColors
        skinColors = newSkinColors
        let mode = settings[Constants.codeModeKey] as? String
        let newRequired = mode != Constants.noCode
        var newCode = (settings[Constants.codeKey] as? String ?? "").trimmingCharacters(in: .whitespaces)
        // An empty code gets one; "New on each start" gets one at start. Saved, so Configure shows it.
        if newRequired, newCode.isEmpty || (starting && mode == Constants.newCodeEachStart) {
            newCode = String((0..<Constants.codeLength).map { _ in Constants.codeAlphabet.randomElement()! })
            emit(["cmd": "setting", "key": Constants.codeKey, "value": newCode])
        }
        // Pages reconnect: a new code locks out old links, a new access mode reaches the page
        if newCode != code || newViewOnly != viewOnly || newRequired != codeRequired || newTailscale != tailscale {
            clients.filter(\.stream).forEach { $0.connection.cancel() }
        }
        code = newCode
        codeRequired = newRequired
        viewOnly = newViewOnly
        tailscale = newTailscale
        if offline || newPort != port || listener == nil {
            port = newPort
            listen(offline: offline)
        }
        if skinChanged { forwardSkin() }
        refreshLink()
    }

    private func forwardSkin() {
        forward(skinColors ? (lastSkin ?? ["event": "skin", "base": true]) : ["event": "skin", "base": true])
    }

    private func forward(_ event: [String: Any]) {
        guard let name = event["event"] as? String else { return }
        let data = frame(event)
        frames[name] = data
        broadcast(data)
    }

    private func stateEvent() -> [String: Any] {
        guard let state else { return ["event": "state", "state": "stopped", "position": 0] }
        let moved = state.name == "playing" ? ProcessInfo.processInfo.systemUptime - state.at : 0
        return ["event": "state", "state": state.name, "position": state.position + moved]
    }

    private func emit(_ command: [String: Any]) {
        guard var data = try? JSONSerialization.data(withJSONObject: command, options: [.sortedKeys]) else { return }
        data.append(0x0a)
        FileHandle.standardOutput.write(data)
    }

    private func log(_ text: String) { FileHandle.standardError.write(Data((text + "\n").utf8)) }

    // MARK: Listening

    private func listen(offline: Bool) {
        listener?.cancel()
        listener = nil
        clients.forEach { $0.connection.cancel() }
        clients.removeAll()
        updatePing()
        guard !offline else {
            listenError = "Offline: enable Internet in Setup"
            return
        }
        listenError = nil
        let tcp = NWProtocolTCP.Options()
        tcp.enableKeepalive = true // the system notices a vanished phone; no timer here
        tcp.keepaliveIdle = Constants.keepaliveIdle
        let parameters = NWParameters(tls: nil, tcp: tcp)
        parameters.allowLocalEndpointReuse = true
        // A dual-stack listener never completes the handshake over Tailscale's utun; the links are IPv4 anyway
        (parameters.defaultProtocolStack.internetProtocol as? NWProtocolIP.Options)?.version = .v4
        guard let nwPort = NWEndpoint.Port(rawValue: UInt16(clamping: port)), port > 0,
              let listener = try? NWListener(using: parameters, on: nwPort) else {
            listenError = "Can't use port \(port): choose another in Configure"
            log(listenError!)
            return
        }
        listener.newConnectionHandler = { [weak self, weak listener] connection in
            guard let self, let listener, listener === self.listener else { connection.cancel(); return }
            self.accept(connection)
        }
        listener.stateUpdateHandler = { [weak self, weak listener] state in
            guard let self, let listener, listener === self.listener else { return }
            switch state {
            case .ready:
                log("listening on port \(port)")
                refreshLink()
            case .failed(let error), .waiting(let error):
                if case .posix(let code) = error, code == .EADDRINUSE {
                    listenError = "Port \(port) is in use: choose another in Configure"
                } else {
                    listenError = "Can't listen on port \(port): \(error.localizedDescription)"
                }
                log(listenError!)
                listener.cancel()
                self.listener = nil
                refreshLink()
            default:
                break
            }
        }
        self.listener = listener
        listener.start(queue: queue)
    }

    private func accept(_ connection: NWConnection) {
        guard case .hostPort(let host, _) = connection.endpoint,
              isLocalAddress(Self.bytes(host)) || tailscale && isTailscaleAddress(Self.bytes(host)) else {
            connection.cancel()
            return
        }
        if clients.count >= Constants.maxConnections { clients.removeFirst().connection.cancel() }
        let client = Client(connection)
        clients.append(client)
        connection.stateUpdateHandler = { [weak self, weak client] state in
            switch state {
            case .failed, .cancelled: if let self, let client { remove(client) }
            default: break
            }
        }
        connection.start(queue: queue)
        read(client)
    }

    private static func bytes(_ host: NWEndpoint.Host) -> [UInt8] {
        switch host {
        case .ipv4(let address): [UInt8](address.rawValue)
        case .ipv6(let address): [UInt8](address.rawValue)
        default: []
        }
    }

    private func remove(_ client: Client) {
        guard let index = clients.firstIndex(where: { $0 === client }) else { return }
        clients.remove(at: index)
        updatePing()
    }

    /// Tells open pages YarixAmp is going away (phones don't always notice a closed stream), then exits
    func shutdown() {
        guard !closing else { return } // "quit" and then end of input
        closing = true
        pingTimer?.cancel()
        pingTimer = nil
        let bye = frame(["event": "bye"]), group = DispatchGroup()
        for client in clients where client.stream {
            group.enter()
            client.connection.send(content: bye, completion: .contentProcessed { _ in group.leave() })
        }
        group.notify(queue: queue) { exit(0) }
        queue.asyncAfter(deadline: .now() + Constants.byeTimeout) { exit(0) }
    }

    /// The ping timer exists only while some page has its stream open
    private func updatePing() {
        let streaming = clients.contains(where: \.stream)
        if streaming, pingTimer == nil {
            let timer = DispatchSource.makeTimerSource(queue: queue)
            let interval = DispatchTimeInterval.seconds(Constants.pingInterval)
            timer.schedule(deadline: .now() + interval, repeating: interval, leeway: .seconds(1))
            let ping = frame(["event": "ping"])
            timer.setEventHandler { [weak self] in self?.broadcast(ping) }
            timer.resume()
            pingTimer = timer
        } else if !streaming, let timer = pingTimer {
            timer.cancel()
            pingTimer = nil
        }
    }

    private func read(_ client: Client) {
        client.connection.receive(minimumIncompleteLength: 1, maximumLength: Constants.readChunk) { [weak self, weak client] data, _, done, error in
            guard let self, let client else { return }
            if let data { client.buffer.append(data) }
            if error != nil { return client.connection.cancel() }
            switch parseRequest(client.buffer) {
            case .incomplete: done ? client.connection.cancel() : read(client)
            case .bad(let status): respond(client, status)
            case .done(let request): route(request, client)
            }
        }
    }

    // MARK: Requests

    private func route(_ request: Request, _ client: Client) {
        guard isTrustedHost(request.headers["host"]) else { return respond(client, 403) }
        let fromLink = request.query["code"].map { sameCode($0, code) } ?? false
        let fromCookie = cookieValue(request.headers["cookie"], name: Constants.cookieName).map { sameCode($0, code) } ?? false
        guard fromLink || fromCookie || !codeRequired else {
            return respond(client, 403, ["Content-Type: text/plain; charset=utf-8"],
                           body: Data("Open the link from YarixAmp: Preferences, Plug-ins, YarixAmp Remote, Configure.\n".utf8))
        }
        let head = request.method == "HEAD"
        switch (request.method, request.path) {
        case ("GET", "/"), ("HEAD", "/"):
            var headers = ["Content-Type: text/html; charset=utf-8", "Content-Security-Policy: \(csp)", "X-Frame-Options: DENY"]
            if fromLink, codeRequired {
                headers.append("Set-Cookie: \(Constants.cookieName)=\(code); Path=/; Max-Age=\(Constants.cookieMaxAge); HttpOnly; SameSite=Strict")
            }
            respond(client, 200, headers, body: page, head: head)
        case ("GET", "/events"):
            stream(client)
        case ("HEAD", "/events"):
            respond(client, 200, head: true)
        case ("POST", "/command"):
            // Same origin only: no CORS, a JSON body (a cross-site form can't send one) and the page's own Origin
            if let origin = request.headers["origin"], origin != "http://\(request.headers["host"] ?? "")" { return respond(client, 403) }
            guard !viewOnly else { return respond(client, 403) }
            guard request.headers["content-type"]?.lowercased().hasPrefix("application/json") == true else { return respond(client, 415) }
            guard let command = validCommand(request.body) else { return respond(client, 400) }
            guard allowCommand() else { return respond(client, 429) }
            emit(command)
            respond(client, 204)
        default:
            respond(client, 404)
        }
    }

    private func allowCommand() -> Bool {
        let now = ProcessInfo.processInfo.systemUptime
        if now - commandWindow.start >= 1 { commandWindow = (now, 0) }
        commandWindow.count += 1
        return commandWindow.count <= Constants.commandsPerSecond
    }

    private static let reasons = [200: "OK", 204: "No Content", 400: "Bad Request", 403: "Forbidden", 404: "Not Found",
                                  413: "Payload Too Large", 415: "Unsupported Media Type", 429: "Too Many Requests",
                                  431: "Request Header Fields Too Large", 501: "Not Implemented"]

    private func respond(_ client: Client, _ status: Int, _ headers: [String] = [], body: Data = Data(), head: Bool = false) {
        let lines = ["HTTP/1.1 \(status) \(Self.reasons[status] ?? "Error")", "Content-Length: \(body.count)", "Connection: close",
                     "Cache-Control: no-store", "X-Content-Type-Options: nosniff", "Referrer-Policy: no-referrer"] + headers
        var data = Data((lines.joined(separator: "\r\n") + "\r\n\r\n").utf8)
        if !head { data.append(body) }
        let connection = client.connection
        connection.send(content: data, contentContext: .finalMessage, isComplete: true, completion: .contentProcessed { _ in connection.cancel() })
    }

    private func stream(_ client: Client) {
        client.stream = true
        var data = Data(["HTTP/1.1 200 OK", "Content-Type: text/event-stream", "Cache-Control: no-store",
                         "X-Content-Type-Options: nosniff", "", ""].joined(separator: "\r\n").utf8)
        data.append(frame(["event": "remote", "access": viewOnly ? "view" : "control"]))
        if let track = frames["track"] { data.append(track) }
        data.append(frame(stateEvent()))
        for name in ["volume", "options", "balance", "eq", "playlist"] { if let event = frames[name] { data.append(event) } }
        send(data, to: client)
        updatePing()
        watchClose(client)
    }

    /// A page that closes its stream is gone at once, not at the next event
    private func watchClose(_ client: Client) {
        client.connection.receive(minimumIncompleteLength: 1, maximumLength: Constants.readChunk) { [weak self, weak client] _, _, done, error in
            guard let self, let client else { return }
            done || error != nil ? client.connection.cancel() : watchClose(client)
        }
    }

    private func frame(_ event: [String: Any]) -> Data {
        var data = Data("data: ".utf8)
        data.append((try? JSONSerialization.data(withJSONObject: event)) ?? Data("{}".utf8))
        data.append(Data("\n\n".utf8))
        return data
    }

    private func broadcast(_ data: Data) { clients.filter(\.stream).forEach { send(data, to: $0) } }

    private func send(_ data: Data, to client: Client) {
        let connection = client.connection
        connection.send(content: data, completion: .contentProcessed { error in if error != nil { connection.cancel() } })
    }

    // MARK: Page

    private func loadPage() {
        let resources = Bundle.main.executableURL?.deletingLastPathComponent().deletingLastPathComponent()
            .appendingPathComponent("Resources/\(Constants.pageFile)")
        guard let url = resources, let data = try? Data(contentsOf: url), let html = String(data: data, encoding: .utf8) else {
            log("\(Constants.pageFile) is missing from the plug-in's Resources")
            page = Data("YarixAmp Remote: the page is missing; reinstall the plug-in.\n".utf8)
            csp = "default-src 'none'"
            return
        }
        page = data
        csp = contentSecurityPolicy(html)
    }

    // MARK: Link

    /// The link for a phone (the IP address: older phones can't resolve .local), or why there is none
    private func refreshLink() {
        let link: String
        if let listenError {
            link = listenError
        } else if let host = address(matching: isLocalAddress) ?? localHostName() {
            link = url(host)
        } else {
            link = "No local network: connect to Wi-Fi or Ethernet"
        }
        if link != savedLink {
            savedLink = link
            emit(["cmd": "setting", "key": Constants.linkKey, "value": link])
        }
        // The Mac's tailnet address works from anywhere for the user's devices that run Tailscale
        let tailscaleLink = !tailscale ? "Off: turn on Allow Tailscale"
            : listenError ?? address(matching: isTailscaleAddress).map(url) ?? "Tailscale is not running on this Mac"
        if tailscaleLink != savedTailscaleLink {
            savedTailscaleLink = tailscaleLink
            emit(["cmd": "setting", "key": Constants.tailscaleLinkKey, "value": tailscaleLink])
        }
    }

    private func url(_ host: String) -> String {
        let query = codeRequired ? "?code=" + (code.addingPercentEncoding(withAllowedCharacters: .alphanumerics) ?? code) : ""
        return "http://\(host):\(port)/\(query)"
    }

    private func localHostName() -> String? {
        (SCDynamicStoreCopyLocalHostName(nil) as String?).map { $0 + ".local" }
    }

    /// The Mac's first IPv4 address of a kind on an active interface (en0 first: usually Wi-Fi or Ethernet)
    private func address(matching kind: ([UInt8]) -> Bool) -> String? {
        var list: UnsafeMutablePointer<ifaddrs>?
        guard getifaddrs(&list) == 0, let first = list else { return nil }
        defer { freeifaddrs(list) }
        var found: [(name: String, address: String)] = []
        for pointer in sequence(first: first, next: { $0.pointee.ifa_next }) {
            let entry = pointer.pointee
            guard let address = entry.ifa_addr, address.pointee.sa_family == UInt8(AF_INET),
                  entry.ifa_flags & UInt32(IFF_UP | IFF_RUNNING) == UInt32(IFF_UP | IFF_RUNNING),
                  entry.ifa_flags & UInt32(IFF_LOOPBACK) == 0 else { continue }
            let bytes = address.withMemoryRebound(to: sockaddr_in.self, capacity: 1) { withUnsafeBytes(of: $0.pointee.sin_addr) { [UInt8]($0) } }
            guard kind(bytes) else { continue }
            found.append((String(cString: entry.ifa_name), bytes.map(String.init).joined(separator: ".")))
        }
        return (found.first { $0.name == "en0" } ?? found.first)?.address
    }
}

/// Hashes of the page's inline script and style: the browser runs those and nothing else
func contentSecurityPolicy(_ html: String) -> String {
    func hash(_ tag: String) -> String {
        guard let open = html.range(of: "<\(tag)>"), let close = html.range(of: "</\(tag)>", range: open.upperBound..<html.endIndex) else { return "'none'" }
        return "'sha256-\(Data(SHA256.hash(data: Data(html[open.upperBound..<close.lowerBound].utf8))).base64EncodedString())'"
    }
    return "default-src 'none'; script-src \(hash("script")); style-src \(hash("style")); img-src data:; font-src data:; connect-src 'self'; "
        + "base-uri 'none'; form-action 'none'; frame-ancestors 'none'"
}

// MARK: - Self-test

private func selftest() {
    func check(_ ok: Bool, _ what: String) {
        guard !ok else { return }
        FileHandle.standardError.write(Data("selftest failed: \(what)\n".utf8))
        exit(1)
    }
    // HTTP
    let get = Data("GET /events?code=a%20b HTTP/1.1\r\nHost: mac.local:8095\r\nCookie: x=1; yarixamp_remote=abc\r\n\r\n".utf8)
    if case .done(let request) = parseRequest(get) {
        check(request.method == "GET" && request.path == "/events" && request.query["code"] == "a b", "request line and query")
        check(cookieValue(request.headers["cookie"], name: Constants.cookieName) == "abc", "cookie")
    } else { check(false, "GET parses") }
    if case .incomplete = parseRequest(Data("GET / HTTP/1.1\r\nHost: x".utf8)) {} else { check(false, "partial request waits") }
    if case .bad(431) = parseRequest(Data(("GET / HTTP/1.1\r\nX: " + String(repeating: "a", count: 9000)).utf8)) {} else { check(false, "header limit") }
    if case .bad(413) = parseRequest(Data("POST /command HTTP/1.1\r\nContent-Length: 5000\r\n\r\n".utf8)) {} else { check(false, "body limit") }
    if case .bad(400) = parseRequest(Data("GARBAGE\r\n\r\n".utf8)) {} else { check(false, "bad request line") }
    let post = Data("POST /command HTTP/1.1\r\nContent-Length: 14\r\n\r\n{\"cmd\":\"next\"}".utf8)
    if case .done(let request) = parseRequest(post) { check(validCommand(request.body)?["cmd"] as? String == "next", "POST body") } else { check(false, "POST parses") }
    if case .incomplete = parseRequest(post.dropLast(3)) {} else { check(false, "body still coming") }
    // Access code
    check(sameCode("k3m9x2qp", "k3m9x2qp") && !sameCode("k3m9x2qq", "k3m9x2qp") && !sameCode("k3m9", "k3m9x2qp") && !sameCode("", ""), "code compare")
    // Addresses
    let local: [[UInt8]] = [[192, 168, 1, 2], [10, 0, 0, 1], [172, 16, 0, 1], [172, 31, 255, 1], [127, 0, 0, 1], [169, 254, 3, 4],
                            [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1], [0xfe, 0x80] + Array(repeating: 0, count: 13) + [1],
                            [0xfd] + Array(repeating: 0, count: 15), Array(repeating: 0, count: 10) + [0xff, 0xff, 10, 1, 2, 3]]
    let remote: [[UInt8]] = [[8, 8, 8, 8], [172, 15, 0, 1], [172, 32, 0, 1], [100, 64, 0, 1], [192, 169, 0, 1], [],
                             [0x20, 0x01, 0x0d, 0xb8] + Array(repeating: 0, count: 12), Array(repeating: 0, count: 10) + [0xff, 0xff, 1, 1, 1, 1]]
    check(local.allSatisfy(isLocalAddress), "local addresses pass")
    check(!remote.contains(where: isLocalAddress), "other addresses are refused")
    let tailnet: [[UInt8]] = [[100, 64, 0, 1], [100, 127, 255, 254], [100, 101, 2, 3], Array(repeating: 0, count: 10) + [0xff, 0xff, 100, 80, 1, 2]]
    check(tailnet.allSatisfy(isTailscaleAddress), "Tailscale addresses pass when allowed")
    check(![[100, 63, 255, 255], [100, 128, 0, 1], [101, 64, 0, 1], [192, 168, 1, 2], []].contains(where: isTailscaleAddress), "only 100.64.0.0/10 is Tailscale's")
    // Host: addresses and local names pass, a public name (DNS rebinding) doesn't
    let trusted = ["192.168.1.5:8095", "100.101.2.3:8095", "[fe80::1]:8095", "Mac-mini.local:8095", "mac.local.:8095",
                   "mac.tail1234.ts.net:8095", "localhost:8095", "10.0.0.2"]
    check(trusted.allSatisfy(isTrustedHost), "local hosts pass")
    check(![nil, "", "evil.example:8095", "local.evil.example", "192.168.1.5.evil.example", "[fe80::1", "[evil]:8095"]
        .contains(where: isTrustedHost), "public names are refused")
    // Commands
    func command(_ json: String) -> [String: Any]? { validCommand(Data(json.utf8)) }
    check(command(#"{"cmd":"play","index":3}"#)?["index"] as? Int == 3, "play index")
    check(command(#"{"cmd":"play","req":"x"}"#)?.count == 1, "extra fields dropped")
    check(command(#"{"cmd":"volume","value":79.6}"#)?["value"] as? Int == 80, "volume rounded")
    check(command(#"{"cmd":"balance","value":-100}"#)?["value"] as? Int == -100, "balance")
    check(command(#"{"cmd":"options","repeat":true}"#)?["repeat"] as? Bool == true, "options")
    check(command(#"{"cmd":"eq","on":false,"auto":true,"preset":"Rock"}"#)?.count == 4, "eq")
    let refused = [#"{"cmd":"play","index":0}"#, #"{"cmd":"play","index":1.5}"#, #"{"cmd":"play","index":true}"#,
                   #"{"cmd":"volume","value":101}"#, #"{"cmd":"balance","value":-101}"#, #"{"cmd":"seek","seconds":-1}"#,
                   #"{"cmd":"options"}"#, #"{"cmd":"options","shuffle":"yes"}"#, #"{"cmd":"options","shuffle":1}"#,
                   #"{"cmd":"eq"}"#, #"{"cmd":"eq","on":1}"#, #"{"cmd":"eq","auto":"yes"}"#, #"{"cmd":"eq","preset":""}"#,
                   #"{"cmd":"enqueue","url":"file:///etc/passwd"}"#, #"{"cmd":"setting","key":"code","value":""}"#, "[]", "nope"]
    check(refused.allSatisfy { command($0) == nil }, "bad commands refused")
    // CSP
    let csp = contentSecurityPolicy("<style>a{}</style><script>1</script>")
    check(csp.contains("script-src 'sha256-") && csp.contains("style-src 'sha256-") && csp.hasPrefix("default-src 'none'"), "CSP hashes")
    print("gen_remote selftest: ok")
}

// MARK: - Main

if CommandLine.arguments.contains("--selftest") {
    selftest()
    exit(0)
}

signal(SIGPIPE, SIG_IGN)
private let remote = Remote()
Thread.detachNewThread {
    while let line = readLine() { remote.queue.async { remote.handle(line) } }
    remote.queue.async { remote.shutdown() }
}
dispatchMain()
