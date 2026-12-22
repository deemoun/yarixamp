import Cocoa
import Carbon
import Foundation
import AVFoundation
import CoreMedia
import Network
import UniformTypeIdentifiers
import SwiftUI
import CGoom
import CAVS
@testable import YarixAmp

func visualizerTests() {
    // 6. Retro Visualizer Studio Mode & Presets Tests
    testGroup("Retro Visualizer Studio & Presets") {
        let presets = StudioVisualizerPreset.allCases
        assertEqual(presets.count, 10, "Studio has 7 built-ins plus MilkDrop, GOOM and AVS")
        assertEqual(StudioVisualizerPreset.builtIns,
                    [.fireSpectrum, .phosphorOscilloscope, .neonCyber, .matrixRain, .solarOrb, .spectrogram, .waveform],
                    "The built-ins are one Studio entry")
        // The Studio saves what it shows to the real session; put the user's back
        let userState = PersistenceManager.shared.state
        defer { PersistenceManager.shared.state = userState }
        let studio = RetroVisualizerView(frame: NSRect(x: 0, y: 0, width: 320, height: 200))
        studio.currentPreset = .spectrogram
        var cycle: [StudioVisualizerPreset] = []
        var avsSelected: [Bool] = []
        for _ in 0..<4 {
            studio.cyclePreset()
            cycle.append(studio.currentPreset)
            avsSelected.append(PersistenceManager.shared.state.avsPluginSelected)
        }
        assertEqual(cycle, [.milkdrop, .goom, .avs, .spectrogram], "Space walks the four groups, back to the last built-in")
        assertEqual(avsSelected, [false, false, true, false], "What is shown is the selected vis plug-in")
        studio.currentPreset = .waveform
        let click = NSEvent.mouseEvent(with: .rightMouseDown, location: .zero, modifierFlags: [], timestamp: 0,
                                       windowNumber: 0, context: nil, eventNumber: 0, clickCount: 1, pressure: 1)!
        let menu = studio.menu(for: click)!
        assertEqual(Array(menu.items.prefix(3).map(\.title)), ["Fullscreen", "", "Presets"], "Right-click is laid out as AVS's")
        let presetItems = menu.items[2].submenu!.items
        assertEqual(presetItems.map(\.title), StudioVisualizerPreset.builtIns.map(\.title), "Presets lists the built-ins")
        assertEqual(presetItems.first { $0.state == .on }?.title, StudioVisualizerPreset.waveform.title, "the one shown is checked")
        assertTrue(menu.items.contains { $0.title == "Colors" }, "the scrolling ones keep their colors in the same menu")
        let solar = presetItems.first { $0.title == StudioVisualizerPreset.solarOrb.title }!
        _ = (solar.target as AnyObject).perform(solar.action, with: solar)
        assertEqual(studio.currentPreset, .solarOrb, "Picking one shows it")
        let root = URL(fileURLWithPath: "/presets", isDirectory: true)
        let milk = ["Reaction/Ripples/b.milk", "Dancer/a.milk", "top.milk", "Dancer/Comet/c.milk", "Reaction/d.milk"]
            .map { root.appendingPathComponent($0) }
        let top = RetroVisualizerView.folderContents(of: root, in: milk)
        assertEqual(top.subfolders, ["Dancer", "Reaction"], "MilkDrop's right-click lists its folders as AVS does")
        assertEqual(top.presets.map(\.lastPathComponent), ["top.milk"], "and the presets right in the folder")
        let dancer = RetroVisualizerView.folderContents(of: root.appendingPathComponent("Dancer", isDirectory: true), in: milk)
        assertEqual(dancer.subfolders, ["Comet"])
        assertEqual(dancer.presets.map(\.lastPathComponent), ["a.milk"], "a folder holds only its own presets")
        let names = ["Reaction/Liquid Ripples/Flexi - wave", "Dancer/Comet/Geiss - ripples", "Fractal/Julia"]
        assertEqual(Win32Dialog.matches("", in: names), [0, 1, 2], "Find preset lists everything until something is typed")
        assertEqual(Win32Dialog.matches("RIPPLES", in: names), [0, 1], "it finds a word in folders and names, in any case")
        assertEqual(Win32Dialog.matches("ripples liquid", in: names), [0], "every word must be there, in any order")
        // The same keys in all four: , . step the shown one's presets, Space the next mode
        func press(_ code: Int, _ characters: String) {
            studio.keyDown(with: NSEvent.keyEvent(with: .keyDown, location: .zero, modifierFlags: [], timestamp: 0, windowNumber: 0,
                                                  context: nil, characters: characters, charactersIgnoringModifiers: characters,
                                                  isARepeat: false, keyCode: UInt16(code))!)
        }
        studio.currentPreset = .fireSpectrum
        press(kVK_ANSI_Comma, ",")
        assertEqual(studio.currentPreset, .waveform, ", steps back through the built-ins, round to the last")
        press(kVK_ANSI_Period, ".")
        assertEqual(studio.currentPreset, .fireSpectrum, ". steps forward")
        press(kVK_Space, " ")
        assertEqual(studio.currentPreset, .milkdrop, "Space goes to the next mode")
        studio.currentPreset = .waveform
        studio.currentPreset = .milkdrop
        let saved = PersistenceManager.shared.state
        assertEqual(saved.studioPreset, .milkdrop, "The Studio remembers what it showed last")
        assertEqual(saved.studioBuiltIn, .waveform, "and the last built-in, for Space to come back to")
        studio.closeVisualization()
        assertEqual(presets[0].title, "Fire Spectrum & Peak Glow", "Preset 0 title matches")
        assertEqual(presets[1].title, "Retro Phosphor CRT Oscilloscope", "Preset 1 title matches")
        assertEqual(presets[2].title, "Neon Cyber City Spectrum", "Preset 2 title matches")
        assertEqual(presets[3].title, "Matrix Digital Rain", "Preset 3 title matches")
        assertEqual(presets[4].title, "Solar Radial Orb", "Preset 4 title matches")
        assertEqual(presets[5].title, "Milkdrop (projectM)", "Preset 5 title matches")
        assertEqual(presets[6].title, "What A Goom!", "Preset 6 title matches")
        assertEqual(presets[7].title, "Advanced Visualization Studio", "Preset 7 title matches")
        assertEqual(presets[8].title, "Spectrogram", "Preset 8 title matches")
        assertEqual(presets[9].title, "Waveform", "Preset 9 title matches")

        // Dockable windows: Winamp's, the Visualizer Studio and installed plug-in windows
        let windowIDs = WindowID.allCases
        assertEqual(windowIDs, [.main, .equalizer, .playlist, .library, .video, .studio, .albumArt], "Dockable windows")
        assertTrue(WindowID.plugin("com.example.lyrics").keepsOwnSize, "Plug-in windows keep their size in Double Size mode")
        assertTrue(WindowID.studio.keepsOwnSize, "The Studio keeps its size in Double Size mode")
        assertTrue(WindowID.library.keepsOwnSize && WindowID.playlist.keepsOwnSize && !WindowID.main.keepsOwnSize,
                   "Playlist and Library keep their size in Double Size mode, like Winamp")
        assertTrue(windowIDs.contains(.main), "WindowID contains .main")
        assertTrue(windowIDs.contains(.equalizer), "WindowID contains .equalizer")
        assertTrue(windowIDs.contains(.playlist), "WindowID contains .playlist")
    }

    testGroup("Spectrogram rows and colors") {
        let bins = Spectrogram.makeRowBins(sampleRate: 44_100)
        assertEqual(bins.count, Spectrogram.rows, "One bin range per row")
        assertTrue(bins.allSatisfy { !$0.isEmpty && $0.lowerBound >= 1 && $0.upperBound <= 2048 }, "Every row reads at least one real bin")
        assertTrue(bins.first!.lowerBound > bins.last!.lowerBound, "Row 0 is the top (high frequencies)")
        assertTrue(abs(bins.last!.lowerBound - Int(20 / (44_100.0 / 4096))) <= 1, "The bottom row starts near 20 Hz")
        assertEqual(Spectrogram.position(of: 20), 0, "20 Hz is the bottom")
        assertTrue(abs(Spectrogram.position(of: 20_000) - 1) < 1e-9, "20 kHz is the top")
        for palette in VisualizerPalette.allCases {
            assertEqual(palette.colorTable(skin: VisualizerColors.defaultColors()).count, 256 * 3, "\(palette) has 256 RGB entries")
        }
        assertEqual(Array(VisualizerPalette.fire.colorTable(skin: []).prefix(3)), [0, 0, 0], "Fire starts black")
        assertEqual(Array(VisualizerPalette.midnight.colorTable(skin: []).prefix(3)), [10, 10, 14], "A theme starts on its background")
        let glacier = VisualizerPalette.glacier.colorTable(skin: [])
        assertTrue(glacier[255 * 3] < glacier[0], "On light Glacier loud is darker than quiet")
        // The waveform's envelope: a min, max pair for every 256 frames of all the audio, held until it is taken
        let envelopeFormat = AVAudioFormat(standardFormatWithSampleRate: 44_100, channels: 2)!
        let envelopeAudio = AVAudioPCMBuffer(pcmFormat: envelopeFormat, frameCapacity: 2048)!
        envelopeAudio.frameLength = 2048
        for frame in 0..<2048 {
            let value: Float = frame == 300 ? 0.8 : frame == 700 ? -0.6 : 0.1
            envelopeAudio.floatChannelData![0][frame] = value
            envelopeAudio.floatChannelData![1][frame] = value
        }
        VisualizerPCMFeed.setActive(true)
        VisualizerPCMFeed.add(envelopeAudio)
        var envelope: [Float] = []
        VisualizerPCMFeed.consumeEnvelope { envelope = $0 }
        VisualizerPCMFeed.setActive(false)
        assertEqual(envelope.count, 16, "2048 frames make 8 min, max pairs, beyond the 1024-frame snapshot")
        assertEqual(envelope[3], 0.8, "Frame 300 is block 1's high")
        assertEqual(envelope[4], -0.6, "Frame 700 is block 2's low")
        assertEqual(envelope[14], 0.1, "A plain block is flat")
        let spectrogram = Spectrogram(speed: .faster)
        assertEqual(spectrogram.image(palette: .classic)?.width, 256, "Faster shows 256 columns")
        spectrogram.setSpeed(.slower)
        assertEqual(spectrogram.image(palette: .skin)?.height, Spectrogram.rows, "The picture is one row per bin range")
    }

    testGroup("MilkDrop preset catalog and visualizer PCM") {
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString, isDirectory: true)
        let nested = folder.appendingPathComponent("Pack", isDirectory: true)
        try FileManager.default.createDirectory(at: nested, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: folder) }
        for file in [folder.appendingPathComponent("Preset 10.milk"), nested.appendingPathComponent("Preset 2.MILK"),
                     folder.appendingPathComponent(".hidden.milk"), folder.appendingPathComponent("not-a-preset.txt")] {
            try Data().write(to: file)
        }
        try FileManager.default.createDirectory(at: folder.appendingPathComponent("directory.milk"), withIntermediateDirectories: true)
        assertEqual(MilkdropView.findPresets(in: folder).map(\.lastPathComponent), ["Preset 2.MILK", "Preset 10.milk"])

        let format = AVAudioFormat(standardFormatWithSampleRate: 44_100, channels: 2)!
        let audio = AVAudioPCMBuffer(pcmFormat: format, frameCapacity: 2)!
        audio.frameLength = 2
        audio.floatChannelData![0][0] = 0.1
        audio.floatChannelData![0][1] = 0.2
        audio.floatChannelData![1][0] = 0.3
        audio.floatChannelData![1][1] = 0.4
        VisualizerPCMFeed.setActive(true)
        defer { VisualizerPCMFeed.setActive(false) }
        VisualizerPCMFeed.add(audio)
        var received: [Float] = []
        VisualizerPCMFeed.consume { received = Array(UnsafeBufferPointer(start: $0, count: $1 * 2)) }
        assertEqual(received, [0.1, 0.3, 0.2, 0.4], "Both channels reach the visualizer in frame order")
        VisualizerPCMFeed.consume { _, _ in assertTrue(false, "A snapshot must only be consumed once") }
        VisualizerPCMFeed.add(audio)
        VisualizerPCMFeed.setActive(false)
        VisualizerPCMFeed.add(audio)
        VisualizerPCMFeed.consume { _, _ in assertTrue(false, "An inactive visualizer must not receive PCM") }
    }

    testGroup("GOOM original engine and preferences") {
        var state = AppState()
        assertTrue(!state.goomPluginSelected, "Older sessions default to Studio")
        assertEqual(state.goomOptions, GoomOptions())
        state.goomOptions.frameRate = 15
        let decoded = try JSONDecoder().decode(AppState.self, from: JSONEncoder().encode(state))
        assertEqual(decoded.goomOptions.frameLimit, 15)

        assertTrue(!macamp_goom_start(0, 240, false), "The engine rejects invalid dimensions")
        assertTrue(macamp_goom_start(320, 240, false), "The original engine starts")
        defer { macamp_goom_stop() }
        let samples = (0..<1024).map { sin(Float($0) / 8) }
        for effect in Int32(1)...8 {
            let rendered = samples.withUnsafeBufferPointer {
                macamp_goom_render($0.baseAddress, 512, effect, 30, "100% stereo", nil)
            }
            assertTrue(rendered != nil, "Original effect \(effect) renders")
        }
        assertTrue(macamp_goom_resize(256, 256, true), "Cube texture dimensions and CinemaScope are supported")
        assertTrue(macamp_goom_render(nil, 0, 0, -1, nil, macamp_goom_credits()) != nil, "Credits render with silent input")
    }

    testGroup("AVS engine and bundled presets") {
        var state = AppState()
        assertTrue(!state.avsPluginSelected, "Older sessions keep their plug-in")
        assertTrue(state.avsRandomSwitch && state.avsRandomSeconds == 10, "2.6.1 defaults: a random preset every 10 seconds")
        state.avsPluginSelected = true
        state.avsPresetPath = "/tmp/x.avs"
        let decoded = try JSONDecoder().decode(AppState.self, from: JSONEncoder().encode(state))
        assertTrue(decoded.avsPluginSelected && decoded.avsPresetPath == "/tmp/x.avs", "AVS settings are saved")

        let presets = AVSPresets.scan(URL(fileURLWithPath: "YarixAmp/Resources/AVS")).allPresets
        assertEqual(presets.count, 35, "The 35 presets of the 2005 source release are bundled")
        let handle = avs_init(NSTemporaryDirectory(), AVS_AUDIO_EXTERNAL, AVS_BEAT_EXTERNAL)
        assertTrue(handle != 0, "libavs starts")
        defer { avs_free(handle) }
        let vis = AVSVisData()
        let tone = (0..<2048).flatMap { i -> [Float] in
            let v = sin(Float(i) * 2 * .pi * 110 / 44_100) * 0.8
            return [v, v]
        }
        tone.withUnsafeBufferPointer { vis.append($0.baseAddress!, frames: 1024) }
        _ = vis.analyze()
        var pixels = [UInt32](repeating: 0, count: 288 * 320)
        var lit = 0
        for preset in presets {
            let data = try Data(contentsOf: preset)
            let loaded = data.withUnsafeBytes { avs_preset_set_legacy(handle, $0.bindMemory(to: UInt8.self).baseAddress, data.count) }
            assertTrue(loaded, "\(preset.lastPathComponent) loads")
            var rendered = true
            for frame in 0..<20 {
                _ = vis.bytes.withUnsafeBufferPointer { avs_audio_set_legacy(handle, $0.baseAddress) }
                rendered = rendered && pixels.withUnsafeMutableBytes {
                    avs_render_frame(handle, $0.baseAddress, 288, 320, -1, frame % 8 == 0, AVS_PIXEL_RGB0_8)
                }
            }
            assertTrue(rendered, "\(preset.lastPathComponent) renders")
            if pixels.contains(where: { $0 & 0xFF_FFFF != 0 }) { lit += 1 }
        }
        assertTrue(lit >= presets.count - 3, "Nearly every preset draws something (\(lit) of \(presets.count))")
    }

    testGroup("AVS presets with numbers no preset should have") {
        // A legacy preset with one APE effect; on 0.16's libavs the first two crash (checked with a C harness).
        // Buffer 99 reads as 0, so the last one reloads the ring past 32 bits while the old instance is alive
        func preset(ape: String, _ fields: [UInt32], tail: [UInt8] = []) -> Data {
            func le(_ v: UInt32) -> [UInt8] { withUnsafeBytes(of: v.littleEndian, Array.init) }
            let body = fields.flatMap(le) + tail
            let id = Array(ape.utf8) + [UInt8](repeating: 0, count: 32 - ape.utf8.count)
            var bytes: [UInt8] = Array("Nullsoft AVS Preset 0.2\u{1a}".utf8) + [1]
            bytes += le(0x4000) + id
            bytes += le(UInt32(body.count)) + body
            return Data(bytes)
        }
        // Color Map: 16 bytes of settings, 8 map headers (enabled, colours, id, 48-byte file name), the first map's one colour
        func header(_ colors: UInt32) -> [UInt32] { [1, colors, 0] + [UInt32](repeating: 0, count: 12) }
        var fields: [UInt32] = [0, 0, 0, 0] + header(1)
        for _ in 1..<8 { fields += header(0) }
        fields += [0x7FFF_FFFF, 0xFF_0000, 0]
        let colorMap = preset(ape: "Color Map", fields)
        // Multi Delay: input mode into the first buffer, its delay so long the ring's size wrapped 32 bits (aborted on 0.16);
        // and buffer 99 of 6
        let multiDelay = { (buffer: UInt32) in preset(ape: "Holden05: Multi Delay", [1, buffer, 0, 0x7FFF_FFFF] + [UInt32](repeating: 0, count: 10)) }
        let handle = avs_init(NSTemporaryDirectory(), AVS_AUDIO_EXTERNAL, AVS_BEAT_EXTERNAL)
        defer { avs_free(handle) }
        var pixels = [UInt32](repeating: 0, count: 288 * 320)
        for (name, data) in [("Color Map position past its table", colorMap), ("Multi Delay ring past 32 bits", multiDelay(0)),
                             ("Multi Delay buffer past its six", multiDelay(99))] {
            let loaded = data.withUnsafeBytes { avs_preset_set_legacy(handle, $0.bindMemory(to: UInt8.self).baseAddress, data.count) }
            assertTrue(loaded, "\(name): loads")
            let rendered = (0..<3).allSatisfy { frame in
                pixels.withUnsafeMutableBytes { avs_render_frame(handle, $0.baseAddress, 288, 320, -1, frame == 0, AVS_PIXEL_RGB0_8) }
            }
            assertTrue(rendered, "\(name): renders")
        }
    }

    testGroup("AVS vis data and beat detection") {
        let vis = AVSVisData()
        let silence = [Float](repeating: 0, count: 2048)
        silence.withUnsafeBufferPointer { vis.append($0.baseAddress!, frames: 1024) }
        assertTrue(!vis.analyze(), "Silence is no beat")
        assertTrue(vis.bytes.allSatisfy { $0 == 0 }, "Silence: empty spectrum and a flat waveform")
        // 440 Hz: FFT bin 440 / (44100 / 1024) = 10, spectrum index 10 * 576 / 512 = 11
        let tone = (0..<2048).flatMap { i -> [Float] in
            let v = sin(Float(i) * 2 * .pi * 440 / 44_100) * 0.8
            return [v, -v]
        }
        tone.withUnsafeBufferPointer { vis.append($0.baseAddress!, frames: 1024) }
        assertTrue(vis.analyze(), "A loud start after silence is a beat")
        let spectrum = vis.bytes.prefix(576).map { UInt8(bitPattern: $0) }
        assertTrue(spectrum[11] > 200 && spectrum[400] < 60, "The tone peaks in its own band (\(spectrum[11]), \(spectrum[400]))")
        let left = vis.bytes[1152..<1728], right = vis.bytes[1728..<2304]
        assertTrue(left.max()! > 90 && zip(left, right).allSatisfy { $0 == -$1 }, "Waveform: signed 8-bit per channel")
        var later: [Bool] = []
        for _ in 0..<10 {
            tone.withUnsafeBufferPointer { vis.append($0.baseAddress!, frames: 735) }
            later.append(vis.analyze())
        }
        assertTrue(!later.suffix(5).contains(true), "A steady tone stops beating: the peak follows the level")
    }

    testGroup("AVS view, transitions, slots and import") {
        _ = NSApplication.shared
        assertTrue(AVSView.renderSize(for: NSSize(width: 284, height: 314)) == (284, 314), "Winamp's AVS window renders 1:1")
        assertTrue(AVSView.renderSize(for: NSSize(width: 283, height: 313)) == (280, 312), "Rounded to libavs' steps")
        assertTrue(AVSView.renderSize(for: NSSize(width: 1512, height: 982)) == (504, 326), "Full screen renders at a third")

        assertEqual(AVSPresets.importPresets(from: [URL(fileURLWithPath: "YarixAmp/Resources/AVS")]), 35, "Import copies a folder")
        assertEqual(AVSPresets.importPresets(from: [URL(fileURLWithPath: "YarixAmp/Resources/AVS")]), 0, "Existing presets are kept")
        let imported = AVSPresets.scan()
        assertEqual(imported.subfolders.first?.url.lastPathComponent, "AVS", "A folder becomes a submenu")

        // The Winamp 2.95 pack: a .macampplugin of kind avs-presets, installed into newpicks
        let pack = FileManager.default.temporaryDirectory.appendingPathComponent("Test AVS Presets.macampplugin")
        let packFolder = pack.appendingPathComponent("Contents/Resources/newpicks")
        try? FileManager.default.removeItem(at: pack)
        try FileManager.default.createDirectory(at: packFolder, withIntermediateDirectories: true)
        for preset in imported.allPresets.prefix(3) {
            try FileManager.default.copyItem(at: preset, to: packFolder.appendingPathComponent(preset.lastPathComponent))
        }
        try (["MacAmpPluginKind": "avs-presets", "MacAmpPluginTitle": "Test presets"] as NSDictionary)
            .write(to: pack.appendingPathComponent("Contents/Info.plist"))
        let read = PluginManager.presetPack(pack)
        assertEqual(read?.title, "Test presets", "A preset pack is recognised")
        assertTrue(PluginManager.read(pack) == nil, "It is not a converter")
        assertEqual(AVSPresets.importPresets(from: read?.folders ?? []), 3, "Installing it copies its presets")
        assertEqual(AVSPresets.importPresets(from: read?.folders ?? []), 0, "Installing it again adds nothing")
        assertTrue(AVSPresets.scan().subfolders.contains { $0.url.lastPathComponent == "newpicks" && $0.presets.count == 3 },
                   "The pack's folder becomes the newpicks submenu, as in Winamp")
        assertTrue(read?.milkdrop == false, "An AVS pack is not MilkDrop's")
        // MilkDrop's pack: kind milkdrop-presets, its theme folders copied as they are, the notes left out
        let milkPack = FileManager.default.temporaryDirectory.appendingPathComponent("Test MilkDrop Presets.macampplugin")
        let milkResources = milkPack.appendingPathComponent("Contents/Resources")
        try? FileManager.default.removeItem(at: milkPack)
        try FileManager.default.createDirectory(at: milkResources.appendingPathComponent("Dancer/Comet"), withIntermediateDirectories: true)
        try Data("[preset00]".utf8).write(to: milkResources.appendingPathComponent("Dancer/Comet/a.milk"))
        try Data("[preset00]".utf8).write(to: milkResources.appendingPathComponent("Dancer/b.milk"))
        try Data("public domain".utf8).write(to: milkResources.appendingPathComponent("LICENSE.md"))
        try FileManager.default.createSymbolicLink(atPath: milkResources.appendingPathComponent("Dancer/link.milk").path, withDestinationPath: "/etc/hosts")
        try FileManager.default.createSymbolicLink(atPath: milkResources.appendingPathComponent("Dancer/Everything").path, withDestinationPath: "/")
        try (["MacAmpPluginKind": "milkdrop-presets", "MacAmpPluginTitle": "Test MilkDrop"] as NSDictionary)
            .write(to: milkPack.appendingPathComponent("Contents/Info.plist"))
        let milkRead = PluginManager.presetPack(milkPack)
        assertTrue(milkRead?.milkdrop == true, "A MilkDrop pack is recognised as MilkDrop's")
        let milkTarget = FileManager.default.temporaryDirectory.appendingPathComponent("Test Milkdrop", isDirectory: true)
        try? FileManager.default.removeItem(at: milkTarget)
        defer { try? FileManager.default.removeItem(at: milkTarget); try? FileManager.default.removeItem(at: milkPack) }
        assertEqual(PluginManager.copyPresets(milkRead?.folders ?? [], extension: MilkdropView.fileExtension, into: milkTarget), 2,
                    "Installing it copies its presets, not the links in it")
        assertEqual(MilkdropView.findPresets(in: milkTarget).map(\.lastPathComponent), ["a.milk", "b.milk"], "in their folders")
        assertTrue(!FileManager.default.fileExists(atPath: milkTarget.appendingPathComponent("LICENSE.md").path), "the notes stay in the pack")
        guard let view = AVSView(studioFrame: NSRect(x: 0, y: 0, width: 284, height: 314)) else {
            assertTrue(false, "AVSView starts")
            return
        }
        let presets = imported.allPresets
        assertTrue(view.load(presets[0]), "A preset loads")
        assertEqual(view.presetName, presets[0].deletingPathExtension().lastPathComponent)
        for _ in 0..<5 { view.renderFrame(playing: true) }
        assertTrue(view.layer?.contents != nil, "Frames reach the layer")
        let first = view.handle
        assertTrue(view.load(presets[1], transition: true), "A random switch dissolves into the next preset")
        assertTrue(view.handle != first, "The new preset gets its own engine while the old one fades")
        view.renderFrame(playing: true)
        assertTrue(view.save(to: AVSView.slotURL(0)) && view.load(AVSView.slotURL(0)), "F1 slot: save with ⌃, load again")
        assertEqual(view.presetName, presets[1].deletingPathExtension().lastPathComponent, "A slot file is not a preset name")
        assertTrue(!view.load(URL(fileURLWithPath: "/nonexistent.avs")), "A missing preset is refused")

        let studio = RetroVisualizerView(frame: NSRect(x: 0, y: 0, width: 284, height: 314))
        studio.currentPreset = .avs
        studio.setActivity(visible: true, playing: true)
        assertTrue(studio.avsView?.presetURL != nil, "The AVS window shows a preset at once")
        let menu = studio.avsMenu()
        assertEqual(Array(menu.items.prefix(2).map(\.title)), ["Fullscreen", "AVS Editor"], "Right-click menu as in 2.6.1")
        assertTrue(menu.items.contains { $0.submenu?.items.count == 35 }, "Preset folders are submenus")
        let shown = studio.avsView?.presetURL
        studio.stepAVSPreset(by: 1)
        assertTrue(studio.avsView?.presetURL != shown, "U shows the next preset")
        assertEqual(PersistenceManager.shared.state.avsPresetPath, studio.avsView?.presetURL?.path, "The shown preset is remembered")
        studio.closeVisualization()
        assertTrue(studio.avsView == nil, "Closing frees the engine")
    }

    testGroup("AVS Editor: tree, commands and every effect's panel") {
        _ = NSApplication.shared
        let studio = RetroVisualizerView(frame: NSRect(x: 0, y: 0, width: 284, height: 314))
        studio.currentPreset = .avs
        studio.setActivity(visible: true, playing: false)
        defer { studio.closeVisualization() }
        let pulsar = URL(fileURLWithPath: "docs/winamp295-extracted/raw/029_bin.dat")
        let model = AVSEditorModel()
        model.studioProvider = { studio }
        if FileManager.default.fileExists(atPath: pulsar.path) { // docs/ is local only
            studio.avsView?.load(pulsar)
            model.refresh()
            assertEqual(model.nodes.map(\.title), ["Main", "Misc / Set render mode", "Trans / Blitter Feedback", "Trans / Fadeout",
                                                   "Render / SuperScope", "Trans / Blur"], "The tree of Screenshot_9")
            model.selected = model.nodes[4].id
            let code = model.selectedParameters.first { $0.name == "Point" }
            assertTrue(code.map { model.string($0.id).hasPrefix("vt=if(above(v,0),v*vd,v*vdi)") } == true, "SuperScope's Per Point code")
        }
        model.newPreset()
        assertEqual(model.nodes.map(\.title), ["Main"], "Preset ▸ New leaves Main")
        assertEqual(model.selectedParameters.map(\.name), ["Clear"], "Main shows only Clear every frame")
        let classic = model.effects.filter { AVSEffectNames.classicEffects.contains($0.name) }
        assertEqual(classic.count, 44, "The 2.6.1 effects libavs has (Text is not in it yet)")
        for effect in model.effects {
            model.selected = model.nodes[0].id
            model.add(effect)
            assertTrue(model.selectedNode?.depth == 1, "\(effect.name) is added to Main and selected")
            let panel = NSHostingView(rootView: AVSParameterPanel(model: model))
            panel.frame = NSRect(x: 0, y: 0, width: 360, height: 600)
            panel.layoutSubtreeIfNeeded()
        }
        assertEqual(model.nodes.count, model.effects.count + 1, "Every effect was added")
        var pixels = [UInt32](repeating: 0, count: 288 * 320)
        let rendered = pixels.withUnsafeMutableBytes { avs_render_frame(model.avs, $0.baseAddress, 288, 320, -1, true, AVS_PIXEL_RGB0_8) }
        assertTrue(rendered, "A preset with every effect renders")

        model.selected = model.nodes[1].id
        let first = model.nodes[1]
        model.duplicateSelected()
        assertEqual(model.nodes[2].title, first.title, "x2 clones after the original")
        model.removeSelected()
        assertEqual(model.nodes.count, model.effects.count + 1, "- removes the clone")
        model.selected = first.id
        model.setEnabled(false)
        assertTrue(model.nodes[1].enabled == false, "The Enabled box turns an effect off")
        let last = model.nodes.last!.id
        model.move(last, onto: first.id)
        assertEqual(model.nodes[1].id, last, "Dropping on a row puts the effect before it")

        let superScope = model.effects.first { $0.name == "SuperScope" }!
        model.newPreset()
        model.add(superScope)
        let colors = model.selectedParameters.first { $0.name == "Colors" }!
        assertEqual(model.listLength(colors.id), 1, "One colour to start with")
        model.addListElement(colors.id)
        assertEqual(model.listLength(colors.id), 2, "Cycle through 2 colours")
        let color = model.parameters(colors.info.children, count: Int(colors.info.children_length))[0]
        model.set(color.id, color: 0xFF8000, [1])
        assertEqual(model.color(color.id, [1]), 0xFF8000, "Colours are 0xRRGGBB")
        let point = model.selectedParameters.first { $0.name == "Point" }!
        model.set(point.id, string: "x=i*2-1; y=v")
        assertEqual(model.string(point.id), "x=i*2-1; y=v", "Expressions are set as typed")
    }

    testGroup("Visualizer Options") {
        let vis = VisualizerView()
        var options = VisualizerOptions()
        options.barFalloff = .moderate
        options.peakFalloff = .slow
        vis.options = options
        vis.mode = .spectrum
        vis.spectrumAmplitudes = Array(repeating: 0.8, count: 19)
        vis.spectrumAmplitudes = Array(repeating: 0.0, count: 19)
        let afterOneFrame = vis.spectrumAmplitudes[0]
        assertTrue(abs(afterOneFrame - (0.8 - VisualizerFalloff.moderate.barStep)) < 0.0001, "Bars fall by the falloff step instead of dropping to zero (got \(afterOneFrame))")
        for _ in 0..<200 { vis.spectrumAmplitudes = Array(repeating: 0.0, count: 19) }
        assertEqual(vis.spectrumAmplitudes[0], 0, "Bars eventually reach zero")

        // Options survive a session round-trip and old session files without the field still decode
        var state = AppState()
        state.visualizerOptions.analyzerStyle = .fire
        state.visualizerOptions.bands = .thin
        let data = try JSONEncoder().encode(state)
        let decoded = try JSONDecoder().decode(AppState.self, from: data)
        assertEqual(decoded.visualizerOptions.analyzerStyle, .fire, "Analyzer style persisted")
        assertEqual(decoded.visualizerOptions.bands, .thin, "Band mode persisted")
        var legacy = try JSONSerialization.jsonObject(with: data) as! [String: Any]
        legacy.removeValue(forKey: "visualizerOptionsStorage")
        legacy.removeValue(forKey: "manualPlaylistAdvanceStorage")
        let legacyState = try JSONDecoder().decode(AppState.self, from: JSONSerialization.data(withJSONObject: legacy))
        assertEqual(legacyState.visualizerOptions, VisualizerOptions(), "Old session.json decodes with default visualizer options")
        assertEqual(legacyState.manualPlaylistAdvance, false, "Old session.json decodes with manual advance off")

        // 76 thin bands -> 19 thick bars (max of each group of 4)
        let analyzer = FFTAnalyzer()
        let fmt = AVAudioFormat(standardFormatWithSampleRate: 44100, channels: 2)!
        let tone = AVAudioPCMBuffer(pcmFormat: fmt, frameCapacity: 1024)!
        tone.frameLength = 1024
        for c in 0..<2 { for i in 0..<1024 { tone.floatChannelData![c][i] = 0.5 * sinf(Float(i) * 0.3) } }
        var thin = [Float](repeating: 0, count: 76), wave = [Float](repeating: 0, count: 76)
        assertTrue(analyzer.analyze(buffer: tone, spectrum: &thin, waveform: &wave), "Thin-band analysis")
        assertTrue(thin.filter { $0 > 0.3 }.count < 20, "A pure tone lights only a few of the 76 thin bands")
        // 0 dB is a full-scale tone and the display spans 60 dB: this half-scale one (-6 dB) stops at 0.9, short of the top
        assertTrue(abs((thin.max() ?? 0) - 0.9) < 0.04, "A -6 dB tone reaches 90% of the height (got \(thin.max() ?? 0))")

        // The tap hears the signal after the volume control: at 10% volume, gain 10 gives the same picture as at full volume
        let quiet = AVAudioPCMBuffer(pcmFormat: fmt, frameCapacity: 1024)!
        quiet.frameLength = 1024
        for c in 0..<2 { for i in 0..<1024 { quiet.floatChannelData![c][i] = 0.1 * tone.floatChannelData![c][i] } }
        var quietBands = thin, quietWave = wave
        analyzer.analyze(buffer: quiet, gain: 10, spectrum: &quietBands, waveform: &quietWave)
        assertTrue(zip(wave, quietWave).allSatisfy { abs($0 - $1) < 0.001 }, "Oscilloscope doesn't follow the volume")
        assertTrue(zip(thin, quietBands).allSatisfy { abs($0 - $1) < 0.01 }, "Spectrum doesn't follow the volume")
        assertEqual(VisualizerOptions().scopeStyle, .line, "Oscilloscope draws lines by default, as in Winamp")
    }

    testGroup("Visualizer Studio works whatever the main visualizer shows") {
        // MilkDrop and GOOM get the samples with the volume control undone, like the spectrum and the oscilloscope
        let pcmFormat = AVAudioFormat(standardFormatWithSampleRate: 44100, channels: 2)!
        let pcm = AVAudioPCMBuffer(pcmFormat: pcmFormat, frameCapacity: 16)!
        pcm.frameLength = 16
        for c in 0..<2 { for i in 0..<16 { pcm.floatChannelData![c][i] = 0.1 } }
        VisualizerPCMFeed.setActive(true)
        VisualizerPCMFeed.add(pcm, gain: 4)
        var fed: [Float] = []
        VisualizerPCMFeed.consume { samples, count in fed = Array(UnsafeBufferPointer(start: samples, count: count * 2)) }
        VisualizerPCMFeed.setActive(false)
        assertTrue(fed.count == 32 && fed.allSatisfy { abs($0 - 0.4) < 0.0001 }, "PCM for MilkDrop / GOOM is scaled back to full volume")
        // Its window is a plain rectangle like the Library's: no main-window shape stretched over it
        let studioWindow = RetroVisualizerWindow()
        studioWindow.setFrame(NSRect(x: 0, y: 0, width: 400, height: 300), display: false)
        assertTrue(studioWindow.frameView.layer?.mask == nil, "The Studio frame has no skin region mask")
        // Open at quit: open again at the next start, where it was left
        let coordinator = PlayerCoordinator.shared
        let userState = PersistenceManager.shared.state
        defer { PersistenceManager.shared.state = userState }
        coordinator.startVisualizerStudio()
        let place = NSRect(x: 120, y: 140, width: 640, height: 400)
        coordinator.visualizerStudioWindow?.setFrame(place, display: false)
        coordinator.saveWindowLayout()
        assertTrue(PersistenceManager.shared.state.isStudioVisible, "An open Studio is saved as open")
        coordinator.visualizerStudioWindow?.orderOut(nil)
        coordinator.visualizerStudioWindow = nil // as at the next start
        coordinator.startVisualizerStudio()
        assertEqual(coordinator.visualizerStudioWindow?.frame, place, "and comes back where it was")
        coordinator.visualizerStudioWindow?.orderOut(nil)
        coordinator.saveWindowLayout()
        assertTrue(!PersistenceManager.shared.state.isStudioVisible, "A closed one stays closed")

        // One analysis frame: a loud low band and a sine-like waveform
        let frame = VisualizerFrameBuffer()
        let slot = frame.write { spectrum, waveform in
            for i in spectrum.indices { spectrum[i] = i < 8 ? 0.9 : 0.1 }
            for i in waveform.indices { waveform[i] = sin(Float(i) / 4) }
        }
        frame.publish(slot: slot)
        // The main window's visualizer in oscilloscope / off mode doesn't compute bars: the studio can't use it
        let main = VisualizerView(); main.mode = .off
        main.update(from: frame)
        assertTrue(main.spectrumAmplitudes.allSatisfy { $0 == 0 }, "Main visualizer off: no bars (why the studio needs its own feed)")
        // The studio's own feed (always spectrum) has both bars and waveform
        let feed = PlayerCoordinator.shared.studioFeed
        feed.update(from: frame)
        assertTrue(feed.spectrumAmplitudes.first ?? 0 > 0.5, "Studio spectrum from its own feed")
        assertTrue(feed.waveformPoints.contains { abs($0) > 0.5 }, "Studio waveform from its own feed")
        assertEqual(feed.mode, .spectrum, "Feed always analyses the spectrum")
        // Cost per drawn frame (35 a second by default)
        let start = CACurrentMediaTime()
        for _ in 0..<10_000 { feed.update(from: frame) }
        let perFrame = (CACurrentMediaTime() - start) / 10_000
        print(String(format: "  studio feed: %.1f µs per frame, %.3f%% of one core at 35 fps", perFrame * 1e6, perFrame * 35 * 100))
        assertTrue(perFrame < 0.0002, "Studio feed costs under 0.2 ms a frame")
    }

    testGroup("Main visualizer background: skin colours while playing, MAIN.BMP when stopped") {
        // SFCommandSkin.wsz draws a logo under the visualizer; Winamp covers it with VISCOLOR 0 and 1 during playback
        let vis = VisualizerView(frame: NSRect(x: 0, y: 0, width: 76, height: 16)) // a plain init() gives an empty frame
        func pixel(_ x: Int, _ y: Int) -> [Int] {
            let rep = vis.bitmapImageRepForCachingDisplay(in: vis.bounds)!
            vis.cacheDisplay(in: vis.bounds, to: rep)
            var p = [Int](repeating: 0, count: 4); let scale = rep.pixelsWide / Int(vis.bounds.width) // a Retina display renders 2 pixels per point
            rep.getPixel(&p, atX: x * scale, y: y * scale); return p
        }
        assertEqual(pixel(1, 0)[3], 0, "Stopped: transparent, the skin's picture shows")
        vis.update(from: VisualizerFrameBuffer()) // a frame of silence, as at the start of a track
        assertEqual(pixel(1, 0)[3], 255, "Playing: the background is filled even with no bars to draw")
        assertTrue(pixel(0, 1) != pixel(1, 1) && pixel(0, 0) == pixel(1, 0), "Dots on odd rows, every other column")

        // Oscilloscope as Winamp / Webamp draw it: silence on row 9 (off-centre) in VISCOLOR 18, full scale is 16 rows
        // either way, so a half-scale sample already reaches the top; colours go by the row
        // Five scope colours told apart by which channels are on: exact values don't survive the offscreen rendering
        let skin = SkinManager.shared.currentSkin!, skinColors = skin.visualizerColors.colors
        defer { skin.visualizerColors.colors = skinColors }
        let channels = [[1, 1, 1], [1, 0, 0], [0, 1, 0], [0, 0, 1], [1, 1, 0]] // VISCOLOR 18...22
        for (i, c) in channels.enumerated() {
            skin.visualizerColors.colors[18 + i] = NSColor(srgbRed: CGFloat(c[0]), green: CGFloat(c[1]), blue: CGFloat(c[2]), alpha: 1)
        }
        func scopeColor(_ x: Int, _ y: Int) -> Int { 18 + (channels.firstIndex(of: pixel(x, y).prefix(3).map { $0 > 128 ? 1 : 0 }) ?? -18) }
        func lit(_ x: Int) -> [Int] { (0..<Int(vis.bounds.height)).filter { (pixel(x, $0).prefix(3).max() ?? 0) > 128 } } // brighter than the background and its dots
        vis.mode = .oscilloscope
        vis.waveformPoints = (0..<76).map { $0 < 38 ? 0 : -0.5 }
        assertTrue(lit(5) == [9] && scopeColor(5, 9) == 18, "Silence: row 9, VISCOLOR 18 (\(lit(5)), \(scopeColor(5, 9)))")
        assertTrue(lit(60) == [2] && scopeColor(60, 2) == 21, "A half-scale sample is at the top already, VISCOLOR 21 (\(lit(60)), \(scopeColor(60, 2)))")
        vis.waveformPoints = (0..<76).map { Float($0) / 76 * 0.3 } // a gentle slope down
        assertTrue((1..<76).allSatisfy { lit($0).count == 1 }, "One pixel per column on a gentle slope down")
        vis.waveformPoints = Array(repeating: 1, count: 76)
        assertEqual(lit(5), [15], "The loudest sample stays on the last row, not below the display")
        vis.waveformPoints = (0..<76).map { $0 < 38 ? 0 : 0.25 } // a step of 4 rows down
        assertEqual(lit(38), [10, 11, 12, 13], "A step down is joined without the previous point's row")

        // Windowshade strip: one point per column (the first 38), the picture squeezed into 5 rows around row 2
        vis.frame.size = NSSize(width: 38, height: 5)
        vis.waveformPoints = (0..<76).map { $0 < 19 ? 0 : $0 < 38 ? 0.4 : -1 }
        assertEqual([lit(5), lit(30), lit(37)], [[2], [4], [4]], "Silence on row 2, a 40% sample on the bottom row; point 38 and later are not shown")
        vis.frame.size = NSSize(width: 76, height: 16)
        vis.mode = .spectrum

        // Windowshade strip (38x5): the same 3 px bars as the main display, as many as fit, not 19 one-pixel ones
        vis.spectrumAmplitudes = Array(repeating: 1, count: 19)
        vis.frame.size = NSSize(width: 38, height: 5)
        let barColour = pixel(0, 4)
        assertTrue(barColour == pixel(2, 4) && barColour != pixel(3, 4) && barColour == pixel(4, 4), "Bars are 3 px wide with a 1 px gap")
        assertTrue(barColour == pixel(36, 4) && barColour == pixel(37, 4), "The 10th bar is cut by the edge")
        vis.frame.size = NSSize(width: 76, height: 16)

        vis.clear()
        assertEqual(pixel(1, 0)[3], 0, "Stopped again: transparent")
        vis.mode = .off
        vis.update(from: VisualizerFrameBuffer())
        assertEqual(pixel(1, 0)[3], 0, "Visualizer off: nothing is painted")
    }

    testGroup("Visualization refresh rate") {
        // Analysis frames every 1/43 s for 10 s, drawn at the chosen rate on average
        for fps in [35.0, 20.0, 10.0] {
            var throttle = VisualizerThrottle()
            var drawn = 0
            var frames: Float = 0
            for i in 0..<430 {
                let (draw, n) = throttle.shouldDraw(at: Double(i) / 43, fps: fps)
                if draw { drawn += 1; frames += n }
            }
            assertTrue(abs(Double(drawn) / 10 - fps) <= 1.5, "\(Int(fps)) fps chosen, \(Double(drawn) / 10) drawn")
            assertTrue(abs(frames - 430) < 20, "Falloff still covers every analysis frame (\(frames))")
        }
        var full = VisualizerThrottle()
        assertTrue((0..<43).allSatisfy { full.shouldDraw(at: Double($0) / 43, fps: 43).draw }, "At the analysis rate every frame draws")
        assertEqual(AppState().visualizerFPS, 35, "2.95 default")
    }
}
