import Foundation

/// `audio.process`: a DSP/Effect plug-in gets the sound through a shared ring (`YarixAmpDSPUnit`) and gives it back
/// changed. One plug-in has it at a time; when it quits, crashes or unsubscribes the chain goes back without it.
extension GeneralPluginHost {
    static let processStream = "process"

    func receiveAudio(_ name: String, _ command: [String: Any], from id: String) -> (code: PluginErrorCode, message: String)? {
        guard let stream = command["stream"] as? String else { return (.invalid, "missing stream") }
        guard stream == Self.processStream else { return (.unsupported, "stream \(stream) is not supported") }
        if name == "audio_unsubscribe" {
            releaseAudio(id)
            return nil
        }
        if let other = audioSubscriber, other != id { return (.denied, "another DSP/Effect plug-in has the sound") }
        audioSubscriber = id
        actions.processAudio(Self.cacheFolder(for: id)) { [weak self] ring in
            guard let self, self.audioSubscriber == id else { return }
            var event = ring
            event["event"] = "audio_ready"
            event["stream"] = Self.processStream
            self.processes[id]?.send(event)
        }
        return nil
    }

    func releaseAudio(_ id: String) {
        guard audioSubscriber == id else { return }
        audioSubscriber = nil
        actions.processAudio(nil) { _ in }
    }

    /// A seek: the unit drops the old position and the plug-in may clear its filters' memory
    func audioSeeked() {
        guard let id = audioSubscriber else { return }
        actions.flushAudio()
        processes[id]?.send(["event": "audio_flush", "stream": Self.processStream])
    }
}
