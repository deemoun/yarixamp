import SwiftUI
import CGoom
import AppKit

extension PreferencesView {
    // MARK: - Plug-ins (docs/UI-screens/pref-plugins*.png). YarixAmp's plug-ins are built in.
    var pluginsSection: some View {
        Win32GroupBox("Plug-in settings") {
            VStack(alignment: .leading, spacing: 4) {
                Win32Checkbox("Auto execute visualization plug-in on play", isOn: setting(\.autoStartVisPlugin))
                note("YarixAmp's plug-ins are built in: decoders (Input), audio output, the visualizer studio, effects (DSP) and global hotkeys. Each has its page below.")
            }
        }
    }
    
    private static let inputPlugins: [(name: String, formats: String)] = [
        ("YarixAmp MPEG Audio Decoder \(AppConstants.App.version) [in_mp3]", "MP3, MP2, MP1, AAC; SHOUTcast / Icecast streams"),
        ("YarixAmp Lossless Decoder \(AppConstants.App.version) [in_flac]", "FLAC, ALAC, WAV, AIFF, AU, SND"),
        ("YarixAmp Ogg Decoder \(AppConstants.App.version) [in_vorbis]", "Ogg Vorbis, Opus" + (PluginManager.needsFFmpegForOgg("ogg") ? " — needs the FFmpeg plug-in on this macOS" : "")),
        ("YarixAmp CUE Sheet Reader \(AppConstants.App.version) [in_cue]", "CUE: one album file split into tracks"),
        ("YarixAmp MIDI Player \(AppConstants.App.version) [in_midi]", "MID, MIDI, RMI, KAR — played with the macOS General MIDI synth"),
    ]

    var inputSection: some View {
        // Built-in decoders, then installed plug-ins (Plug-ins folder)
        let plugins = PluginManager.converters.map { converter in
            (name: converter.title,
             formats: converter.extensions.sorted().map { $0.uppercased() }.joined(separator: ", ") + " (converted once for playback)"
                + ((try? String(contentsOf: converter.bundle.appendingPathComponent("Contents/Resources/SOURCE.txt"), encoding: .utf8))
                    .flatMap { $0.split(separator: "\n").first }.map { "\n\n" + $0 } ?? ""))
        }
        let all = PreferencesView.inputPlugins + plugins
        let selected = all[min(selectedInput, all.count - 1)]
        return Win32GroupBox("Input plug-ins") {
            VStack(alignment: .leading, spacing: 4) {
                PluginListBox(rows: all.map(\.name), selection: $selectedInput, height: nil)
                if plugins.isEmpty { note("MKV, WebM, AVI, WMV, WMA, APE, WavPack and more: the FFmpeg plug-in. MOD, XM, S3M, IT: the Module plug-in. NSF, SPC, GBS, VGM: the Chiptune plug-in.") }
                pluginButtons {
                    Win32Button("Configure") {}.disabled(true) // YarixAmp's decoders have nothing to set
                    Win32Button("About") { showAbout(selected.name, "Formats: " + selected.formats) }
                }
            }
            .frame(height: Self.fullPageHeight)
        }
    }

    /// The row under a plug-in list, as in 2.95: its buttons on the left, Get plug-ins on the right
    func pluginButtons<Buttons: View>(@ViewBuilder _ buttons: () -> Buttons) -> some View {
        HStack(spacing: 6) {
            buttons()
            Spacer()
            Button("Get plug-ins") { NSWorkspace.shared.open(AppConstants.App.pluginsPage) }
                .buttonStyle(.link).font(.system(size: 11))
        }
    }

    /// What a plug-in's Configure window shows: the settings group of that plug-in
    enum PluginConfig { case coreAudio, diskWriter, studio, goom, avs, dsp, hotkeys, albumArt, general(String) }

    func showConfigure(_ config: PluginConfig, title: String) { Self.showConfigure(config, title: title, viewModel: viewModel) }

    static func showConfigure(_ config: PluginConfig, title: String, viewModel: PreferencesViewModel) {
        guard let prefs = PreferencesWindow.sharedController?.window as? PreferencesWindow else { return }
        prefs.showPluginDialog(title: title, PreferencesView(viewModel: viewModel, configuring: config) { [weak prefs] in prefs?.closePluginDialog() })
    }

    static var visPlugins: [String] {
        ["YarixAmp Retro Visualizer Studio \(AppConstants.App.version) [vis_studio]", "What A Goom! v1.99.4", "\(AVSView.productName) [vis_avs]"]
    }

    /// The selected visualization plug-in's Configure window (also the main menu's Configure plug-in)
    static func configureVisPlugin(viewModel: PreferencesViewModel) {
        let state = PersistenceManager.shared.state
        let current = state.avsPluginSelected ? 2 : state.goomPluginSelected ? 1 : 0
        let titles = ["Visualizer Studio Configuration", "What A Goom! Configuration", "AVS Configuration"]
        showConfigure([.studio, .goom, .avs][current], title: titles[current], viewModel: viewModel)
    }

    func showAbout(_ name: String, _ text: String) {
        guard let prefs = PreferencesWindow.sharedController?.window as? PreferencesWindow else { return }
        prefs.showPluginDialog(title: "About", PluginAboutView(name: name, text: text) { [weak prefs] in prefs?.closePluginDialog() })
    }

    /// A Configure window: the plug-in's settings, then Close (they apply at once, as before)
    func configureBody(_ config: PluginConfig) -> some View {
        VStack(alignment: .leading, spacing: 6) {
            switch config {
            case .coreAudio: outputConfigTabs
            case .diskWriter: diskWriterSection
            case .studio: milkdropSection
            case .goom: goomSection
            case .avs:
                avsSection
                Win32Button("AVS Editor...", width: 100) { PlayerCoordinator.shared.handleConfigureVisPlugin() }
            case .dsp: dspSection
            case .hotkeys: hotkeysSection
            case .albumArt: albumArtSection
            case .general(let id): generalPluginSection(id)
            }
            HStack {
                if case .coreAudio = config { outputConfigFooter }
                Spacer()
                Win32Button("Close", isDefault: true) { onClose?() }
            }
        }
        .padding(10)
        .frame(width: 400)
        .background(Win32Colors.dialogBg)
    }

    var outputPluginSection: some View {
        let state = PersistenceManager.shared.state
        let rows = ["YarixAmp Core Audio output \(AppConstants.App.version) [out_coreaudio]", "YarixAmp Disk Writer \(AppConstants.App.version) [out_disk]"]
        let current = state.diskWriterEnabled ? 1 : 0
        return Win32GroupBox("Output plug-ins (current plug-in is selected)") {
            VStack(alignment: .leading, spacing: 4) {
                PluginListBox(rows: rows,
                              selection: Binding(
                                get: { current },
                                set: { index in
                                    viewModel.objectWillChange.send()
                                    PersistenceManager.shared.state.diskWriterEnabled = index == 1
                                    PersistenceManager.shared.scheduleSave()
                                }), height: nil)
                pluginButtons {
                    Win32Button("Configure") {
                        showConfigure(current == 1 ? .diskWriter : .coreAudio,
                                      title: current == 1 ? "Disk Writer Configuration" : "Core Audio output settings")
                    }
                    Win32Button("About") {
                        showAbout(rows[current], current == 1
                            ? "Play writes the playlist, from the selected track to the end, into audio files (WAV, AIFF, FLAC, ALAC, AAC; Ogg Vorbis and MP3 with the FFmpeg plug-in) instead of playing it."
                            : "Sound through Core Audio: the device chosen in Configure, or the one macOS uses.")
                    }
                }
            }
            .frame(height: Self.fullPageHeight)
        }
    }

    private var diskWriterSection: some View {
        let state = PersistenceManager.shared.state
        return Win32GroupBox("Disk Writer") {
            VStack(alignment: .leading, spacing: 5) {
                note("Play writes the playlist, from the selected track to the end, into audio files instead of playing it. Stop cancels.")
                HStack(spacing: 6) {
                    Text("Folder:").font(.system(size: 11)).foregroundColor(Win32Colors.text)
                    Text(state.diskWriterFolder.path)
                        .font(.system(size: 11))
                        .foregroundColor(Win32Colors.text)
                        .lineLimit(1)
                        .truncationMode(.middle)
                        .padding(.horizontal, 4)
                        .frame(maxWidth: .infinity, minHeight: 20, alignment: .leading)
                        .background(Color.white)
                        .win32Sunken()
                    Win32Button("Browse...", width: 76) { chooseDiskWriterFolder() }
                }
                HStack(spacing: 6) {
                    Text("Format:").font(.system(size: 11)).foregroundColor(Win32Colors.text)
                    Win32ComboBox(selection: Binding(
                        get: { PersistenceManager.shared.state.diskWriterFormat },
                        set: { format in
                            viewModel.objectWillChange.send()
                            PersistenceManager.shared.state.diskWriterFormat = format
                            PersistenceManager.shared.scheduleSave()
                        }), options: DiskWriterFormat.available.map { (value: $0, title: $0.title) }, width: 190)
                    Spacer()
                }
            }
        }
    }

    private func chooseDiskWriterFolder() {
        let panel = NSOpenPanel()
        panel.canChooseFiles = false
        panel.canChooseDirectories = true
        panel.canCreateDirectories = true
        panel.directoryURL = PersistenceManager.shared.state.diskWriterFolder
        if panel.runModal() == .OK, let url = panel.url {
            viewModel.objectWillChange.send()
            PersistenceManager.shared.state.diskWriterFolder = url
            PersistenceManager.shared.scheduleSave()
        }
    }
    
    var visPluginSection: some View {
        let goom = setting(\.goomPluginSelected)
        let avs = setting(\.avsPluginSelected)
        let rows = Self.visPlugins
        let current = avs.wrappedValue ? 2 : goom.wrappedValue ? 1 : 0
        return Win32GroupBox("Visualization plug-ins") {
            VStack(alignment: .leading, spacing: 4) {
                PluginListBox(rows: rows, selection: Binding(get: { current }, set: { goom.wrappedValue = $0 == 1; avs.wrappedValue = $0 == 2 }), height: nil)
                pluginButtons {
                    Win32Button("Start") { PlayerCoordinator.shared.startVisualizerStudio() }
                    Win32Button("Stop") {
                        if PlayerCoordinator.shared.visualizerStudioWindow?.isVisible == true { PlayerCoordinator.shared.toggleVisualizerStudio() }
                    }
                    Win32Button("Configure") { Self.configureVisPlugin(viewModel: viewModel) }
                }
            }
            .frame(height: Self.fullPageHeight)
        }
    }

    /// Modern, so it sits in its own group at the bottom of the page (not in Winamp 2.95)
    private var milkdropSection: some View {
        Win32GroupBox("Milkdrop (modern)") {
            VStack(alignment: .leading, spacing: 5) {
                Text("In every Studio mode: right-click for presets, , / . previous / next preset, Space the next mode, F or ⌥Return full screen, Esc close. MilkDrop lists its presets by folder, with Find Preset. Get presets: projectM's Cream of the Crop (9,795 presets); open it with YarixAmp to install.")
                    .font(.system(size: 11)).foregroundColor(Win32Colors.text)
                    .fixedSize(horizontal: false, vertical: true)
                HStack(spacing: 6) {
                    Win32Button("Open presets folder", width: 140) {
                        MilkdropView.openPresetsFolder()
                    }
                    // Not bundled (131 MB): projectM's default pack as a plug-in, opened with YarixAmp to install
                    Win32Button("Get presets", width: 90) { NSWorkspace.shared.open(AppConstants.App.pluginsPage) }
                    Spacer()
                }
                Win32Checkbox("Random order", isOn: setting(\.milkdropShuffle))
                Win32Checkbox("Sharp Retina rendering (slower; applies when Milkdrop is selected again)", isOn: setting(\.milkdropRetina))
                HStack(spacing: 6) {
                    Text("Next preset after:").font(.system(size: 11)).foregroundColor(Win32Colors.text)
                    Win32ComboBox(selection: setting(\.milkdropSeconds),
                                  options: [15, 30, 60, 120, 300].map { (value: $0, title: "\($0) seconds") }, width: 120)
                    Spacer()
                }
            }
        }
    }

    /// AVS 2.6.1 Settings ▸ Presets/Hotkeys, and the presets folder (Winamp's Plugins\avs)
    private var avsSection: some View {
        Win32GroupBox("Advanced Visualization Studio") {
            VStack(alignment: .leading, spacing: 4) {
                HStack(spacing: 6) {
                    Win32Checkbox("Randomly switch presets every", isOn: setting(\.avsRandomSwitch))
                    Win32NumberField(value: setting(\.avsRandomSeconds), range: AppState.avsRandomSecondsRange)
                    Text("seconds").font(.system(size: 11)).foregroundColor(Win32Colors.text)
                    Spacer()
                }
                HStack(spacing: 6) {
                    Win32Button("Presets folder", width: 100) {
                        AVSPresets.prepareFolder()
                        NSWorkspace.shared.open(AVSPresets.folder)
                    }
                    Win32Button("Import presets...", width: 110) { AVSPresets.importWithPanel() }
                    // The Winamp 2.95 pack (112 presets, newpicks) is a separate download, as the FFmpeg plug-in
                    Win32Button("Get presets", width: 90) { NSWorkspace.shared.open(AppConstants.App.pluginsPage) }
                    Spacer()
                }
                note("Right-click the AVS window for presets. U / Y or . / ,: next / previous, R: random switching, T: preset name, F1-F12 and 0-9: load a hotkey preset (with ⌃ save it). Get presets: the Winamp 2.95 pack (112 presets); open it with YarixAmp to install. Import copies .avs files or folders, e.g. Winamp's Plugins\\avs.")
            }
        }
    }

    private var goomSection: some View {
        Win32GroupBox("What A Goom!") {
            VStack(alignment: .leading, spacing: 4) {
                goomResolution("Width", setting(\.goomOptions.width), range: GoomOptions.widths)
                goomResolution("Height", setting(\.goomOptions.height), range: GoomOptions.heights)
                Win32Checkbox("CinemaScope", isOn: setting(\.goomOptions.cinemascope))
                HStack {
                    Text("Frame rate limit").font(.system(size: 11)).foregroundColor(Win32Colors.text)
                    Win32ComboBox(selection: setting(\.goomOptions.frameRate) { _ in
                        PlayerCoordinator.shared.visualizerStudioWindow?.studioView.updateAnimation()
                    }, options: GoomOptions.frameRates.map { (value: $0, title: $0 == 0 ? "None" : "\($0) FPS") }, width: 85)
                    Spacer()
                    Win32Button("About", width: 70) {
                        if let credits = macamp_goom_credits() {
                            Win32Dialog.inform(title: "What A Goom!", message: String(cString: credits))
                        }
                    }
                }
                note("Right-click ▸ Presets or F1–F8 picks an effect. M toggles the cube, keypad + / − moves the camera.")
            }
        }
    }

    private func goomResolution(_ title: String, _ value: Binding<Int>, range: ClosedRange<Int>) -> some View {
        HStack {
            Text(title).frame(width: 38, alignment: .leading)
            Win32Slider(value: Binding(get: { Double(value.wrappedValue) }, set: { value.wrappedValue = Int($0) }),
                        in: Double(range.lowerBound)...Double(range.upperBound), step: 1)
                .accessibilityLabel(title)
                .accessibilityValue("\(value.wrappedValue) pixels")
            Text("\(value.wrappedValue) px").monospacedDigit().frame(width: 42, alignment: .trailing)
        }
        .font(.system(size: 11))
        .foregroundColor(Win32Colors.text)
    }
    
    /// As in 2.95 one DSP/Effect plug-in is active: (none), the built-in effects or an installed `dsp` plug-in
    var dspPluginSection: some View {
        let host = PlayerCoordinator.shared.generalPlugins
        let installed = PluginManager.general.filter { $0.kind == .dsp }
        let rows = ["(none)", "YarixAmp DSP Effects \(AppConstants.App.version) [dsp_effects]"] + installed.map(\.title)
        let active = installed.firstIndex(where: host.isEnabled).map { $0 + 2 } ?? (viewModel.isDspEnabled ? 1 : 0)
        let plugin = active >= 2 ? installed[active - 2] : nil
        return Win32GroupBox("DSP/Effect plug-in") {
            VStack(alignment: .leading, spacing: 4) {
                PluginListBox(rows: rows, selection: Binding(get: { active }, set: { index in
                    viewModel.objectWillChange.send()
                    // Off first, so the new one doesn't find the sound taken
                    installed.enumerated().filter { $0.offset + 2 != index }.forEach { host.setEnabled($0.element, false) }
                    viewModel.isDspEnabled = index == 1
                    if index >= 2 { host.setEnabled(installed[index - 2], true) }
                }), height: nil)
                pluginButtons {
                    Win32Button("Configure") {
                        if let plugin {
                            if !host.showSkinWindow(plugin, above: PreferencesWindow.sharedController?.window) { showConfigure(.general(plugin.id), title: "\(plugin.title) Configuration") }
                        }
                        else { showConfigure(.dsp, title: "DSP Effects Configuration") }
                    }
                    .disabled(active == 0)
                }
            }
            .frame(height: Self.fullPageHeight)
        }
    }

    // MARK: - Section: DSP Effects
    private var dspSection: some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack {
                Spacer()
                Win32Button("Reset effects", width: 110, height: 21) { viewModel.resetDSP() }
            }
            
            Win32GroupBox("Pitch & Speed") {
                VStack(alignment: .leading, spacing: 6) {
                    // Pitch Shift
                    VStack(alignment: .leading, spacing: 3) {
                        HStack {
                            Text("Pitch Shift:")
                                .font(.system(size: 11))
                                .foregroundColor(Win32Colors.text)
                            Spacer()
                            let semi = Int(round(viewModel.dspPitchSemitones))
                            Text(semi == 0 ? "Normal (0 semitones)" : (semi > 0 ? "+\(semi) semitones" : "\(semi) semitones"))
                                .font(.system(size: 11, weight: .bold, design: .monospaced))
                                .foregroundColor(Win32Colors.text)
                        }
                        
                        Win32Slider(value: $viewModel.dspPitchSemitones, in: -12.0...12.0, step: 1.0)
                    }
                    
                    // Tempo / Playback Rate
                    VStack(alignment: .leading, spacing: 3) {
                        HStack {
                            Text("Speed:")
                                .font(.system(size: 11))
                                .foregroundColor(Win32Colors.text)
                            Spacer()
                            Text(String(format: "%.2fx", viewModel.dspPlaybackRate))
                                .font(.system(size: 11, weight: .bold, design: .monospaced))
                                .foregroundColor(Win32Colors.text)
                        }
                        
                        Win32Slider(value: $viewModel.dspPlaybackRate, in: 0.5...2.0, step: 0.05)
                    }
                }
            }
            
            Win32GroupBox("Reverb") {
                VStack(alignment: .leading, spacing: 6) {
                    // Reverb Mix
                    VStack(alignment: .leading, spacing: 3) {
                        HStack {
                            Text("Reverb amount:")
                                .font(.system(size: 11))
                                .foregroundColor(Win32Colors.text)
                            Spacer()
                            Text("\(Int(viewModel.dspReverbMix))%")
                                .font(.system(size: 11, weight: .bold, design: .monospaced))
                                .foregroundColor(Win32Colors.text)
                        }
                        
                        Win32Slider(value: $viewModel.dspReverbMix, in: 0.0...100.0, step: 1.0)
                    }
                    
                    // Reverb Presets
                    Text("Acoustic Preset:")
                        .font(.system(size: 11))
                        .foregroundColor(Win32Colors.text)
                    
                    let reverbPresets = [
                        "Small Room",
                        "Medium Room",
                        "Large Room",
                        "Medium Hall",
                        "Large Hall",
                        "Plate Reverb",
                        "Cathedral"
                    ]
                    
                    VStack(alignment: .leading, spacing: 4) {
                        ForEach(0..<reverbPresets.count, id: \.self) { idx in
                            Win32RadioButton(reverbPresets[idx], isSelected: viewModel.dspReverbPreset == idx) {
                                viewModel.dspReverbPreset = idx
                            }
                        }
                    }
                }
            }
        }
    }
}

/// White Win32 list box for the Plug-ins pages: one selectable row per built-in module.
struct PluginListBox: View {
    let rows: [String]
    @Binding var selection: Int
    /// The box's own height (a frame from outside would squeeze it and let the rows spill over the group title);
    /// nil: what a fixed-height page leaves it
    var height: CGFloat? = 120

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 0) {
                ForEach(rows.indices, id: \.self) { index in
                    let isOn = index == selection
                    // A button, as the tree's rows: a tap gesture lost the first click while Preferences wasn't the
                    // active window (after a click on the player or a closed About / Configure)
                    Button { selection = index } label: {
                        Text(rows[index])
                            .font(.system(size: 11))
                            .lineLimit(1)
                            .foregroundColor(isOn ? .white : Win32Colors.text)
                            .padding(.horizontal, 4)
                            .frame(maxWidth: .infinity, minHeight: 15, alignment: .leading)
                            .background(isOn ? Win32Colors.selectionHighlight : Color.clear)
                            .contentShape(Rectangle())
                    }
                    .buttonStyle(.plain)
                }
            }
            .padding(2)
            .overlayScrollers()
        }
        .frame(height: height)
        .frame(maxHeight: height == nil ? .infinity : nil)
        .background(Color.white)
        .win32Sunken()
    }
}

/// A plug-in's About: the text, OK below, on the dialog grey. One size for every plug-in.
private struct PluginAboutView: View {
    let name: String
    let text: String
    let close: () -> Void

    var body: some View {
        VStack(spacing: 0) {
            VStack(alignment: .leading, spacing: 6) {
                Text(name)
                Text(text).fixedSize(horizontal: false, vertical: true)
            }
            .font(.system(size: 11))
            .foregroundColor(Win32Colors.text)
            .padding(16)
            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
            HStack {
                Spacer()
                Win32Button("OK", isDefault: true, action: close)
            }
            .padding(10)
        }
        .frame(width: 360, height: 200)
        .background(Win32Colors.dialogBg)
    }
}
