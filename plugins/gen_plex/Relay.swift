import Foundation
import Network

/// YarixAmp plays addresses only, with no headers, and its log can show them. So it gets one on this Mac for each play,
/// and the relay passes its requests on to the server with the token in a header.
@MainActor
final class Relay {
    private struct Source {
        let path: String
        /// Nothing to play: File info's cover
        var audio: String?
        var type = ""
        let cover: String?
        let server: PlexServer
    }
    /// The playing track, the one it crossfades from, and a few the user skipped while they loaded
    private static let kept = 4
    private nonisolated static let chunk = 64 << 10
    private nonisolated static let headerLimit = 8192
    private var listener: NWListener?
    private var sources: [Source] = []
    /// Apart, so a look at File info never pushes out the playing track
    private var covers: [Source] = []
    private var connections: [ObjectIdentifier: NWConnection] = [:]

    func stop() {
        listener?.cancel()
        listener = nil
        sources = []
        covers = []
        connections.values.forEach { $0.cancel() }
    }

    /// The stream and cover for YarixAmp; the path can't be guessed by other programs
    func add(_ track: PlexTrack, on server: PlexServer) async throws -> JSON {
        guard let key = track.partKey else { throw PlexError.notFound }
        let port = try await port()
        let source = Source(path: "/" + UUID().uuidString, audio: key, type: (key as NSString).pathExtension.lowercased(),
                            cover: PlexServer.cover(track), server: server)
        sources = (sources + [source]).suffix(Self.kept)
        let base = "http://127.0.0.1:\(port)\(source.path)"
        var answer = ["stream": "\(base)/audio.\(source.type)"]
        if source.cover != nil { answer["art"] = "\(base)/cover" }
        return answer
    }

    /// The cover alone, for File info
    func cover(_ track: PlexTrack, on server: PlexServer) async throws -> String? {
        guard let cover = PlexServer.cover(track) else { return nil }
        let port = try await port()
        let source = Source(path: "/" + UUID().uuidString, cover: cover, server: server)
        covers = (covers + [source]).suffix(Self.kept)
        return "http://127.0.0.1:\(port)\(source.path)/cover"
    }

    private func port() async throws -> UInt16 {
        if listener == nil {
            let parameters = NWParameters.tcp
            // Nobody else on the network can reach it
            parameters.requiredLocalEndpoint = .hostPort(host: "127.0.0.1", port: .any)
            let new = try NWListener(using: parameters)
            new.newConnectionHandler = { [weak self] connection in
                Task { @MainActor in await self?.serve(connection) }
            }
            new.stateUpdateHandler = { [weak self, weak new] state in
                guard case .failed = state else { return }
                Task { @MainActor in if let self, self.listener === new { self.stop() } }
            }
            new.start(queue: .main)
            listener = new
        }
        for _ in 0..<100 {
            if let port = listener?.port?.rawValue, port != 0 { return port }
            try await Task.sleep(for: .milliseconds(10))
        }
        stop()
        throw PlexError(message: "Can't pass the track to YarixAmp")
    }

    private func serve(_ connection: NWConnection) async {
        connection.start(queue: .main)
        connections[ObjectIdentifier(connection)] = connection
        defer {
            connections[ObjectIdentifier(connection)] = nil
            connection.cancel()
        }
        guard let request = await Self.header(connection) else { return }
        let lines = request.components(separatedBy: "\r\n")
        let words = lines[0].split(separator: " ").map(String.init)
        guard words.count == 3, ["GET", "HEAD"].contains(words[0]),
              let source = (sources + covers).first(where: { words[1].hasPrefix($0.path + "/") }) else {
            await Self.fail(connection, "404 Not Found")
            return
        }
        let target: String
        // Compressed on the way, the length and ranges wouldn't be the file's
        var headers = ["Accept": "*/*", "Accept-Encoding": "identity"]
        switch (String(words[1].dropFirst(source.path.count + 1)), source.cover, source.audio) {
        case ("cover", let cover?, _): target = cover
        case ("audio." + source.type, _, let audio?):
            target = audio
            headers["Range"] = lines.first { $0.lowercased().hasPrefix("range:") }?.dropFirst(6).trimmingCharacters(in: .whitespaces)
        default:
            await Self.fail(connection, "404 Not Found")
            return
        }
        let bytes: URLSession.AsyncBytes, response: HTTPURLResponse
        do { (bytes, response) = try await source.server.open(target, method: words[0], headers: headers) } catch {
            note("Stream: \(PlexError.describe(error))")
            await Self.fail(connection, "502 Bad Gateway")
            return
        }
        defer { bytes.task.cancel() }
        var head = "HTTP/1.1 \(response.statusCode) OK\r\nConnection: close\r\nCache-Control: no-store\r\n"
        for name in ["Content-Type", "Content-Length", "Content-Range", "Accept-Ranges"] {
            if let value = response.value(forHTTPHeaderField: name) { head += "\(name): \(value)\r\n" }
        }
        guard await Self.send(connection, Data((head + "\r\n").utf8)) else { return }
        // Cut short, the connection ends before its Content-Length and YarixAmp asks for that part again
        do { try await Self.pass(bytes, to: connection) } catch { note("Stream: \(PlexError.describe(error))") }
    }

    /// Each part waits until YarixAmp took the one before, so a long track isn't held in memory
    private nonisolated static func pass(_ bytes: URLSession.AsyncBytes, to connection: NWConnection) async throws {
        var part = Data(capacity: chunk)
        for try await byte in bytes {
            part.append(byte)
            if part.count == chunk {
                guard await send(connection, part) else { return }
                part.removeAll(keepingCapacity: true)
            }
        }
        if !part.isEmpty { _ = await send(connection, part) }
    }

    private nonisolated static func header(_ connection: NWConnection) async -> String? {
        // A connection that never asks for anything
        let timeout = Task { try await Task.sleep(for: .seconds(10)); connection.cancel() }
        defer { timeout.cancel() }
        var data = Data()
        while data.count < headerLimit {
            let part = await withCheckedContinuation { done in
                connection.receive(minimumIncompleteLength: 1, maximumLength: headerLimit) { part, _, _, _ in done.resume(returning: part) }
            }
            guard let part, !part.isEmpty else { return nil }
            data += part
            if let end = data.range(of: Data("\r\n\r\n".utf8)) { return String(decoding: data[..<end.lowerBound], as: UTF8.self) }
        }
        return nil
    }

    private nonisolated static func send(_ connection: NWConnection, _ data: Data) async -> Bool {
        await withCheckedContinuation { done in
            connection.send(content: data, completion: .contentProcessed { done.resume(returning: $0 == nil) })
        }
    }

    private nonisolated static func fail(_ connection: NWConnection, _ status: String) async {
        _ = await send(connection, Data("HTTP/1.1 \(status)\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".utf8))
    }
}
