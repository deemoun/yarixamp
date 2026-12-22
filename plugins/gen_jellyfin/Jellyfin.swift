import Foundation
import CryptoKit
import Security

let pluginID = "com.yarixamp.plugin.jellyfin"
typealias JSON = [String: Any]

struct Failure: Error {
    let message: String
    init(_ text: String) { message = text }
    static let signIn = Failure("Sign in to Jellyfin under Plug-ins > General Purpose > Configure.")
    static let offline = Failure("Jellyfin is offline.")
    static func describe(_ error: Error) -> String {
        if let failure = error as? Failure { return failure.message }
        if error is DecodingError { return "Unexpected Jellyfin response." }
        return "Can't reach Jellyfin. Check the address and connection."
    }
}

func itemID(_ value: String) -> String? {
    let id = value.replacingOccurrences(of: "-", with: "")
    guard id.utf8.count == 32, id.utf8.allSatisfy({ $0 < 128 }), id.allSatisfy(\.isHexDigit) else { return nil }
    return id.lowercased()
}

struct Account: Codable, Equatable {
    let server: URL
    let deviceID: UUID
    let userID: String
    let name: String

    var scope: String {
        SHA256.hash(data: Data("\(server.absoluteString)\n\(userID)".utf8)).prefix(16)
            .map { String(format: "%02x", $0) }.joined()
    }

    static func address(_ value: String) throws -> URL {
        var text = value.trimmingCharacters(in: .whitespacesAndNewlines)
        if !text.contains("://") { text = "https://" + text }
        guard var url = URLComponents(string: text), let host = url.host, !host.isEmpty,
              url.user == nil, url.password == nil,
              url.scheme?.lowercased() == "https" ||
              (url.scheme == "http" && ["127.0.0.1", "localhost", "[::1]"].contains(host)) else {
            throw Failure("Enter the HTTPS address of your Jellyfin server.")
        }
        url.query = nil
        url.fragment = nil
        var path = url.path.split(separator: "/")
        if let web = path.firstIndex(of: "web") { path.removeSubrange(web...) }
        url.path = path.isEmpty ? "" : "/" + path.joined(separator: "/")
        guard let result = url.url else { throw Failure("Invalid server address.") }
        return result
    }
}

struct Login: Codable {
    let account: Account
    let token: String

    private static func key(_ server: URL) -> [String: Any] {
        [kSecClass as String: kSecClassGenericPassword, kSecAttrService as String: pluginID,
         kSecAttrAccount as String: server.absoluteString]
    }

    private static func read(_ key: [String: Any]) throws -> Data? {
        var query = key
        query[kSecReturnData as String] = true
        var value: CFTypeRef?
        let result = SecItemCopyMatching(query as CFDictionary, &value)
        if result == errSecItemNotFound { return nil }
        guard result == errSecSuccess, let data = value as? Data else {
            throw Failure("Keychain unavailable (\(result)).")
        }
        return data
    }

    private func validate() throws {
        guard try Account.address(account.server.absoluteString) == account.server,
              itemID(account.userID) != nil, !token.isEmpty,
              token.utf8.allSatisfy({ (33...126).contains($0) && $0 != 34 && $0 != 92 }) else {
            throw Failure("Incomplete Jellyfin sign-in.")
        }
    }

    static func load(_ server: URL) throws -> Login? {
        guard let data = try read(key(server)) else { return nil }
        let login = try JSONDecoder().decode(Login.self, from: data)
        try login.validate()
        guard login.account.server == server else { throw Failure.signIn }
        return login
    }

    func save() throws {
        try validate()
        let key = Self.key(account.server)
        var item = key
        let data = try JSONEncoder().encode(self)
        item[kSecAttrAccessible as String] = kSecAttrAccessibleWhenUnlockedThisDeviceOnly
        item[kSecValueData as String] = data
        let add = SecItemAdd(item as CFDictionary, nil)
        let result = add == errSecDuplicateItem
            ? SecItemUpdate(key as CFDictionary, [kSecValueData: data] as CFDictionary) : add
        guard result == errSecSuccess else { throw Failure("Can't save to Keychain (\(result)).") }
    }

    static func remove(_ server: URL) throws {
        let result = SecItemDelete(key(server) as CFDictionary)
        guard result == errSecSuccess || result == errSecItemNotFound else {
            throw Failure("Can't remove the Keychain login (\(result)).")
        }
    }
}

private final class NoRedirects: NSObject, URLSessionTaskDelegate {
    func urlSession(_ session: URLSession, task: URLSessionTask, willPerformHTTPRedirection response: HTTPURLResponse,
                    newRequest request: URLRequest, completionHandler: @escaping (URLRequest?) -> Void) {
        completionHandler(nil)
    }
}

final class Jellyfin: @unchecked Sendable {
    let account: Account
    let scope: String
    let session: URLSession
    private let token: String

    init(_ login: Login) {
        account = login.account
        scope = account.scope
        token = login.token
        let configuration = URLSessionConfiguration.ephemeral
        configuration.urlCache = nil
        configuration.httpCookieStorage = nil
        configuration.urlCredentialStorage = nil
        configuration.timeoutIntervalForRequest = 7
        configuration.timeoutIntervalForResource = 30
        session = URLSession(configuration: configuration, delegate: NoRedirects(), delegateQueue: nil)
    }

    func freshSession() -> Jellyfin { Jellyfin(Login(account: account, token: token)) }

    deinit { session.invalidateAndCancel() }

    func request(_ path: String, _ query: [String: String] = [:], method: String = "GET",
                 body: JSON? = nil) throws -> URLRequest {
        var url = account.server.appending(path: path)
        if !query.isEmpty { url.append(queryItems: query.map { URLQueryItem(name: $0.key, value: $0.value) }) }
        var request = URLRequest(url: url)
        request.httpMethod = method
        var auth = "MediaBrowser Client=\"YarixAmp\", Device=\"Mac\", DeviceId=\"\(account.deviceID.uuidString)\", Version=\"1.0.0\""
        if !token.isEmpty { auth += ", Token=\"\(token)\"" }
        request.setValue(auth, forHTTPHeaderField: "Authorization")
        request.setValue("YarixAmp/1.0.0 Jellyfin", forHTTPHeaderField: "User-Agent")
        if let body {
            request.httpMethod = "POST"
            request.setValue("application/json", forHTTPHeaderField: "Content-Type")
            request.httpBody = try JSONSerialization.data(withJSONObject: body)
        }
        return request
    }

    static func check(_ response: URLResponse) throws {
        switch (response as? HTTPURLResponse)?.statusCode ?? 0 {
        case 200...299: return
        case 300...399: throw Failure("Use the final HTTPS address for your server.")
        case 401: throw Failure.signIn
        case 403: throw Failure("Jellyfin denied this request.")
        case 404: throw Failure("Item or server address not found.")
        case let code: throw Failure("Jellyfin returned HTTP \(code).")
        }
    }

    func data(_ request: URLRequest, limit: Int = 16 << 20) async throws -> Data {
        try Task.checkCancellation()
        let (bytes, response) = try await session.bytes(for: request)
        defer { bytes.task.cancel() }
        try Self.check(response)
        return try await Self.read(bytes, response, limit)
    }

    static func read(_ bytes: URLSession.AsyncBytes, _ response: URLResponse, _ limit: Int) async throws -> Data {
        let large = Failure("Jellyfin response too large.")
        guard response.expectedContentLength <= Int64(limit) else { throw large }
        var data = Data()
        data.reserveCapacity(max(0, Int(response.expectedContentLength)))
        for try await byte in bytes {
            guard data.count < limit else { throw large }
            data.append(byte)
        }
        try Task.checkCancellation()
        return data
    }

    func json<T: Decodable>(_ request: URLRequest) async throws -> T {
        try JSONDecoder().decode(T.self, from: await data(request))
    }

    func authenticate(_ credentials: (String, String)?, show: @MainActor (String) -> Void) async throws -> Login {
        struct Auth: Decodable {
            struct UserInfo: Decodable { let Id, Name: String }
            let User: UserInfo
            let AccessToken: String
        }
        let auth: Auth
        if let (user, password) = credentials {
            auth = try await json(request("Users/AuthenticateByName", body: ["Username": user, "Pw": password]))
        } else {
            struct Pair: Decodable { let Code, Secret: String }
            struct Status: Decodable { let Authenticated: Bool }
            let enabled: Bool = try await json(request("QuickConnect/Enabled"))
            guard enabled else { throw Failure("Quick Connect is disabled. Sign in with your password.") }
            let pair: Pair = try await json(request("QuickConnect/Initiate", method: "POST"))
            guard !pair.Secret.isEmpty, (4...12).contains(pair.Code.count), pair.Code.allSatisfy(\.isNumber) else {
                throw Failure("No valid Quick Connect code received.")
            }
            await show(pair.Code)
            let deadline = ContinuousClock.now + .seconds(300)
            while true {
                try await Task.sleep(for: .seconds(3))
                guard ContinuousClock.now < deadline else { throw Failure("Quick Connect code expired.") }
                let status: Status = try await json(request("QuickConnect/Connect", ["secret": pair.Secret]))
                if status.Authenticated { break }
            }
            auth = try await json(request("Users/AuthenticateWithQuickConnect", body: ["Secret": pair.Secret]))
        }
        return Login(account: Account(server: account.server, deviceID: account.deviceID,
                                      userID: auth.User.Id, name: auth.User.Name), token: auth.AccessToken)
    }
}
