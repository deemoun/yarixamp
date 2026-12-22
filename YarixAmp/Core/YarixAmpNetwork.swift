import Foundation

/// Network settings from Preferences ▸ Setup (Winamp "Internet settings"), applied to every
/// connection YarixAmp opens itself: radio streams and remote playlists.
public enum YarixAmpNetwork {
    /// "No Internet connection available": don't open network streams at all
    public static var isOffline: Bool { PersistenceManager.shared.state.networkOffline }

    /// An http(s) address: what lists from the web may name (not local files, subsonic:// or upnp://)
    public static func isWeb(_ url: URL) -> Bool { ["http", "https"].contains(url.scheme?.lowercased() ?? "") }

    /// Parses Winamp's "Server:Port" proxy field; nil for blank or malformed input.
    public static func parseProxy(_ text: String) -> (host: String, port: Int)? {
        let trimmed = text.trimmingCharacters(in: .whitespaces)
        guard !trimmed.isEmpty else { return nil }
        let withoutScheme = trimmed.replacingOccurrences(of: "http://", with: "")
        let parts = withoutScheme.split(separator: ":", maxSplits: 1).map(String.init)
        guard let host = parts.first, !host.isEmpty else { return nil }
        let port = parts.count == 2 ? Int(parts[1].trimmingCharacters(in: CharacterSet(charactersIn: "/"))) : 80
        guard let port, (1...65535).contains(port) else { return nil }
        return (host, port)
    }

    /// Session configuration with the user's HTTP proxy (or the system settings when blank).
    public static func configuration(from base: URLSessionConfiguration = .default) -> URLSessionConfiguration {
        let config = base
        if let proxy = parseProxy(PersistenceManager.shared.state.httpProxy) {
            config.connectionProxyDictionary = [
                "HTTPEnable": 1,
                "HTTPProxy": proxy.host,
                "HTTPPort": proxy.port,
                "HTTPSEnable": 1,
                "HTTPSProxy": proxy.host,
                "HTTPSPort": proxy.port
            ]
        }
        return config
    }

    /// Shared session for short requests (playlist downloads), rebuilt when the proxy changes.
    private static let sessionLock = NSLock()

    static func onlineSession() throws -> URLSession {
        sessionLock.lock()
        defer { sessionLock.unlock() }
        guard !isOffline else { throw offlineError }
        let proxy = PersistenceManager.shared.state.httpProxy
        if proxy != cachedProxy || cachedSession == nil {
            cachedSession?.invalidateAndCancel()
            cachedSession = URLSession(configuration: configuration(from: .ephemeral))
            cachedProxy = proxy
        }
        return cachedSession!
    }
    private static var cachedSession: URLSession?
    private static var cachedProxy: String?

    @MainActor static func setOffline(_ offline: Bool) {
        sessionLock.withLock {
            PersistenceManager.shared.state.networkOffline = offline
            if offline {
                cachedSession?.invalidateAndCancel()
                cachedSession = nil
            }
        }
        if offline { AudioEngine.shared.stopNetworkPlayback() }
    }

    /// A remote playlist is text: anything bigger is an audio stream behind a playlist address, or junk
    static let maxPlaylistBytes = 1 << 20
    /// A service's JSON or XML answer (Subsonic, radio directories, UPnP, MusicBrainz): a big library's
    /// index is a few MB; past this the server is broken or hostile
    static let maxReplyBytes = 32 << 20
    /// A cover picture
    static let maxImageBytes = 16 << 20
    /// One HLS segment of a radio stream: seconds of audio, well under a MB
    static let maxSegmentBytes = 16 << 20

    /// `session.data(for:)` that gives up past `limit` bytes, so an endless stream can't fill memory
    static func data(for request: URLRequest, limit: Int) async throws -> (Data, URLResponse) {
        let (bytes, response) = try await onlineSession().bytes(for: request)
        defer { bytes.task.cancel() }
        let tooBig = URLError(.dataLengthExceedsMaximum)
        guard response.expectedContentLength <= Int64(limit) else { throw tooBig }
        var data = Data()
        for try await byte in bytes {
            guard data.count < limit else { throw tooBig }
            data.append(byte)
        }
        return (data, response)
    }

    public static let offlineError = URLError(.notConnectedToInternet, userInfo: [
        NSLocalizedDescriptionKey: "Internet access is turned off in Preferences ▸ Setup"
    ])
}
