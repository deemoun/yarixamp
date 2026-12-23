import Cocoa
import Foundation
import AVFoundation
import CoreMedia
import Network
import UniformTypeIdentifiers
import SwiftUI
import CGoom
@testable import YarixAmp

func setupTests() {
    testGroup("YarixAmp owns its profile and caches") {
        let profile = PersistenceManager.shared.baseDir
        assertEqual(profile.lastPathComponent, "YarixAmp", "Independent profile")
        assertEqual(PluginManager.folder.deletingLastPathComponent().path, profile.path, "Private plug-in folder")
        for cache in CacheStore.folders {
            assertEqual(cache.deletingLastPathComponent().lastPathComponent, "YarixAmp", "Private cache root")
        }
        let app = Bundle(url: repositoryRoot.appendingPathComponent("DerivedData/Build/Products/Debug/YarixAmp.app"))
        assertEqual(app?.bundleIdentifier, "com.deemoun.YarixAmp", "Separate defaults and Launch Services identity")
    }

    // 5. Global Hotkeys Controller Tests
    testGroup("Number fields: typing through a range") {
        let sizes = AppState.fontSizeRange
        assertEqual(Win32NumberField.number(in: "1", range: sizes), nil, "\"1\" on the way to 10 is not clamped to 7")
        assertEqual(Win32NumberField.number(in: "10", range: sizes), 10, "\"10\" is taken once complete")
        assertEqual(Win32NumberField.number(in: "99", range: sizes), nil, "Out of range stays a draft")
        assertEqual(Win32NumberField.number(in: "1a2", range: sizes), 12, "Only digits count")
        assertEqual(42.clamped(to: sizes), 24, "Stored sizes stay in range")
    }

    testGroup("Global Hotkeys Controller") {
        let hotkeys = GlobalHotkeysController.shared
        assertTrue(hotkeys.isEnabled == true || hotkeys.isEnabled == false, "isEnabled is readable")

        // Labels are Mac-style and come from the same list that gets registered
        let rows = hotkeys.displayRows
        assertTrue(rows.contains { $0.action == "Play / Pause" && $0.shortcut == "⌃⌥C  or  ⌃⌥Space" }, "Alternatives joined in one row: \(rows)")
        assertTrue(rows.allSatisfy { !$0.shortcut.contains("Ctrl") && !$0.shortcut.contains("Alt") }, "No Windows-style labels")

        // Carbon hotkeys need no Accessibility permission: registration works in a plain process
        let wasEnabled = hotkeys.isEnabled
        hotkeys.isEnabled = false
        assertEqual(hotkeys.registeredHotkeyCount, 0, "Disabled: nothing registered")
        hotkeys.isEnabled = true
        assertEqual(hotkeys.registeredHotkeyCount + hotkeys.unavailableHotkeys.count, hotkeys.hotkeys.count, "Every hotkey is either registered or reported as taken")
        assertTrue(hotkeys.registeredHotkeyCount > 0, "Hotkeys registered without any permission prompt")
        hotkeys.isEnabled = wasEnabled
    }

    testGroup("Info.plist: ATS and Document Types") {
        let root = URL(fileURLWithPath: FileManager.default.currentDirectoryPath)
        let plistURL = root.appendingPathComponent("YarixAmp/Info.plist")
        let plist = try PropertyListSerialization.propertyList(from: Data(contentsOf: plistURL), format: nil) as! [String: Any]
        let ats = plist["NSAppTransportSecurity"] as? [String: Any]
        assertEqual(ats?["NSAllowsArbitraryLoads"] as? Bool, true, "http:// radio allowed (ATS)")
        let docs = plist["CFBundleDocumentTypes"] as! [[String: Any]]
        for doc in docs {
            let icon = doc["CFBundleTypeIconFile"] as? String
            assertTrue(icon != nil, "\(doc["CFBundleTypeName"]!) has an icon")
            assertTrue(FileManager.default.fileExists(atPath: root.appendingPathComponent("YarixAmp/Resources/DocumentIcons/\(icon!).icns").path), "Icon \(icon!).icns exists")
            assertTrue((doc["LSHandlerRank"] as? String) != "Default", "YarixAmp never claims types without the user's choice")
        }
        let types = docs.flatMap { ($0["LSItemContentTypes"] as? [String]) ?? [] }
        for ext in ["mp3", "m4a", "flac", "wav", "aiff", "m3u", "pls"] {
            let t = UTType(filenameExtension: ext)!
            assertTrue(types.contains { t.conforms(to: UTType($0) ?? .data) }, ".\(ext) is declared as openable")
        }
        let alternateExtensions = Set(docs.filter { $0["LSHandlerRank"] as? String == "Alternate" }
            .flatMap { ($0["CFBundleTypeExtensions"] as? [String]) ?? [] })
        assertEqual(PluginManager.declaredFormats.subtracting(alternateExtensions), [], "Every plug-in format is claimed, as Alternate")
        assertTrue(types.contains("public.folder"), "Folders open in YarixAmp: dropped on the Dock icon or Open With")
        // Icons are the original Winamp pixel art at every size
        let icon = NSImage(contentsOf: root.appendingPathComponent("YarixAmp/Resources/DocumentIcons/WinampAudioFile.icns"))!
        assertTrue(icon.representations.count >= 8, "Audio file icon has all icns sizes (\(icon.representations.count))")
    }

    testGroup("Project version and build numbers") {
        let project = try String(contentsOf: URL(fileURLWithPath: FileManager.default.currentDirectoryPath)
            .appendingPathComponent("YarixAmp.xcodeproj/project.pbxproj"), encoding: .utf8)
        func settings(_ key: String) -> [String] {
            let regex = try! NSRegularExpression(pattern: "\(key) = ([0-9.]+);")
            return regex.matches(in: project, range: NSRange(project.startIndex..., in: project))
                .map { String(project[Range($0.range(at: 1), in: project)!]) }
        }
        let versions = settings("MARKETING_VERSION"), builds = settings("CURRENT_PROJECT_VERSION")
        assertTrue(!versions.isEmpty && versions.count == builds.count, "Every configuration has a version and a build")
        for (version, build) in zip(versions, builds) {
            let parts = version.split(separator: ".").map { Int($0) ?? 0 } + [0, 0]
            assertEqual(build, String(parts[0] * 10_000 + parts[1] * 100 + parts[2]), "Build number of \(version)")
        }
    }

    testGroup("Setup: Internet Settings") {
        assertTrue(YarixAmpNetwork.parseProxy("") == nil, "Blank proxy = none")
        assertTrue(YarixAmpNetwork.parseProxy("proxy.example.com:8080")! == ("proxy.example.com", 8080), "server:port")
        assertTrue(YarixAmpNetwork.parseProxy("http://10.0.0.1:3128/")! == ("10.0.0.1", 3128), "Tolerates http:// and trailing slash")
        assertTrue(YarixAmpNetwork.parseProxy("host:99999") == nil, "Invalid port rejected")
        PersistenceManager.shared.state.httpProxy = "proxy.example.com:8080"
        let dict = YarixAmpNetwork.configuration().connectionProxyDictionary
        assertEqual(dict?["HTTPProxy"] as? String, "proxy.example.com", "Proxy host applied to stream sessions")
        assertEqual(dict?["HTTPPort"] as? Int, 8080, "Proxy port applied")
        PersistenceManager.shared.state.httpProxy = ""
        assertTrue(YarixAmpNetwork.configuration().connectionProxyDictionary == nil, "No proxy -> system settings")

        var defaults = AppState()
        for address in ["https://radio.test/live", "https://user:pass@radio.test/", "https://radio.test/?token=secret", "https://radio.test/#secret"] {
            defaults.rememberLocation(URL(string: address)!)
        }
        assertEqual(defaults.recentLocations, ["https://radio.test/live"], "Skip potentially sensitive addresses in location history")
        assertTrue(defaults.networkOffline,
                   "No network on a fresh profile")
        let previousNetwork = PersistenceManager.shared.state.networkOfflineStorage
        defer { PersistenceManager.shared.state.networkOfflineStorage = previousNetwork }
        YarixAmpNetwork.setOffline(true)
        var thrown: Error?
        Task { @MainActor in
            do { _ = try await AudioEngine.shared.load(url: URL(string: "http://radio.example.com/stream")!) } catch { thrown = error }
        }
        _ = spinRunLoop(until: { thrown != nil }, timeout: 5)
        assertEqual((thrown as? URLError)?.code, .notConnectedToInternet, "Offline mode refuses to open streams")
    }

    testGroup("Test runs are silent") {
        assertTrue(AudioEngine.isTestRun, "Runner sets YARIXAMP_TEST_HOME")
        let engine = AudioEngine.shared
        defer { engine.stop() }
        _ = try loadSync(engine, try makeTestWAV(named: "silent.wav", seconds: 0.5))
        engine.play()
        YarixAmpNetwork.setOffline(true)
        assertEqual(engine.status, .playing, "Going offline keeps local audio playing")
        var gain: AudioUnitParameterValue = 1
        if let unit = engine.engineOutputUnit { AudioUnitGetParameter(unit, kHALOutputParam_Volume, kAudioUnitScope_Global, 0, &gain) }
        assertEqual(gain, 0, "Output unit muted while tests play")
        assertTrue(engine.volume > 0, "Player volume itself untouched")
    }

    testGroup("Settings from older versions still load") {
        // A session.json saved before any of this release's settings existed: every new setting must be optional,
        // or the whole file fails to decode and YarixAmp would start (and then save) with default settings
        var old = try JSONSerialization.jsonObject(with: JSONEncoder().encode(AppState())) as! [String: Any]
        for key in old.keys where key.hasSuffix("Storage") || ["skinsDirectoryPath"].contains(key) { old.removeValue(forKey: key) }
        old["isShuffle"] = true
        let decoded = try? JSONDecoder().decode(AppState.self, from: JSONSerialization.data(withJSONObject: old))
        assertTrue(decoded != nil, "A session without the new settings decodes")
        assertEqual(decoded?.isShuffle, true, "and keeps the user's settings")
        assertEqual(decoded?.interfaceScale, .standard, "Older sessions open at 100%")
        // Settings that must be present in every session.json: frozen at 1.0. A new setting needs the
        // `...Storage: T?` pattern, or old sessions stop loading (this list then no longer matches)
        let encoded = try JSONSerialization.jsonObject(with: JSONEncoder().encode(AppState())) as! [String: Any]
        let required = Set(encoded.keys.filter { !$0.hasSuffix("Storage") && $0 != "skinsDirectoryPath" })
        let frozen: Set<String> = ["audioFadeOutDurationMs", "authenticShuffle", "autoGenreEQ", "balance", "desktopFontFamily", "desktopFontSize",
            "dspPitchSemitones", "dspPlaybackRate", "dspReverbMix", "dspReverbPreset", "eqBandsDb", "isAlwaysOnTop", "isDspEnabled", "isEqAuto",
            "isEqEnabled", "isEqWindowShade", "isEqWindowVisible", "isGlobalHotkeysEnabled", "isMainWindowShade", "isMarqueeScrollEnabled",
            "isPlaylistShade", "isPlaylistVisible", "isRepeat", "isShuffle", "lastPlaybackState", "lastPlayedTrackTime", "marqueeFontMode",
            "playlistShowExtensions", "playlistWindowSize", "playlistZeroPadding", "preampDb", "scaleFactor", "showNumbersInPlaylist",
            "showTrackNumberInTitle", "timeDisplayMode", "visualizerMode", "visualizerShowPeaks", "volume", "windowPositions", "windowSnapDistance"]
        assertEqual(required.subtracting(frozen).sorted(), [], "New settings are optional (`...Storage: T?`)")
        // And a session with only those keys loads
        let minimal = encoded.filter { frozen.contains($0.key) }
        assertTrue((try? JSONDecoder().decode(AppState.self, from: JSONSerialization.data(withJSONObject: minimal))) != nil, "A 1.0 session.json loads")
    }

    testGroup("Finder opens replace the playlist and bookmarks can append") {
        let c = PlayerCoordinator.shared
        if c.mainView == nil { c.start() }
        let saved = c.playlist.tracks
        let wav = try makeTestWAV(named: "finder-open.wav", seconds: 1.0)
        c.playlist.clear()
        c.playlist.add(tracks: [TrackItem.entry(url: wav, title: "Old 1"), TrackItem.entry(url: wav, title: "Old 2")])
        c.addOpenedTracks([TrackItem.entry(url: wav, title: "Opened")])
        assertEqual(c.playlist.tracks.map(\.title), ["Opened"], "Play (Winamp without /ADD) replaces the list with what was opened")
        c.addOpenedTracks([TrackItem.entry(url: wav, title: "Queued")], enqueue: true)
        assertEqual(c.playlist.tracks.map(\.title), ["Opened", "Queued"], "Enqueue appends")
        c.audioEngine.stop()
        c.playlist.clear()
        c.playlist.add(tracks: saved)
    }
}
