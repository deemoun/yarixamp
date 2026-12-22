import Foundation

/// `track.gain`: YarixAmp asks plug-ins that require it for a file's level and applies the sum of their answers.
/// YarixAmp makes no decision of its own: with no such plug-in running a file plays as recorded.
extension GeneralPluginHost {
    private var gainPlugins: [String] {
        processes.keys.filter { plugins[$0]?.requires.contains(Constants.gainCapability) == true }
    }

    /// Asks before a file plays and waits up to `prepareTimeout` for the answers
    func prepare(_ url: URL) async -> Double {
        let path = url.path
        let asked = gainPlugins
        guard !asked.isEmpty else { return 0 }
        asked.forEach { ask($0, about: path) }
        let deadline = Date().addingTimeInterval(Constants.prepareTimeout)
        var waiting = asked
        while !waiting.isEmpty, Date() < deadline {
            try? await Task.sleep(for: .milliseconds(5))
            waiting.removeAll { gains[$0]?[path] != nil || processes[$0] == nil }
        }
        waiting.forEach { log.append("no gain answer within \(Constants.prepareTimeout) s for \(path)", for: $0) }
        return gain(for: path)
    }

    /// Asks about the track expected next without waiting, so a slow plug-in has the whole current track to get ready
    func prepareNext() {
        guard actions.track()?.stream != true, let next = actions.nextFile(),
              next.path != actions.track()?.file?.path else { return }
        gainPlugins.forEach { ask($0, about: next.path) }
    }

    /// Sends `prepare` and keeps room for the answer; asks again each time: tags or the plug-in's settings may have changed
    func ask(_ id: String, about path: String) {
        gainPaths.removeAll { $0 == path }
        gainPaths.append(path)
        if gainPaths.count > Constants.gainFiles {
            let dropped = gainPaths.removeFirst()
            for id in gains.keys { gains[id]?[dropped] = nil }
        }
        gains[id]?[path] = nil
        processes[id]?.send(["event": "prepare", "url": path])
    }

    /// The `gain` command; returns the refusal, if any
    func receiveGain(_ command: [String: Any], from id: String) -> (code: PluginErrorCode, message: String)? {
        guard let path = command["url"] as? String, !path.isEmpty else { return (.invalid, "gain url must be non-empty") }
        guard let value = number(command["db"]), value.isFinite, abs(value) <= Constants.gainLimit else {
            return (.invalid, "gain db must be -60...60")
        }
        guard gainPaths.contains(path) else { return (.notFound, "no prepare was sent for \(path)") }
        gains[id, default: [:]][path] = value
        actions.gainChanged(path, gain(for: path))
        return nil
    }

    func gain(for path: String) -> Double { gains.values.compactMap { $0[path] }.reduce(0, +) }

    /// A stopped plug-in's answers no longer count: the playing file goes back to what the others said
    func releaseGains(_ id: String) {
        guard gains.removeValue(forKey: id) != nil else { return }
        gainPaths.forEach { actions.gainChanged($0, gain(for: $0)) }
    }
}
