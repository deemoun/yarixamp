import Foundation

private enum Constants {
    /// A new track must stay current this long: skipping through tracks or a station's first title updates notify once
    static let settleSeconds = 1.0
    /// YarixAmp truncates longer `notify` text; trimming here keeps stdout within the contract
    static let textLimit = 200
}

private final class Output {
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

private struct Track: Equatable {
    let url: String
    let title: String
    let artist: String
}

private final class Notifier {
    private let queue = DispatchQueue(label: "YarixAmpNotifications")
    private let output = Output()
    private var track: Track?
    private var playing = false
    private var notified: Track?
    private var work: DispatchWorkItem?

    func run() {
        while let line = readLine() {
            guard let data = line.data(using: .utf8),
                  let event = try? JSONSerialization.jsonObject(with: data) as? [String: Any] else { continue }
            let keepRunning = queue.sync { handle(event) }
            if !keepRunning { return }
        }
        queue.sync { cancel() }
    }

    private func handle(_ event: [String: Any]) -> Bool {
        switch event["event"] as? String {
        case "track":
            guard let url = event["url"] as? String else { return true }
            track = Track(url: url, title: event["title"] as? String ?? "", artist: event["artist"] as? String ?? "")
            schedule()
        case "state":
            // `track` and `state` come in either order; a track selected while stopped waits for playback
            playing = event["state"] as? String == "playing"
            schedule()
        case "quit":
            cancel()
            return false
        default:
            break
        }
        return true
    }

    private func schedule() {
        cancel()
        guard playing, let track, track != notified else { return }
        let work = DispatchWorkItem { [weak self] in self?.fire(track) }
        self.work = work
        queue.asyncAfter(deadline: .now() + Constants.settleSeconds, execute: work)
    }

    private func fire(_ due: Track) {
        work = nil
        guard playing, track == due, due != notified else { return }
        notified = due
        // An untagged entry can have an empty title: fall back to its file or stream name
        let title = due.title.isEmpty ? (due.url as NSString).lastPathComponent : due.title
        var command: [String: Any] = ["cmd": "notify", "title": String(title.prefix(Constants.textLimit))]
        if !due.artist.isEmpty { command["text"] = String(due.artist.prefix(Constants.textLimit)) }
        output.send(command)
    }

    private func cancel() {
        work?.cancel()
        work = nil
    }
}

Notifier().run()
