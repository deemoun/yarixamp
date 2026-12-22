import AppKit

/// Plex in YarixAmp's Library (`library.source`), its tracks played through `track.resolve`
@main @MainActor
final class Plugin {
    /// YarixAmp waits 10 s for an answer
    private static let answerTime: Duration = .seconds(9)
    /// YarixAmp drops the 21st line of a second
    private static let lineTime: Duration = .milliseconds(55)
    private var offline = true
    private var shownStatus: String?
    private var server: PlexServer?
    /// Reads the sign-in; browsing and playing wait for it
    private var loading: Task<Void, Never>?
    private var signingIn: Task<Void, Never>?
    private let relay = Relay()
    private var nextLine = ContinuousClock.now

    static func main() {
        let plugin = Plugin()
        DispatchQueue.global().async {
            while let line = readLine() {
                guard let object = try? JSONSerialization.jsonObject(with: Data(line.utf8)) as? JSON,
                      let event = object["event"] as? String else { continue }
                if event == "quit" { break }
                DispatchQueue.main.async { plugin.handle(event, object) }
            }
            exit(0)
        }
        dispatchMain()
    }

    private func handle(_ event: String, _ object: JSON) {
        switch event {
        case "hello", "settings":
            offline = object["offline"] as? Bool ?? true
            server?.offline = offline
            if offline {
                relay.stop()
                if signingIn != nil {
                    endSignIn()
                    showLogin()
                }
            }
            guard event == "hello" else { return }
            shownStatus = (object["settings"] as? JSON)?["status"] as? String
            loading = Task { await load() }
        case "button":
            switch object["key"] as? String {
            case "signin": signIn()
            case "signout": signOut()
            default: break
            }
        case "browse", "search":
            guard let request = object["request"] as? Int, let offset = object["offset"] as? Int, offset >= 0 else { return }
            answer(["cmd": "items", "request": request]) { server in
                if let query = object["query"] as? String { return ["items": try await server.search(query), "more": false] }
                let page = try await server.browse(object["folder"] as? String ?? "", offset: offset)
                return ["items": page.items, "more": page.more]
            }
        case "track_info":
            guard let request = object["request"] as? Int, let url = object["url"] as? String else { return }
            answer(["cmd": "track_info", "request": request]) { [self] server in
                var (fields, track) = try await server.info(url)
                try Task.checkCancellation()
                guard server === self.server, !offline else { throw PlexError.signedOut }
                fields["art"] = try await relay.cover(track, on: server)
                return fields
            }
        case "resolve":
            guard let url = object["url"] as? String else { return }
            answer(["cmd": "resolved", "url": url]) { [self] server in
                let track = try await server.track(url)
                // Too late, or signed out or offline meanwhile
                try Task.checkCancellation()
                guard server === self.server, !offline else { throw PlexError.signedOut }
                return try await relay.add(track, on: server)
            }
        default: break
        }
    }

    /// Sends what `work` gives, or why not, once and in time. The search for the server's address outlives late work, for the next one
    private func answer(_ command: JSON, _ work: @escaping @MainActor (PlexServer) async throws -> JSON) {
        var answered = false
        func send(_ fields: JSON) {
            guard !answered else { return }
            answered = true
            self.send(command.merging(fields) { $1 })
        }
        let task = Task {
            do {
                await loading?.value
                guard let server else { throw PlexError.signedOut }
                guard !offline else { throw PlexError.offline }
                send(try await work(server))
            } catch {
                send(["error": PlexError.describe(error)])
            }
        }
        Task {
            try? await Task.sleep(for: Self.answerTime)
            send(["error": "Plex took too long: try again"])
            task.cancel()
        }
    }

    private func send(_ command: JSON) {
        guard let data = try? JSONSerialization.data(withJSONObject: command, options: .withoutEscapingSlashes) else { return }
        let time = max(.now, nextLine)
        nextLine = time + Self.lineTime
        Task {
            try? await Task.sleep(until: time, clock: .continuous)
            FileHandle.standardOutput.write(data + Data([10]))
        }
    }

    private func status(_ text: String) {
        guard text != shownStatus else { return }
        shownStatus = text
        send(["cmd": "setting", "key": "status", "value": String(text.prefix(180))])
    }

    // MARK: Signing in and out

    private func load() async {
        do {
            // The Keychain may ask the user first
            let login = try await Task.detached { try Login.load() }.value
            server = login.map(PlexServer.init)
            server?.offline = offline
            showLogin()
            if login != nil { send(["cmd": "library_changed"]) }
        } catch {
            status(PlexError.describe(error))
        }
    }

    private func showLogin() { status(server.map { "Signed in: \($0.login.serverName)" } ?? "Not signed in") }

    private func endSignIn() {
        signingIn?.cancel()
        signingIn = nil
    }

    private func signIn() {
        guard !offline else { return status(PlexError.offline.message) }
        endSignIn()
        signingIn = Task {
            do {
                await loading?.value
                status("Sign in to Plex in your browser...")
                let login = try await Account.signIn(clientID: server?.login.clientID ?? UUID().uuidString) { NSWorkspace.shared.open($0) }
                try Task.checkCancellation()
                try login.save()
                use(PlexServer(login))
                showLogin()
            } catch {
                // Cancelled: what cancelled it shows its own status
                if Task.isCancelled { return }
                status(PlexError.describe(error))
            }
            signingIn = nil
        }
    }

    private func signOut() {
        endSignIn()
        Task {
            // Still reading the Keychain, it would sign in again
            await loading?.value
            do {
                try Login.remove()
                use(nil)
                status("Signed out")
            } catch {
                status(PlexError.describe(error))
            }
        }
    }

    private func use(_ new: PlexServer?) {
        server?.close()
        relay.stop()
        server = new
        send(["cmd": "library_changed"])
    }
}
