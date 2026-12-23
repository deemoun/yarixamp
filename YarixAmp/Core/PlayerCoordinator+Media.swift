import Cocoa

extension PlayerCoordinator {
    @objc public func handleToggleVideo() { openMovie(nil) }

    func openMovie(_ file: URL?) {
        let workspace = NSWorkspace.shared
        let folder = Bundle.main.bundleURL.deletingLastPathComponent()
        let name = "YarixAmp Desktop.app"
        let id = "com.deemoun.YarixAmp.desktop"
        let built = ProcessInfo.processInfo.environment["YARIXAMP_DESKTOP_APP"].map { URL(fileURLWithPath: $0) }
        let local = [built, folder.appendingPathComponent(name)].compactMap { $0 }
            .first { Bundle(url: $0)?.bundleIdentifier == id }
        guard let app = local ?? workspace.urlForApplication(withBundleIdentifier: id) else {
            mainView.marquee.showTemporaryMessage("Install YarixAmp Desktop to play video", duration: 5)
            return
        }
        let url: URL
        if let file { url = file } else {
            let panel = NSOpenPanel()
            guard panel.runModal() == .OK, let selected = panel.url else { return }
            guard PluginManager.isVideo(selected) else { NSSound.beep(); return }
            url = selected
        }
        handleStop()
        workspace.open([url], withApplicationAt: app, configuration: .init()) { _, error in
            if let error { DispatchQueue.main.async { NSApp.presentError(error) } }
        }
    }

    /// File types ▸ "Associate with audio CDs": play a disc when macOS mounts it
    func watchForAudioCDs() {
        NSWorkspace.shared.notificationCenter.addObserver(forName: NSWorkspace.didMountNotification, object: nil, queue: .main) { note in
            guard let volume = note.userInfo?[NSWorkspace.volumeURLUserInfoKey] as? URL else { return }
            MainActor.assumeIsolated { PlayerCoordinator.shared.audioCDMounted(volume) }
        }
    }

    func audioCDMounted(_ volume: URL) {
        guard persistence.state.playInsertedAudioCDs, let cd = AudioCD(volume: volume), !cd.tracks.isEmpty else { return }
        LibraryActions.playCD(cd, tracks: cd.trackItems, enqueue: false)
    }
}
