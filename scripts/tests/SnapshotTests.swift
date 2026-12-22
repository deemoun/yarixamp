import Cocoa
import SwiftUI
@testable import YarixAmp

func snapshotTests() {
    guard let rawDir = ProcessInfo.processInfo.environment["YARIXAMP_SNAPSHOT_DIR"], !rawDir.isEmpty else { return }

    testGroup("Baseline UI Snapshots") {
        let outDir = URL(fileURLWithPath: rawDir, isDirectory: true)
        try FileManager.default.createDirectory(at: outDir, withIntermediateDirectories: true)

        let coordinator = PlayerCoordinator.shared
        let savedState = PersistenceManager.shared.state
        let savedSkinURL = SkinManager.shared.currentSkinURL
        let savedTracks = coordinator.playlist.tracks
        let savedIndex = coordinator.playlist.currentIndex
        let savedSelection = coordinator.playlist.selectedIndices
        let savedBookmarks = BookmarkStore.shared.items
        defer {
            PersistenceManager.shared.state = savedState
            if let url = savedSkinURL {
                _ = SkinManager.shared.loadSkin(from: url)
            } else {
                SkinManager.shared.resetToBaseSkin()
            }
            coordinator.playlist.clear()
            coordinator.playlist.add(tracks: savedTracks)
            coordinator.playlist.currentIndex = savedIndex
            coordinator.playlist.selectedIndices = savedSelection
            BookmarkStore.shared.remove(Set(BookmarkStore.shared.items.map(\.id)))
            BookmarkStore.shared.add(savedBookmarks.map { TrackItem(url: $0.url, title: $0.title) })
        }

        // Deterministic baseline state (independent of random CFFIXED_USER_HOME or earlier test suites)
        coordinator.audioEngine.stop()
        coordinator.playlist.clear()
        SkinManager.shared.resetToBaseSkin()
        BookmarkStore.shared.remove(Set(BookmarkStore.shared.items.map(\.id)))
        CacheStore.clear(keeping: nil)

        var cleanState = AppState()
        cleanState.cdRipFolder = URL(fileURLWithPath: "/Users/test/Music")
        cleanState.diskWriterFolder = URL(fileURLWithPath: "/Users/test/Music")
        cleanState.skinsDirectoryPath = outDir.appendingPathComponent(".empty-skins").path
        try FileManager.default.createDirectory(atPath: cleanState.skinsDirectoryPath!, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(atPath: cleanState.skinsDirectoryPath!) }
        PersistenceManager.shared.state = cleanState
        assertTrue(PluginManager.general.isEmpty && coordinator.generalPlugins.processCount == 0,
                   "No installed General plug-in and no General process in baseline snapshots")

        func savePNG(_ view: NSView, scale: Int, name: String) throws {
            let bounds = view.bounds
            let w = Int(bounds.width.rounded()), h = Int(bounds.height.rounded())
            guard let rep = NSBitmapImageRep(
                bitmapDataPlanes: nil,
                pixelsWide: w * scale,
                pixelsHigh: h * scale,
                bitsPerSample: 8,
                samplesPerPixel: 4,
                hasAlpha: true,
                isPlanar: false,
                colorSpaceName: .deviceRGB,
                bytesPerRow: 0,
                bitsPerPixel: 0
            ) else {
                throw NSError(domain: "SnapshotTests", code: 1, userInfo: [NSLocalizedDescriptionKey: "Bitmap allocation failed for \(name)"])
            }
            rep.size = bounds.size
            view.cacheDisplay(in: bounds, to: rep)
            guard let png = rep.representation(using: .png, properties: [:]) else {
                throw NSError(domain: "SnapshotTests", code: 2, userInfo: [NSLocalizedDescriptionKey: "PNG encoding failed for \(name)"])
            }
            try png.write(to: outDir.appendingPathComponent("\(name)@\(scale)x.png"), options: .atomic)
        }

        func topScrollViews(_ view: NSView) -> [NSScrollView] {
            if let sv = view as? NSScrollView { return [sv] }
            return view.subviews.flatMap(topScrollViews)
        }

        let manager = SkinManager.shared
        guard let hd = manager.baseHDSkinURL else { throw NSError(domain: "SnapshotTests", code: 3) }
        if coordinator.mainView == nil { coordinator.start() }
        for variant in ["classic", "hd"] {
            if variant == "hd" { assertTrue(manager.loadSkin(from: hd), "Load the built-in HD skin") }
            for scale in [1, 2] {
                try savePNG(coordinator.mainView, scale: scale, name: "main-" + variant)
                try savePNG(coordinator.eqView, scale: scale, name: "equalizer-" + variant)
            }
        }
        manager.resetToBaseSkin()

        // 1. All 18 Preferences pages (1x and 2x) + scroll fit check
        let prefNames: [(PrefTreeItem, String)] = [
            (.setup, "prefs-setup"),
            (.fileTypes, "prefs-file-types"),
            (.agent, "prefs-agent"),
            (.options, "prefs-options"),
            (.display, "prefs-display"),
            (.visualization, "prefs-visualization"),
            (.shuffle, "prefs-shuffle"),
            (.video, "prefs-video"),
            (.library, "prefs-library"),
            (.cdRipping, "prefs-cd-ripping"),
            (.plugins, "prefs-plugins"),
            (.input, "prefs-plugins-input"),
            (.output, "prefs-plugins-output"),
            (.visPlugin, "prefs-plugins-vis"),
            (.dsp, "prefs-plugins-dsp"),
            (.general, "prefs-plugins-general"),
            (.skins, "prefs-skins"),
            (.bookmarks, "prefs-bookmarks")
        ]
        assertEqual(prefNames.count, PrefTreeItem.allCases.count, "Every Preferences tree item covered")

        for scale in [1, 2] {
            for (item, slug) in prefNames {
                let vm = PreferencesViewModel()
                vm.selectedTreeItem = item
                let win = NSWindow(
                    contentRect: NSRect(x: 0, y: 0, width: 560, height: 440),
                    styleMask: [.titled, .closable, .miniaturizable],
                    backing: .buffered,
                    defer: false
                )
                let root = PreferencesView(viewModel: vm).environment(\.displayScale, CGFloat(scale))
                win.installScaledDialog(root, size: NSSize(width: 560, height: 440))
                win.makeFirstResponder(nil)
                guard let contentView = win.contentView else { continue }
                contentView.layoutSubtreeIfNeeded()
                let settle = (item == .skins || item == .fileTypes) ? 0.15 : 0.04
                RunLoop.main.run(until: Date().addingTimeInterval(settle))
                win.makeFirstResponder(nil)
                contentView.layoutSubtreeIfNeeded()

                let scrolls = topScrollViews(contentView)
                if scrolls.count >= 2, let treeDoc = scrolls[0].documentView, let pageDoc = scrolls[1].documentView {
                    let pageOverflow = pageDoc.frame.height - scrolls[1].frame.height
                    let treeOverflow = treeDoc.frame.height - scrolls[0].frame.height
                    let padded = slug.padding(toLength: 22, withPad: " ", startingAt: 0)
                    print("  [fit \(scale)x] \(padded)" + String(format: "page: %.1f / %.1f pt (delta %+.1f) | tree: %.1f / %.1f pt (delta %+.1f)",
                                 pageDoc.frame.height, scrolls[1].frame.height, pageOverflow,
                                 treeDoc.frame.height, scrolls[0].frame.height, treeOverflow))
                }

                try savePNG(contentView, scale: scale, name: slug)
                win.close()
            }
        }

        // 2. Playlist: empty, 50 tracks, and skinned popup menus ADD / REM / SEL / MISC / LIST
        let plSize = NSSize(width: 275, height: 232)
        let emptyPL = PlaylistModel()
        let emptyView = PlaylistWindowView(playlist: emptyPL)
        emptyView.frame = NSRect(origin: .zero, size: plSize)
        emptyView.layoutSubtreeIfNeeded()
        for scale in [1, 2] {
            try savePNG(emptyView, scale: scale, name: "playlist-empty")
        }

        let fiftyPL = PlaylistModel()
        fiftyPL.add(tracks: (0..<50).map { i in
            TrackItem(
                url: URL(fileURLWithPath: "/Music/Album/Track \(i + 1).mp3"),
                title: "Track \(i + 1)",
                artist: "Artist",
                duration: TimeInterval(180 + i)
            )
        })
        fiftyPL.currentIndex = 0
        fiftyPL.selectedIndices = [2]
        let fiftyView = PlaylistWindowView(playlist: fiftyPL)
        fiftyView.frame = NSRect(origin: .zero, size: plSize)
        fiftyView.layoutSubtreeIfNeeded()
        for scale in [1, 2] {
            try savePNG(fiftyView, scale: scale, name: "playlist-50-tracks")
        }

        let menus: [(String, SkinButton)] = [
            ("playlist-menu-add", fiftyView.addButton),
            ("playlist-menu-rem", fiftyView.remButton),
            ("playlist-menu-sel", fiftyView.selButton),
            ("playlist-menu-misc", fiftyView.miscButton),
            ("playlist-menu-list", fiftyView.listButton)
        ]
        for (slug, button) in menus {
            button.action?()
            fiftyView.layoutSubtreeIfNeeded()
            assertTrue(fiftyView.activePopupMenu != nil, "\(slug) opened SkinnedPopupMenuView")
            for scale in [1, 2] {
                try savePNG(fiftyView, scale: scale, name: slug)
            }
            fiftyView.activePopupMenu?.close()
        }

        // 3. Track Info for MP3 and FLAC from scripts/fixtures/ (only if fixtures exist)
        for (name, slug) in [("tone.mp3", "track-info-mp3"), ("tone.flac", "track-info-flac")] {
            let file = fixtures.appendingPathComponent(name)
            guard FileManager.default.fileExists(atPath: file.path) else {
                print("  [skip] \(slug): no \(name) in scripts/fixtures/")
                continue
            }
            let meta = awaitValue { await AudioMetadataService.shared.readMetadata(from: file) }
            for scale in [1, 2] {
                let win = NSWindow(
                    contentRect: NSRect(x: 0, y: 0, width: 620, height: 520),
                    styleMask: [.titled, .closable, .miniaturizable],
                    backing: .buffered,
                    defer: false
                )
                let root = TrackInfoView(viewModel: TrackInfoViewModel(metadata: meta))
                    .environment(\.displayScale, CGFloat(scale))
                win.installScaledDialog(root)
                win.makeFirstResponder(nil)
                if let contentView = win.contentView {
                    contentView.layoutSubtreeIfNeeded()
                    RunLoop.main.run(until: Date().addingTimeInterval(0.04))
                    win.makeFirstResponder(nil)
                    contentView.layoutSubtreeIfNeeded()
                    try savePNG(contentView, scale: scale, name: slug)
                }
                win.close()
            }
        }

        // 4. Visualizer Studio: deterministic built-in presets on fixed input
        // Presets 3 (.matrixRain) and 4 (.solarOrb) initialize private particle arrays with CGFloat.random in init,
        // so frames vary across runs without modifying YarixAmp/.
        let studioSize = NSSize(width: 480, height: 320)
        let fixedSpectrum: [Float] = (0..<64).map { Float(64 - $0) / 64.0 * 0.85 }
        let fixedWaveform: [Float] = (0..<128).map { sinf(Float($0) * .pi / 16.0) * 0.75 }
        let deterministicPresets: [(StudioVisualizerPreset, String)] = [
            (.fireSpectrum, "studio-fire-spectrum"),
            (.phosphorOscilloscope, "studio-phosphor-oscilloscope"),
            (.neonCyber, "studio-neon-cyber")
        ]
        for (preset, slug) in deterministicPresets {
            let win = NSWindow(contentRect: NSRect(origin: .zero, size: studioSize), styleMask: [.borderless], backing: .buffered, defer: false)
            let studio = RetroVisualizerView(frame: NSRect(origin: .zero, size: studioSize))
            win.contentView = studio
            studio.spectrum = fixedSpectrum
            studio.waveform = fixedWaveform
            studio.currentPreset = preset
            studio.layoutSubtreeIfNeeded()
            for scale in [1, 2] {
                try savePNG(studio, scale: scale, name: slug)
            }
            studio.closeVisualization()
            win.close()
        }
        print("  [skip] studio-matrix-rain, studio-solar-orb: non-deterministic CGFloat.random particle init in RetroVisualizerView.init")

        // 5. General Purpose plug-in window (Lyrics): GEN.BMP frame, playlist colours/font, selected line.
        let lyricsLines = [
            "One more time",
            "We're gonna celebrate",
            "Oh yeah, all right",
            "Don't stop the dancing",
        ]
        let lyricsSize = GenWindowFrameView.snappedSize(NSSize(width: AppConstants.Window.width, height: 290))
        let skins: [(name: String, url: URL?)] = [
            ("base", nil),
            ("neox", URL(fileURLWithPath: FileManager.default.currentDirectoryPath).appendingPathComponent("skin/NeoX.wsz")),
        ]
        for skin in skins {
            if let url = skin.url {
                guard SkinManager.shared.loadSkin(from: url) else { print("  [skip] lyrics-\(skin.name): skin missing"); continue }
            } else {
                SkinManager.shared.resetToBaseSkin()
            }
            let content = PluginLinesView()
            content.setLines(Array(repeating: lyricsLines, count: 6).flatMap { $0 }) // more than fit: the scroll thumb shows
            content.selectLine(1)
            let frame = GenWindowFrameView(title: "Lyrics", content: content)
            frame.frame = NSRect(origin: .zero, size: lyricsSize)
            frame.layoutSubtreeIfNeeded()
            for scale in [1, 2] {
                try savePNG(frame, scale: scale, name: "lyrics-\(skin.name)")
            }
        }

        // 6. General Purpose Configure generated from MacAmpPluginSettings (the Sleep Timer SDK example).
        let sleepBundle = URL(fileURLWithPath: FileManager.default.currentDirectoryPath)
            .appendingPathComponent("build/plugins/YarixAmp Sleep Timer.macampplugin")
        if FileManager.default.fileExists(atPath: sleepBundle.path),
           let plugin = try PluginManager.install(sleepBundle).general {
            let host = PlayerCoordinator.shared.generalPlugins
            host.setEnabled(plugin, true)
            for skin in skins {
                if let url = skin.url {
                    guard SkinManager.shared.loadSkin(from: url) else { print("  [skip] general-sleep-\(skin.name): skin missing"); continue }
                } else {
                    SkinManager.shared.resetToBaseSkin()
                }
                for scale in [1, 2] {
                    let vm = PreferencesViewModel()
                    let win = NSWindow(contentRect: .zero, styleMask: [.titled, .closable], backing: .buffered, defer: false)
                    let root = PreferencesView(viewModel: vm, configuring: .general(plugin.id)) {}
                        .environment(\.displayScale, CGFloat(scale))
                    win.installScaledDialog(root)
                    win.makeFirstResponder(nil)
                    win.contentView?.layoutSubtreeIfNeeded()
                    RunLoop.main.run(until: Date().addingTimeInterval(0.05))
                    if let content = win.contentView { try savePNG(content, scale: scale, name: "general-sleep-\(skin.name)") }
                    win.close()
                }
            }
            host.setEnabled(plugin, false)
            _ = spinRunLoop(until: { host.processID(for: plugin.id) == nil }, timeout: 2)
            try? FileManager.default.removeItem(at: PluginManager.folder.appendingPathComponent(sleepBundle.lastPathComponent))
            PluginManager.reload()
        } else {
            print("  [skip] general-sleep snapshots: build the example with plugins/gen_sleep/build.sh")
        }

        // 7. Lyrics Configure (generated from MacAmpPluginSettings: choice + number + choice) and centred window style.
        SkinManager.shared.resetToBaseSkin()
        let lyricsBundle = URL(fileURLWithPath: FileManager.default.currentDirectoryPath)
            .appendingPathComponent("build/plugins/YarixAmp Lyrics.macampplugin")
        if FileManager.default.fileExists(atPath: lyricsBundle.path), let plugin = try PluginManager.install(lyricsBundle).general {
            let host = PlayerCoordinator.shared.generalPlugins
            host.setEnabled(plugin, true)
            _ = spinRunLoop(until: { host.windows.window(pluginID: plugin.id, windowID: "lyrics") != nil }, timeout: 3)
            _ = host.setSetting(.string("Center"), key: "align", plugin: plugin)
            _ = host.setSetting(.int(13), key: "size", plugin: plugin)
            _ = spinRunLoop(until: {
                host.windows.style(pluginID: plugin.id, windowID: "lyrics") == PluginWindowStyle(fontName: nil, fontSize: 13, alignment: .center)
            }, timeout: 2)
            for scale in [1, 2] {
                let win = NSWindow(contentRect: .zero, styleMask: [.titled, .closable], backing: .buffered, defer: false)
                win.installScaledDialog(PreferencesView(viewModel: PreferencesViewModel(), configuring: .general(plugin.id)) {}
                    .environment(\.displayScale, CGFloat(scale)))
                win.makeFirstResponder(nil)
                win.contentView?.layoutSubtreeIfNeeded()
                RunLoop.main.run(until: Date().addingTimeInterval(0.05))
                if let content = win.contentView { try savePNG(content, scale: scale, name: "lyrics-configure-base") }
                win.close()
                let content = PluginLinesView()
                content.style = host.windows.style(pluginID: plugin.id, windowID: "lyrics") ?? PluginWindowStyle(fontName: nil, fontSize: 13, alignment: .center)
                content.setLines(lyricsLines)
                content.selectLine(1)
                let frame = GenWindowFrameView(title: "Lyrics", content: content)
                frame.frame = NSRect(origin: .zero, size: lyricsSize)
                frame.layoutSubtreeIfNeeded()
                try savePNG(frame, scale: scale, name: "lyrics-center-base")
            }
            host.setEnabled(plugin, false)
            _ = spinRunLoop(until: { host.processID(for: plugin.id) == nil }, timeout: 2)
            try? FileManager.default.removeItem(at: PluginManager.folder.appendingPathComponent(lyricsBundle.lastPathComponent))
            PluginManager.reload()
        } else {
            print("  [skip] lyrics-configure snapshots: build the plug-in with plugins/gen_lyrics/build.sh")
        }

        // 8. General Purpose Configure for an incompatible plug-in ("needs a newer YarixAmp").
        SkinManager.shared.resetToBaseSkin()
        let newerRoot = FileManager.default.temporaryDirectory.appendingPathComponent("yarixamp-snap-newer-\(UUID().uuidString)", isDirectory: true)
        let newerBundle = newerRoot.appendingPathComponent("Future Controls.macampplugin")
        let newerMacOS = newerBundle.appendingPathComponent("Contents/MacOS")
        try FileManager.default.createDirectory(at: newerMacOS, withIntermediateDirectories: true)
        let newerInfo: [String: Any] = [
            "CFBundleIdentifier": "com.yarixamp.snapshot.newer",
            "CFBundleShortVersionString": "1.0",
            "MacAmpPluginKind": "general",
            "MacAmpPluginTitle": "Future Controls 1.0 [gen_future]",
            "MacAmpPluginTool": "gen_future",
            "MacAmpPluginAPI": 1,
            "MacAmpPluginNetwork": false,
            "MacAmpPluginRequires": ["window.controls"],
        ]
        try PropertyListSerialization.data(fromPropertyList: newerInfo, format: .xml, options: 0)
            .write(to: newerBundle.appendingPathComponent("Contents/Info.plist"))
        let newerTool = newerMacOS.appendingPathComponent("gen_future")
        try "#!/bin/sh\nexit 0\n".write(to: newerTool, atomically: true, encoding: .utf8)
        try FileManager.default.setAttributes([.posixPermissions: 0o755], ofItemAtPath: newerTool.path)
        if let newerPlugin = try PluginManager.install(newerBundle).general {
            for scale in [1, 2] {
                let win = NSWindow(contentRect: .zero, styleMask: [.titled, .closable], backing: .buffered, defer: false)
                win.installScaledDialog(PreferencesView(viewModel: PreferencesViewModel(), configuring: .general(newerPlugin.id)) {}
                    .environment(\.displayScale, CGFloat(scale)))
                win.makeFirstResponder(nil)
                win.contentView?.layoutSubtreeIfNeeded()
                RunLoop.main.run(until: Date().addingTimeInterval(0.05))
                if let content = win.contentView { try savePNG(content, scale: scale, name: "general-newer-base") }
                win.close()
            }
            try? FileManager.default.removeItem(at: PluginManager.folder.appendingPathComponent(newerBundle.lastPathComponent))
            PluginManager.reload()
        }
        try? FileManager.default.removeItem(at: newerRoot)

        // 9. Core Audio output settings, every tab (docs/UI-screens/plugins/plugin-direct-sound-*.png)
        for tab in OutputConfigTab.allCases {
            let win = NSWindow(contentRect: .zero, styleMask: [.titled, .closable], backing: .buffered, defer: false)
            win.installScaledDialog(PreferencesView(viewModel: PreferencesViewModel(), configuring: .coreAudio, outputTab: tab) {}
                .environment(\.displayScale, 2))
            win.makeFirstResponder(nil)
            win.contentView?.layoutSubtreeIfNeeded()
            RunLoop.main.run(until: Date().addingTimeInterval(0.1))
            if let content = win.contentView { try savePNG(content, scale: 2, name: "output-\(tab.rawValue.lowercased())") }
            win.close()
        }
    }
}
