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

    testGroup("File Type Associations") {
        let tmp = FileManager.default.temporaryDirectory.appendingPathComponent("yarixamp-tests/apps", isDirectory: true)
        let vlc = tmp.appendingPathComponent("VLC.app"), music = tmp.appendingPathComponent("Music.app"), yarixamp = tmp.appendingPathComponent("YarixAmp.app")
        for app in [vlc, music, yarixamp] { try FileManager.default.createDirectory(at: app, withIntermediateDirectories: true) }
        let mp3 = UTType(filenameExtension: "mp3")!.identifier, aiff = UTType(filenameExtension: "aiff")!.identifier
        let fake = FakeLaunchServices()
        fake.defaults = [mp3: vlc, aiff: music]
        fake.installed = [yarixamp, music, vlc]
        PersistenceManager.shared.state.fileAssociations = []
        PersistenceManager.shared.state.fileAssociationPrevious = [:]

        runMain {
            let manager = FileAssociationManager(provider: fake, appURL: yarixamp, bundleIdentifier: "test.yarixamp")
            assertTrue(manager.entries.contains { $0.ext == "mp3" } && manager.entries.contains { $0.ext == "wsz" } && manager.entries.contains { $0.ext == "msz" }, "List covers audio, playlists, skins and HD skins")
            assertTrue(!manager.entries.contains { $0.ext == "alac" }, "'alac' is not a real file extension and is not listed")
            assertTrue(!manager.isAssociated("mp3"), "mp3 starts with VLC")

            await manager.setAssociated("mp3", true)
            assertEqual(fake.defaults[mp3]?.path, yarixamp.path, "YarixAmp becomes the default app for .mp3")
            assertTrue(manager.isAssociated("mp3"), "List shows mp3 as associated")
            assertEqual(PersistenceManager.shared.state.fileAssociationPrevious[mp3], vlc.path, "Previous handler (VLC) remembered")

            await manager.setAssociated("aif", true)
            assertTrue(manager.isAssociated("aif") && manager.isAssociated("aiff"), "aif and aiff share a type and switch together")
            assertEqual(fake.setCalls.filter { $0.0 == aiff }.count, 1, "Shared type is set only once")

            await manager.setAssociated("mp3", false)
            assertEqual(fake.defaults[mp3]?.path, vlc.path, "Unchecking gives .mp3 back to VLC")
            assertTrue(!manager.isAssociated("mp3"), "mp3 no longer associated")

            // Remembered app was deleted -> any other app that can open the type
            PersistenceManager.shared.state.fileAssociationPrevious[aiff] = "/Applications/Deleted.app"
            await manager.setAssociated("aiff", false)
            assertEqual(fake.defaults[aiff]?.path, music.path, "Falls back to another installed app when the previous one is gone")

            // Register types on start: take mp3 back after another app grabbed it
            await manager.setAssociated("mp3", true)
            fake.defaults[mp3] = vlc
            PersistenceManager.shared.state.registerFileTypesOnStart = false
            await manager.reapplyOnLaunchIfNeeded()
            assertEqual(fake.defaults[mp3]?.path, vlc.path, "No re-registration when the option is off")
            PersistenceManager.shared.state.registerFileTypesOnStart = true
            await manager.reapplyOnLaunchIfNeeded()
            assertEqual(fake.defaults[mp3]?.path, yarixamp.path, "Re-registered on launch")

            // Plug-in formats: listed while their plug-in is installed, given back when it's gone
            var installedFormats: Set<String> = ["xm", "nsf", "foo"]
            let plugged = FileAssociationManager(provider: fake, appURL: yarixamp, bundleIdentifier: "test.yarixamp",
                                                 pluginExtensions: { installedFormats })
            assertTrue(plugged.entries.contains { $0.ext == "xm" } && plugged.entries.contains { $0.ext == "nsf" },
                       "Installed plug-ins' formats are offered")
            assertTrue(!plugged.entries.contains { $0.ext == "foo" } && !plugged.entries.contains { $0.ext == "mod" },
                       "...but not a format the Info.plist doesn't claim, nor one whose plug-in isn't installed")
            let xm = UTType(filenameExtension: "xm")!.identifier
            fake.defaults[xm] = vlc
            await plugged.setAssociated("xm", true)
            assertEqual(fake.defaults[xm]?.path, yarixamp.path, "A plug-in format can open in YarixAmp")
            installedFormats = []
            await plugged.reapplyOnLaunchIfNeeded()
            assertEqual(fake.defaults[xm]?.path, vlc.path, "Its plug-in removed: the format goes back to the app that had it")
            assertTrue(!plugged.entries.contains { $0.ext == "xm" } && !PersistenceManager.shared.state.fileAssociations.contains("xm"),
                       "...and leaves the list and the saved choice")
            assertEqual(fake.defaults[mp3]?.path, yarixamp.path, "Built-in types stay")
        }

        // Old session.json without the new keys still decodes with defaults
        let data = try JSONEncoder().encode(AppState())
        var legacy = try JSONSerialization.jsonObject(with: data) as! [String: Any]
        for key in ["fileAssociationsStorage", "fileAssociationPreviousStorage", "registerFileTypesOnStartStorage", "enqueueAsDefaultActionStorage"] { legacy.removeValue(forKey: key) }
        let old = try JSONDecoder().decode(AppState.self, from: JSONSerialization.data(withJSONObject: legacy))
        assertEqual(old.registerFileTypesOnStart, true, "Register on start defaults to on (Winamp default)")
        assertEqual(old.enqueueAsDefaultAction, false, "Finder opens play by default")
    }

    testGroup("Info.plist: ATS, Document Types, Services") {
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
        let services = (plist["NSServices"] as! [[String: Any]]).compactMap { $0["NSMessage"] as? String }
        assertEqual(services, ["playFiles", "enqueueFiles"], "Finder services: Play / Enqueue in YarixAmp")
        assertTrue(types.contains("public.folder"), "Folders open in YarixAmp: dropped on the Dock icon or Open With")
        // Icons are the original Winamp pixel art at every size
        let icon = NSImage(contentsOf: root.appendingPathComponent("YarixAmp/Resources/DocumentIcons/WinampAudioFile.icns"))!
        assertTrue(icon.representations.count >= 8, "Audio file icon has all icns sizes (\(icon.representations.count))")
    }

    testGroup("Document Icon Chooser (File icon / Playlist icon sliders)") {
        let built = URL(fileURLWithPath: FileManager.default.currentDirectoryPath).appendingPathComponent("DerivedData/Build/Products/Debug/YarixAmp.app")
        let copy = FileManager.default.temporaryDirectory.appendingPathComponent("yarixamp-tests/IconTest/YarixAmp.app")
        try? FileManager.default.removeItem(at: copy)
        try FileManager.default.createDirectory(at: copy.deletingLastPathComponent(), withIntermediateDirectories: true)
        try FileManager.default.copyItem(at: built, to: copy)
        assertTrue(DocumentIconManager.isLocallySigned(copy), "Local Debug build (ad-hoc or Apple Development) can take new icons")
        assertEqual(DocumentIconManager.resourceIDs.count, 10, "Ten original Winamp document icons on the slider")
        for id in DocumentIconManager.resourceIDs {
            assertTrue(FileManager.default.fileExists(atPath: copy.appendingPathComponent("Contents/Resources/Choices/winamp-icon-\(id).icns").path), "Choice #\(id) is in the bundle")
        }
        PersistenceManager.shared.state.documentIconIDs = [:]
        let installer = RecordingInstaller()
        runMain {
            let manager = DocumentIconManager(bundleURL: copy, installer: installer, canModifyBundle: true)
            assertEqual(manager.resourceID(for: .audio), 131, "Default file icon is #131 (page with bolt)")
            assertEqual(manager.resourceID(for: .playlist), 102, "Default playlist icon is #102 (bolt)")
            let mp3Index = DocumentIconManager.resourceIDs.firstIndex(of: 182)!
            await manager.select(mp3Index, for: .audio)
            assertEqual(manager.lastError, nil, "Applying the icon succeeded")
            let applied = try! Data(contentsOf: copy.appendingPathComponent("Contents/Resources/WinampAudioFile.icns"))
            let chosen = try! Data(contentsOf: copy.appendingPathComponent("Contents/Resources/Choices/winamp-icon-182.icns"))
            assertTrue(applied == chosen, "Bundle's audio document icon is now #182")
            assertEqual(PersistenceManager.shared.state.documentIconIDs["audio"], 182, "Choice persisted")
            assertEqual(installer.registered.count, 1, "Re-registered with Launch Services once")

            // A rebuild brings back the default icon: launch re-applies the choice
            try! FileManager.default.copyItem(at: copy.appendingPathComponent("Contents/Resources/Choices/winamp-icon-131.icns"),
                                              to: copy.appendingPathComponent("Contents/Resources/Reset.icns"))
            try! installer.install(icon: copy.appendingPathComponent("Contents/Resources/Reset.icns"), as: copy.appendingPathComponent("Contents/Resources/WinampAudioFile.icns"))
            try! FileManager.default.removeItem(at: copy.appendingPathComponent("Contents/Resources/Reset.icns"))
            try! installer.resign(bundle: copy) // a rebuild produces a freshly signed bundle
            await manager.reapplyOnLaunchIfNeeded()
            assertTrue((try! Data(contentsOf: copy.appendingPathComponent("Contents/Resources/WinampAudioFile.icns"))) == chosen, "Choice restored after a rebuild")

            let locked = DocumentIconManager(bundleURL: copy, installer: installer, canModifyBundle: false)
            await locked.select(4, for: .playlist) // a different icon than the current one
            assertEqual(installer.registered.count, 2, "Non-local builds never modify the bundle")
        }
        // build.sh used to drop a symlink inside the bundle root: codesign refuses to sign such a bundle.
        // The icon change must fail cleanly and leave the old icon and a valid signature behind.
        let stray = copy.appendingPathComponent("YarixAmp.app")
        try FileManager.default.createSymbolicLink(atPath: stray.path, withDestinationPath: "build/YarixAmp.app")
        runMain {
            let manager = DocumentIconManager(bundleURL: copy, installer: installer, canModifyBundle: true)
            let before = try! Data(contentsOf: copy.appendingPathComponent("Contents/Resources/WinampPlaylist.icns"))
            await manager.select(DocumentIconManager.resourceIDs.firstIndex(of: 179)!, for: .playlist)
            assertTrue(manager.lastError != nil, "Signing failure is reported")
            assertTrue(!(manager.lastError ?? "").contains("/Users/"), "Message is short, without raw codesign paths: \(manager.lastError ?? "")")
            let after = try! Data(contentsOf: copy.appendingPathComponent("Contents/Resources/WinampPlaylist.icns"))
            assertTrue(before == after, "Icon rolled back after the failed re-sign")
            assertEqual(manager.resourceID(for: .playlist), 102, "Slider shows the icon that is really in the bundle")
        }
        try FileManager.default.removeItem(at: stray)

        // Dragging only previews; the bundle changes once, on release
        runMain {
            let manager = DocumentIconManager(bundleURL: copy, installer: installer, canModifyBundle: true)
            let registeredBefore = installer.registered.count
            for index in 0..<5 { manager.preview(index, for: .playlist) }
            assertEqual(installer.registered.count, registeredBefore, "Dragging over five ticks applies nothing yet")
            await manager.commit(for: .playlist)
            assertEqual(installer.registered.count, registeredBefore + 1, "Release applies exactly once")
            assertEqual(PersistenceManager.shared.state.documentIconIDs["playlist"], DocumentIconManager.resourceIDs[4], "Released position saved")
        }
        // A choice saved by an older build (XP composites 1131/1102) falls back to the Winamp default
        PersistenceManager.shared.state.documentIconIDs = ["audio": 1131, "playlist": 1102]
        runMain {
            let manager = DocumentIconManager(bundleURL: copy, installer: installer, canModifyBundle: false)
            assertEqual(manager.resourceID(for: .audio), 131, "Unknown saved icon -> #131")
            assertEqual(manager.resourceID(for: .playlist), 102, "Unknown saved icon -> #102")
        }
        PersistenceManager.shared.state.documentIconIDs = [:]

        // The re-signed bundle is still valid
        let verify = Process()
        verify.executableURL = URL(fileURLWithPath: "/usr/bin/codesign")
        verify.arguments = ["--verify", "--deep", "--strict", copy.path]
        try verify.run(); verify.waitUntilExit()
        assertEqual(verify.terminationStatus, 0, "codesign --verify passes after the icon change")
        try? FileManager.default.removeItem(at: copy.deletingLastPathComponent())
    }

    testGroup("Document Icons Use the 256-Color Frames") {
        // Each .icns's 32 px image must be exactly the 256-color source frame, not the 16-color one
        let dir = URL(fileURLWithPath: FileManager.default.currentDirectoryPath).appendingPathComponent("YarixAmp/Resources/DocumentIcons")
        func pixels(_ image: CGImage) -> [UInt8] {
            let ctx = CGContext(data: nil, width: 32, height: 32, bitsPerComponent: 8, bytesPerRow: 128, space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
            ctx.interpolationQuality = .none
            ctx.draw(image, in: CGRect(x: 0, y: 0, width: 32, height: 32))
            return Array(UnsafeBufferPointer(start: ctx.data!.assumingMemoryBound(to: UInt8.self), count: 32 * 32 * 4))
        }
        for id in DocumentIconManager.resourceIDs {
            let png = CGImageSourceCreateImageAtIndex(CGImageSourceCreateWithURL(dir.appendingPathComponent("Source/winamp-icon-\(id).png") as CFURL, nil)!, 0, nil)!
            let icnsSource = CGImageSourceCreateWithURL(dir.appendingPathComponent("Choices/winamp-icon-\(id).icns") as CFURL, nil)!
            let frame32 = (0..<CGImageSourceGetCount(icnsSource)).compactMap { CGImageSourceCreateImageAtIndex(icnsSource, $0, nil) }.first { $0.width == 32 }!
            let a = pixels(png), b = pixels(frame32)
            let diff = zip(a, b).filter { abs(Int($0) - Int($1)) > 2 }.count
            assertTrue(diff == 0, "Icon #\(id): 32 px frame matches the 256-color source (\(diff) channel values differ)")
        }
    }

    testGroup("Icon Slider: Press, Drag, Release") {
        // Real mouse events through AppKit's tracking loop (the slider used to move one tick per click only)
        let win = NSWindow(contentRect: NSRect(x: 200, y: 200, width: 100, height: 100), styleMask: [.titled], backing: .buffered, defer: false)
        let slider = Win32VerticalTickSliderView(frame: NSRect(x: 10, y: 10, width: 28, height: 64))
        slider.count = 10
        slider.position = 1
        var changes: [Int] = []
        var commits = 0
        slider.onChange = { changes.append($0) }
        slider.onCommit = { commits += 1 }
        win.contentView!.addSubview(slider)
        win.orderFrontRegardless()
        let frame = slider.convert(slider.bounds, to: nil)
        func ev(_ type: NSEvent.EventType, _ yFromTop: CGFloat) -> NSEvent {
            NSEvent.mouseEvent(with: type, location: NSPoint(x: frame.minX + 8, y: frame.maxY - yFromTop), modifierFlags: [],
                               timestamp: ProcessInfo.processInfo.systemUptime, windowNumber: win.windowNumber, context: nil,
                               eventNumber: 0, clickCount: 1, pressure: type == .leftMouseUp ? 0 : 1)!
        }
        for y in stride(from: 14.0, through: 58.0, by: 4.0) { NSApp.postEvent(ev(.leftMouseDragged, CGFloat(y)), atStart: false) }
        NSApp.postEvent(ev(.leftMouseUp, 58), atStart: false)
        win.sendEvent(ev(.leftMouseDown, 11))
        assertEqual(slider.position, 9, "Press-and-drag moves the thumb all the way down")
        assertTrue(changes.count >= 5, "Thumb follows the mouse through the ticks (\(changes))")
        assertEqual(commits, 1, "One commit, on release")
        slider.isEnabled = false
        NSApp.postEvent(ev(.leftMouseUp, 5), atStart: false)
        win.sendEvent(ev(.leftMouseDown, 5))
        assertEqual(slider.position, 9, "Disabled slider ignores the mouse")
        win.orderOut(nil)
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
        assertTrue(defaults.networkOffline && defaults.musicBrainzCDLookup != true && !defaults.upnpEnabled,
                   "No network, disc lookups or LAN discovery on a fresh profile")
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

    testGroup("File types: Associate with audio CDs") {
        assertTrue(!AppState().playInsertedAudioCDs, "Off by default: inserting a CD doesn't start YarixAmp playback")
        // A volume that isn't an audio CD is ignored even with the option on
        let before = PlayerCoordinator.shared.playlist.tracks.count
        PersistenceManager.shared.state.playInsertedAudioCDs = true
        PlayerCoordinator.shared.audioCDMounted(FileManager.default.temporaryDirectory)
        PersistenceManager.shared.state.playInsertedAudioCDs = false
        assertEqual(PlayerCoordinator.shared.playlist.tracks.count, before, "Data volumes don't touch the playlist")
    }

    testGroup("File types: Play replaces the playlist, Enqueue appends") {
        let c = PlayerCoordinator.shared
        if c.mainView == nil { c.start() }
        let saved = c.playlist.tracks
        let wav = try makeTestWAV(named: "finder-open.wav", seconds: 1.0)
        c.playlist.clear()
        c.playlist.add(tracks: [TrackItem.entry(url: wav, title: "Old 1"), TrackItem.entry(url: wav, title: "Old 2")])
        c.addOpenedTracks([TrackItem.entry(url: wav, title: "Opened")], enqueue: false)
        assertEqual(c.playlist.tracks.map(\.title), ["Opened"], "Play (Winamp without /ADD) replaces the list with what was opened")
        c.addOpenedTracks([TrackItem.entry(url: wav, title: "Queued")], enqueue: true)
        assertEqual(c.playlist.tracks.map(\.title), ["Opened", "Queued"], "Enqueue appends")
        c.audioEngine.stop()
        c.playlist.clear()
        c.playlist.add(tracks: saved)
    }
}
