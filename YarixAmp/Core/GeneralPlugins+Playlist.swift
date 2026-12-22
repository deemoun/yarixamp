import Foundation

/// `playlist.read`: the whole playlist, sent only to plug-ins that require it (it can be thousands of entries) when
/// they start, on `get`, and once its changes settle.
extension GeneralPluginHost {
    private var playlistReaders: [String] {
        processes.keys.filter { plugins[$0]?.requires.contains(Constants.playlistCapability) == true }
    }

    /// Called on every change to the playlist; the event goes out once, `playlistDelay` after the first of a burst
    func playlistChanged() {
        guard !playlistScheduled, !playlistReaders.isEmpty else { return }
        playlistScheduled = true
        DispatchQueue.main.asyncAfter(deadline: .now() + Constants.playlistDelay) { [weak self] in
            guard let self else { return }
            playlistScheduled = false
            let readers = playlistReaders
            guard !readers.isEmpty else { return }
            let event = playlistEvent()
            readers.forEach { self.processes[$0]?.send(event) }
        }
    }

    func sendPlaylist(to id: String) {
        guard playlistReaders.contains(id) else { return }
        processes[id]?.send(playlistEvent())
    }

    private func playlistEvent() -> [String: Any] {
        ["event": "playlist", "tracks": actions.playlist().map(trackFields)]
    }
}
