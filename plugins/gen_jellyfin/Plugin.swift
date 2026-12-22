import Foundation

@main @MainActor
final class Plugin {
    private var server: URL?
    private var settings = [String: String]()
    private var cache: URL?
    private var offline = true
    private var generation = 0
    private var upcoming = ContinuousClock.now
    private var signIn: Task<Void, Never>?
    private var loading: Task<Void, Never>?
    private var resolving: Task<Void, Never>?
    private var requests: [Int: Task<Void, Never>] = [:]
    private var catalog: Catalog?
    private var refreshed: ContinuousClock.Instant?
    private var snapshots: [String: [JSON]] = [:]
    private var ranges: [String: [JSON]] = [:]
    var online: Jellyfin? { offline ? nil : client }
    private lazy var editor = Editor(self)
    private let playback = Relay()
    private lazy var reporter = Reporting { [weak self] in self?.send(["cmd":"get"]) }
    private(set) var client: Jellyfin?
    private var ready = false

    static func main() {
        let plugin = Plugin()
        DispatchQueue.global().async {
            while let line = readLine() {
                guard let obj = try? JSONSerialization.jsonObject(with: Data(line.utf8)) as? JSON,
                      let event = obj["event"] as? String else { continue }
                if event == "quit" { break }
                DispatchQueue.main.sync { plugin.handle(event, obj) }
            }
            DispatchQueue.main.sync { plugin.shutdown() }
        }
        dispatchMain()
    }

    private func shutdown() {
        playback.stop()
        reporter.finish()
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.65) { exit(0) }
        Task { await reporter.drain(); exit(0) }
    }

    // The host silently drops the 21st line in a second, including cached browse answers.
    func send(_ command: JSON) {
        guard let data = try? JSONSerialization.data(withJSONObject: command, options: [.withoutEscapingSlashes]),
              data.count < 1 << 20 else { return }
        let now = ContinuousClock.now
        let when = max(now, upcoming)
        upcoming = when + .milliseconds(53)
        let stamp = generation
        Task {
            if when > now { try? await Task.sleep(until: when, clock: .continuous) }
            guard stamp == generation else { return }
            FileHandle.standardOutput.write(data + Data([10]))
        }
    }

    func status(_ text: String) {
        let clipped = String(text.prefix(180))
        if settings["status"] != clipped {
            send(["cmd":"setting", "key":"status", "value":clipped])
            settings["status"] = clipped
        }
    }

    func changed() {
        // Keep pages of a browse already under way consistent until the next offset zero.
        send(["cmd":"library_changed"])
    }

    private func reset() {
        generation += 1
        upcoming = .now
        signIn?.cancel()
        signIn = nil
        loading?.cancel()
        loading = nil
        resolving?.cancel()
        resolving = nil
        requests.values.forEach { $0.cancel() }
        requests = [:]
        snapshots = [:]
        ranges = [:]
        client?.session.invalidateAndCancel()
        client = nil
        editor.reset()
        playback.stop()
        reporter.finish()
        catalog = nil
        refreshed = nil
        ready = true
    }

    private func handle(_ event: String, _ obj: JSON) {
        switch event {
        case "hello", "settings":
            if event == "hello" {
                if let path = obj["cache"] as? String, path.hasPrefix("/") { cache = URL(fileURLWithPath: path, isDirectory: true) }
                if let supports = obj["supports"] as? [String], !Set(["library.source","track.resolve","menu.items"]).isSubset(of: supports) {
                    send(["cmd":"status","text":"Jellyfin needs YarixAmp 0.20."])
                    return
                }
            }
            let next = obj["settings"] as? [String: String] ?? [:]
            let newServer = try? Account.address(next["server"] ?? "")
            let newOffline = obj["offline"] as? Bool ?? true
            let reload = event == "hello" || newServer != server || newOffline != offline
            settings = next
            guard reload else { return }
            reset()
            if event == "hello" {
                send(["cmd":"window","id":"jellyfin","title":"Jellyfin Playlists","height":290])
                send(["cmd":"menu","items":Editor.menu])
            }
            server = newServer
            offline = newOffline
            guard let server else {
                if event != "hello" { status("Enter your Jellyfin HTTPS address."); changed() }
                return
            }
            let stamp = generation
            ready = false
            signIn = Task {
                do {
                    try await Task.sleep(for: .milliseconds(150))
                    let login = try await Task.detached { try Login.load(server) }.value
                    guard stamp == generation, !Task.isCancelled else { return }
                    if let login { await connect(login) }
                    else { ready = true; status("Use Quick Connect or sign in."); changed() }
                } catch {
                    if stamp == generation && !Task.isCancelled { ready = true; status(Failure.describe(error)) }
                }
            }
        case "window_shown", "window_hidden", "window_click", "window_control", "playlist", "menu_click":
            editor.handle(event, obj)
        case "button":
            switch obj["key"] as? String {
            case "quick": authenticate(quick: true)
            case "login": authenticate(quick: false)
            case "disconnect": disconnect()
            case "refresh":
                guard let client else { status(Failure.signIn.message); return }
                refresh(client, force: true)
            default: break
            }
        case "browse", "search":
            guard let id = obj["request"] as? Int, let offset = obj["offset"] as? Int, offset >= 0 else { return }
            let folder = obj["folder"] as? String ?? ""
            let query = obj["query"] as? String
            request(id, folder, query, offset)
        case "resolve":
            if let url = obj["url"] as? String { resolve(url) }
        case "track":
            if obj["sampleRate"] != nil {
                let trackURL = obj["url"] as? String ?? ""
                reporter.loaded(trackURL, client: playback.loaded(trackURL) ? online : nil)
            }
        case "state":
            if let state = obj["state"] as? String, let position = obj["position"] as? Double {
                if state == "stopped" { playback.ended() }
                reporter.state(state, position)
            }
        case "seek":
            if let position = obj["position"] as? Double { reporter.seek(position) }
        default: break
        }
    }

    private func connect(_ login: Login) async {
        let current = Jellyfin(login)
        client = current
        if let file = catalogFile(current) {
            let saved = await Task.detached { Catalog.read(file, scope: current.scope) }.value
            guard current === client, !Task.isCancelled else { return }
            catalog = saved
        }
        ready = true
        editor.connected()
        let saved = catalog.map { "Offline. \($0.tracks.count) saved songs." } ?? "Offline. No saved music yet."
        status(offline ? saved : "Connected as \(login.account.name)")
        changed()
    }

    private func authenticate(quick: Bool) {
        guard let server else { status("Enter your Jellyfin HTTPS address."); return }
        guard !offline else { status(Failure.offline.message); return }
        let user = settings["username"] ?? ""
        if !quick && user.isEmpty { status("Enter your username."); return }
        let credentials = quick ? nil : (user, settings["password"] ?? "")
        signIn?.cancel()
        let stamp = generation
        if settings["password"]?.isEmpty == false { send(["cmd":"setting","key":"password","value":""]) }
        status("Signing in...")
        signIn = Task {
            do {
                let account = Account(server: server, deviceID: UUID(), userID: "", name: "")
                let login = try await Jellyfin(Login(account: account, token: "")).authenticate(credentials) { code in
                    if stamp == self.generation && !Task.isCancelled { self.status("Approve code \(code) in Jellyfin.") }
                }
                try Task.checkCancellation()
                guard stamp == generation else { return }
                try login.save()
                signIn = nil
                reset()
                ready = false
                await connect(login)
            } catch {
                if stamp == generation && !Task.isCancelled { ready = true; status(Failure.describe(error)) }
            }
        }
    }

    private func disconnect() {
        guard let server else { return }
        let old = client
        do { try Login.remove(server) }
        catch { status(Failure.describe(error)); return }
        if let old, let file = catalogFile(old) { try? FileManager.default.removeItem(at: file) }
        reset()
        send(["cmd":"setting","key":"password","value":""])
        status("Signed out on this Mac.")
        changed()
        if let old, !offline {
            let stamp = generation
            Task {
                let logout = old.freshSession()
                do { _ = try await logout.data(logout.request("Sessions/Logout", method:"POST")) }
                catch { if generation == stamp { status("Removed locally. Server sign-out unconfirmed.") } }
            }
        }
    }

    private func catalogFile(_ client: Jellyfin) -> URL? {
        cache?.appendingPathComponent(client.scope, isDirectory: true).appendingPathComponent("music.json")
    }

    private func refresh(_ current: Jellyfin, force: Bool = false) {
        if offline { if force { status(Failure.offline.message) }; return }
        if loading != nil { return }
        if !force, let refreshed, .now < refreshed + .seconds(300) { return }
        if force { status("Refreshing music...") }
        loading = Task {
            defer { if current === client { loading = nil } }
            do {
                let rows = try await current.songs("music")
                let fresh = await Task.detached { Catalog(rows) }.value
                guard current === client, !Task.isCancelled else { return }
                let different = rows != catalog?.tracks
                catalog = fresh
                refreshed = .now
                status("\(current.account.name) · \(rows.count) songs")
                if different || force { changed() }
                if let file = catalogFile(current), different || !FileManager.default.fileExists(atPath:file.path) {
                    let encoded = try await Task.detached { try JSONEncoder().encode(rows) }.value
                    guard current === client, !Task.isCancelled else { return }
                    try FileManager.default.createDirectory(at: file.deletingLastPathComponent(), withIntermediateDirectories:true)
                    try encoded.write(to: file, options: .atomic)
                }
            } catch {
                if current === client && !Task.isCancelled {
                    status(Failure.describe(error) + (catalog == nil ? "" : " Showing saved music."))
                }
            }
        }
    }

    private func resolve(_ url: String) {
        resolving?.cancel()
        let stamp = generation
        let task = Task {
            do {
                for _ in 0..<100 where !ready { try await Task.sleep(for: .milliseconds(20)) }
                guard !offline else { throw Failure.offline }
                guard let current = client else { throw Failure.signIn }
                guard let entry = Entry(url, scope: current.scope) else { throw Failure("Invalid track or different Jellyfin account.") }
                let source = try await AudioSource.open(entry, album: catalog?.albums[Entry.url(current.scope, entry.id, entry.type)], client: current)
                try Task.checkCancellation()
                guard current === client else { return }
                let answer = try await playback.resolve(url, source: source)
                try Task.checkCancellation()
                send(answer)
            } catch {
                if !Task.isCancelled && stamp == generation { send(["cmd":"resolved","url":url,"error":Failure.describe(error)]) }
            }
            if !Task.isCancelled { resolving = nil }
        }
        resolving = task
        Task {
            try? await Task.sleep(for: .seconds(9))
            if resolving == task {
                task.cancel()
                resolving = nil
                send(["cmd":"resolved","url":url,"error":"Jellyfin took too long. Try again."])
            }
        }
    }

    private func request(_ id: Int, _ folder: String, _ query: String?, _ offset: Int) {
        requests[id] = Task {
            defer { if !Task.isCancelled { requests[id] = nil } }
            do {
                for _ in 0..<100 where !ready { try await Task.sleep(for: .milliseconds(20)) }
                guard let current = client else { throw Failure.signIn }
                let key = query.map { "search/" + $0 } ?? folder
                let rows: [JSON]
                if offset > 0, let snapshot = snapshots[key] { rows = snapshot }
                else {
                    rows = try await browse(current, folder, query)
                    guard current === client, !Task.isCancelled else { return }
                }
                page(id, key, rows, offset)
            } catch {
                if !Task.isCancelled { send(["cmd":"items","request":id,"error":Failure.describe(error)]) }
            }
        }
        Task {
            try? await Task.sleep(for: .seconds(9))
            if let task = requests.removeValue(forKey: id) {
                task.cancel()
                send(["cmd":"items","request":id,"error":"Jellyfin took too long. Try again."])
            }
        }
    }

    private func browse(_ current: Jellyfin, _ folder: String, _ query: String?) async throws -> [JSON] {
        if let rows = ranges[folder], query == nil { return rows }
        if folder.isEmpty && query == nil {
            refresh(current)
            if offline { return Catalog.top(playlists: nil) }
            do { return Catalog.top(playlists: try await current.playlists()) }
            catch {
                guard current === client, !Task.isCancelled else { throw CancellationError() }
                // A playlist error shouldn't hide a usable cached catalog.
                status("Playlists: " + Failure.describe(error))
                return Catalog.top(playlists: [])
            }
        }
        if folder == "music" || folder == "artists" || folder.hasPrefix("artist/") || folder.hasPrefix("album/") || query != nil {
            refresh(current)
            if catalog == nil { await loading?.value }
            guard let catalog else { throw Failure(offline ? "No saved music for this account." : settings["status"] ?? "Refresh music.") }
            if let query { return await Task.detached { catalog.search(query).map(\.fields) }.value }
            if let rows = catalog.browse(folder) { return rows }
        }
        guard !offline else { throw Failure.offline }
        switch folder {
        case "favorites", "recent": return try await current.songs(folder).map(\.fields)
        default:
            if folder.hasPrefix("list/"), let id = itemID(String(folder.dropFirst(5))) {
                let rows = try await current.entries(id)
                var counts: [String: Int] = [:]
                return rows.compactMap { row in
                    guard let track = row.track(current.scope) else { return nil }
                    var fields = track.fields
                    counts[track.url, default: 0] += 1
                    let count = counts[track.url]!
                    if count > 1 { fields["url"] = track.url + "?copy=\(count)" }
                    return fields
                }
            }
            throw Failure("Folder unavailable. Go back and try again.")
        }
    }

    private func page(_ id: Int, _ key: String, _ rows: [JSON], _ offset: Int) {
        var items = rows
        if rows.count > 10_000 {
            if ranges.count >= 100 { ranges.removeAll() }
            items = stride(from: 0, to: rows.count, by: 5000).map { first in
                let end = min(first + 5000, rows.count)
                let folder = "part/" + UUID().uuidString
                ranges[folder] = Array(rows[first..<end])
                return ["folder": folder, "title":"\(first + 1) to \(end)"]
            }
        }
        let start = min(offset, items.count)
        var end = min(start + 1000, items.count)
        while end > start {
            let data = try? JSONSerialization.data(withJSONObject: Array(items[start..<end]))
            if let data, data.count < 1_000_000 { break }
            end = start + (end - start)/2
        }
        if end == start && start < items.count {
            send(["cmd":"items","request":id,"error":"An item exceeds the Library message limit."])
            return
        }
        if end < items.count {
            if snapshots.count >= 6 { snapshots.removeAll() }
            snapshots[key] = items
        } else { snapshots[key] = nil }
        send(["cmd":"items","request":id,"items":Array(items[start..<end]),"more":end < items.count])
    }
}
