import SwiftUI
import AppKit

extension PreferencesView {
    // MARK: - Options ▸ Display (docs/UI-screens/pref-options-display.png)
    private static let displayLeftColumnWidth: CGFloat = 200

    var displaySection: some View {
        VStack(alignment: .leading, spacing: 6) {
            Win32GroupBox("Display options") {
                VStack(alignment: .leading, spacing: 4) {
                    Win32Checkbox("Always show Clutterbar", isOn: setting(\.alwaysShowClutterbar) { _ in
                        PlayerCoordinator.shared.mainView?.updateClutterbar()
                    })
                    Win32Checkbox("Display tooltips in YarixAmp's main window", isOn: setting(\.mainWindowTooltips) { _ in
                        PlayerCoordinator.shared.applyMainWindowTooltips()
                    })
                    Win32Checkbox("Use Winamp-styled (skinned) cursors", isOn: setting(\.useSkinnedCursors) { _ in
                        PlayerCoordinator.shared.refreshAllViews()
                    })
                    Win32Checkbox("Dim titlebars when inactive", isOn: setting(\.dimTitlebars) { _ in
                        PlayerCoordinator.shared.refreshAllViews()
                    })
                    HStack(spacing: 6) {
                        Win32Checkbox("Snap Winamp windows at", isOn: .init(
                            get: { viewModel.windowSnapDistance > 0 },
                            set: { viewModel.windowSnapDistance = $0 ? 10 : 0 }
                        ))
                        .fixedSize() // inline "at [10] pixels", as in 2.95
                        Win32NumberField(value: $viewModel.windowSnapDistance, range: AppState.snapDistanceRange, width: 28)
                        Text("pixels").font(.system(size: 11)).foregroundColor(Win32Colors.text)
                        Spacer()
                    }
                    Win32Checkbox("Use bitmap font for main title display", isOn: .init(
                        get: { viewModel.marqueeFontMode == .bitmap },
                        set: { viewModel.marqueeFontMode = $0 ? .bitmap : .desktop }
                    ))
                    Win32Checkbox("Show numbers in Playlist", isOn: $viewModel.showNumbersInPlaylist)
                    HStack(spacing: 6) {
                        Text("Playlist font size").font(.system(size: 11)).foregroundColor(Win32Colors.text)
                        Win32NumberField(value: setting(\.playlistFontSize) { _ in
                            PlayerCoordinator.shared.plView?.needsDisplay = true
                            if PersistenceManager.shared.state.libraryUsesPlaylistFontSize {
                                NotificationCenter.default.post(name: AppConstants.Library.fontSizeDidChange, object: nil)
                            }
                        }, range: AppState.fontSizeRange, width: 28)
                    }
                }
            }
            
            Win32GroupBox("Show YarixAmp in:") {
                VStack(alignment: .leading, spacing: 4) {
                    // (Dock, menu bar), 2.95's Taskbar only / System tray only / Taskbar and system tray / None
                    HStack(alignment: .top, spacing: 8) {
                        VStack(alignment: .leading, spacing: 4) {
                            showYarixAmpInRadio("Dock only", dock: true, menuBar: false)
                            showYarixAmpInRadio("Menu bar only", dock: false, menuBar: true)
                        }
                        .frame(width: Self.displayLeftColumnWidth, alignment: .leading)
                        VStack(alignment: .leading, spacing: 4) {
                            showYarixAmpInRadio("Dock and menu bar", dock: true, menuBar: true)
                            showYarixAmpInRadio("None", dock: false, menuBar: false)
                        }
                    }
                    note("Without Dock icon: no ⌘Tab or menu bar; right-click player for menu.")
                }
            }

            // YarixAmp additions (principle 5: a separate group below the classic options)
            Win32GroupBox("YarixAmp") {
                VStack(alignment: .leading, spacing: 4) {
                    let customTitleFont = viewModel.marqueeFontMode == .desktop
                    HStack(spacing: 6) {
                        Text("Song title font:")
                            .font(.system(size: 11))
                            .foregroundColor(customTitleFont ? Win32Colors.text : Win32Colors.textDisabled)
                        Win32ComboBox(selection: $viewModel.desktopFontFamily,
                                      options: availableFonts.map { (value: $0, title: $0) }, width: 140)
                        titleFontSizePicker
                    }
                    .disabled(!customTitleFont)
                    HStack(spacing: 12) {
                        Text("Interface scale:").font(.system(size: 11)).foregroundColor(Win32Colors.text).fixedSize()
                        ForEach(InterfaceScale.allCases, id: \.rawValue) { scale in
                            Win32RadioButton("\(scale.rawValue)%", isSelected: viewModel.interfaceScale == scale) { viewModel.interfaceScale = scale }
                                .fixedSize()
                        }
                        Spacer(minLength: 0)
                    }
                    note("Clocks and playlist totals come from the skin and scale with the player.")
                    Win32Checkbox("Mouse wheel follows macOS scroll direction", isOn: setting(\.wheelFollowsMacDirection))
                }
            }
        }
    }

    private func showYarixAmpInRadio(_ title: String, dock: Bool, menuBar: Bool) -> some View {
        Win32RadioButton(title, isSelected: PersistenceManager.shared.state.showDockIcon == dock && PersistenceManager.shared.state.showMenuBarIcon == menuBar) {
            setLibrary(\.showDockIcon, dock)
            setLibrary(\.showMenuBarIcon, menuBar)
            StatusBarManager.shared.setVisible(menuBar)
            StatusBarManager.shared.setDockIconVisible(dock)
        }
    }

    private var titleFontSizePicker: some View {
        let family = viewModel.desktopFontFamily
        let current = MarqueeView.fittedTitleFont(family: family, size: viewModel.desktopFontSize).pointSize
        let sizes = Set((6...14).map { MarqueeView.fittedTitleFont(family: family, size: CGFloat($0)).pointSize })
        return Win32ComboBox(selection: Binding(get: { current }, set: { viewModel.desktopFontSize = $0 }),
                             options: sizes.union([current]).sorted().map { (value: $0, title: "\($0.formatted()) pt") },
                             width: 64)
    }
    
    // MARK: - Section: Visualization
    var visualizationSection: some View {
        VStack(alignment: .leading, spacing: 6) {
            Win32GroupBox("Visualization Mode") {
                VStack(alignment: .leading, spacing: 4) {
                    Win32RadioButton("Spectrum analyzer", isSelected: viewModel.visualizerMode == .spectrum) {
                        viewModel.visualizerMode = .spectrum
                    }
                    
                    Win32RadioButton("Oscilloscope", isSelected: viewModel.visualizerMode == .oscilloscope) {
                        viewModel.visualizerMode = .oscilloscope
                    }
                    
                    Win32RadioButton("Off", isSelected: viewModel.visualizerMode == .off) {
                        viewModel.visualizerMode = .off
                    }
                    HStack(spacing: 6) {
                        Text("Refresh rate:").font(.system(size: 11)).foregroundColor(Win32Colors.text)
                        Win32Slider(value: Binding(
                            get: { PersistenceManager.shared.state.visualizerFPS },
                            set: { value in
                                viewModel.objectWillChange.send()
                                PersistenceManager.shared.state.visualizerFPS = value
                                PersistenceManager.shared.scheduleSave()
                            }), in: 10...40, step: 5)
                            .frame(width: 140)
                        Text("\(Int(PersistenceManager.shared.state.visualizerFPS))fps")
                            .font(.system(size: 11)).foregroundColor(Win32Colors.text)
                    }
                }
            }
            
            Win32GroupBox("Analyzer Options") {
                VStack(alignment: .leading, spacing: 4) {
                    visOptionRow("Style:", Win32ComboBox(selection: $viewModel.visualizerOptions.analyzerStyle,
                                                         options: AnalyzerStyle.allCases.map { (value: $0, title: $0.title) }, width: 130))
                    visOptionRow("Bands:", Win32ComboBox(selection: $viewModel.visualizerOptions.bands,
                                                         options: AnalyzerBands.allCases.map { (value: $0, title: $0.title) }, width: 130))
                    visOptionRow("Bar falloff:", Win32ComboBox(selection: $viewModel.visualizerOptions.barFalloff,
                                                               options: VisualizerFalloff.allCases.map { (value: $0, title: $0.title) }, width: 130))
                    visOptionRow("Peak falloff:", Win32ComboBox(selection: $viewModel.visualizerOptions.peakFalloff,
                                                                options: VisualizerFalloff.allCases.map { (value: $0, title: $0.title) }, width: 130))
                    Win32Checkbox("Show peaks", isOn: $viewModel.visualizerShowPeaks)
                }
            }
            
            Win32GroupBox("Oscilloscope Options") {
                visOptionRow("Style:", Win32ComboBox(selection: $viewModel.visualizerOptions.scopeStyle,
                                                     options: ScopeStyle.allCases.map { (value: $0, title: $0.title) }, width: 130))
            }
            
            Text("Tip: right-click the visualizer in the main window for the same options.")
                .font(.system(size: 10))
                .foregroundColor(Win32Colors.secondaryText)
        }
    }
    
    private func visOptionRow<Control: View>(_ label: String, _ control: Control) -> some View {
        HStack(spacing: 8) {
            Text(label)
                .font(.system(size: 11))
                .foregroundColor(Win32Colors.text)
                .frame(width: 80, alignment: .trailing)
            control
            Spacer()
        }
    }
    
    // MARK: - Section: Global Hotkeys
    var hotkeysSection: some View {
        VStack(alignment: .leading, spacing: 6) {
            Win32GroupBox("Global Hotkeys") {
                VStack(alignment: .leading, spacing: 5) {
                    Win32Checkbox("Enable Global Hotkeys", isOn: $viewModel.isGlobalHotkeysEnabled)
                    
                    Text("Control playback from any application when YarixAmp is in background:")
                        .font(.system(size: 11))
                        .foregroundColor(Win32Colors.secondaryText)
                        .fixedSize(horizontal: false, vertical: true)
                    
                    VStack(alignment: .leading, spacing: 5) {
                        ForEach(hotkeysController.displayRows, id: \.action) { row in
                            hotkeyRow(row.action, row.shortcut)
                        }
                    }
                    .padding(6)
                    .background(Win32Colors.windowBg)
                    .modifier(Win32SunkenBorder())
                    
                    if viewModel.isGlobalHotkeysEnabled && !hotkeysController.unavailableHotkeys.isEmpty {
                        Text("Already used by another application: \(hotkeysController.unavailableHotkeys.joined(separator: ", "))")
                            .font(.system(size: 11))
                            .foregroundColor(.orange)
                    }
                }
            }
            
            Win32GroupBox("Media Keys") {
                Text("Hardware media keys (F7, F8, F9), AirPods and headphone controls work globally. No special permissions are required.")
                    .font(.system(size: 11))
                    .foregroundColor(Win32Colors.secondaryText)
                    .fixedSize(horizontal: false, vertical: true)
            }
        }
    }
    
    private func hotkeyRow(_ action: String, _ shortcut: String) -> some View {
        HStack {
            Text(action)
                .font(.system(size: 11))
                .foregroundColor(Win32Colors.text)
            Spacer()
            Text(shortcut)
                .font(.system(size: 12, weight: .medium)) // system font draws ⌃ ⌥ like the macOS menus
                .foregroundColor(Win32Colors.text)
        }
    }
    
    // MARK: - Options (docs/UI-screens/pref-options.png)
    var optionsSection: some View {
        VStack(alignment: .leading, spacing: 6) {
            Win32GroupBox("Options") {
                VStack(alignment: .leading, spacing: 4) {
                    Win32Checkbox("Convert %20 to space in titles", isOn: setting(\.convertPercent20) { _ in
                        PlayerCoordinator.shared.refreshAllViews()
                    })
                    Win32Checkbox("Convert underscore to space in titles", isOn: setting(\.convertUnderscore) { _ in
                        PlayerCoordinator.shared.refreshAllViews()
                    })
                    Win32Checkbox("Sort files on load", isOn: setting(\.sortFilesOnLoad))
                    Win32Checkbox("Single-click playlist buttons (old-school)", isOn: setting(\.playlistSingleClickButtons) { _ in
                        PlayerCoordinator.shared.plView?.applyMenuButtonMode()
                    })
                    Win32Checkbox("Equalizer doublesize linked", isOn: Binding(
                        get: { PersistenceManager.shared.state.eqDoubleSizeLinked },
                        set: { viewModel.objectWillChange.send(); PlayerCoordinator.shared.setEqDoubleSizeLinked($0) }))
                    Win32Checkbox("Manual playlist advance (i.e. no automatic)", isOn: Binding(
                        get: { viewModel.manualPlaylistAdvance },
                        set: { viewModel.manualPlaylistAdvance = $0 }
                    ))
                }
            }
            
            // YarixAmp additions
            Win32GroupBox("YarixAmp: playlists and equalizer") {
                VStack(alignment: .leading, spacing: 4) {
                    Win32Checkbox("Save playlists with paths relative to the playlist file", isOn: $viewModel.savePlaylistRelativePaths)
                    Win32Checkbox("Auto-load EQ preset by the track's genre", isOn: $viewModel.autoGenreEQ)
                }
            }
        }
    }
    
    // MARK: - Options ▸ Shuffle
    var shuffleSection: some View {
        Win32GroupBox("Shuffle options") {
            VStack(alignment: .leading, spacing: 5) {
                Win32GroupBox("Shuffle morph rate") {
                    VStack(alignment: .leading, spacing: 4) {
                        Win32Slider(value: Binding(
                            get: { PersistenceManager.shared.state.shuffleMorphRate },
                            set: { value in
                                viewModel.objectWillChange.send()
                                PersistenceManager.shared.state.shuffleMorphRate = value
                                PersistenceManager.shared.scheduleSave()
                            }
                        ), in: 0...1, step: 0.05)
                        HStack {
                            Text("Slow").font(.system(size: 11)).foregroundColor(Win32Colors.text)
                            Spacer()
                            Text("Fast").font(.system(size: 11)).foregroundColor(Win32Colors.text)
                        }
                        note("The shuffle morph rate controls how new songs are picked when in shuffle mode. In slow morph mode, a slight variation of the same playlist is played each time through, whereas on fast shuffle mode major changes happen each time through.\nThe default is very close to 'Fast'.")
                    }
                }
                Win32Checkbox("Play every track once before repeating", isOn: $viewModel.authenticShuffle)
            }
        }
    }
    
    // MARK: - Video (docs/UI-screens/pref-options-video.png)
    var videoSection: some View {
        Win32GroupBox("Video options") {
            VStack(alignment: .leading, spacing: 4) {
                Win32Checkbox("Maintain video aspect ratio", isOn: setting(\.videoKeepAspect) { _ in PlayerCoordinator.shared.video?.applyOptions() })
                Win32Checkbox("Auto open video window", isOn: setting(\.videoAutoOpen))
                Win32Checkbox("Auto resize video window to video dimensions", isOn: setting(\.videoAutoResize))
                Win32Checkbox("Auto close video window after playing", isOn: setting(\.videoAutoClose))
                Win32Checkbox("Remove fullscreen on stop", isOn: setting(\.videoRemoveFullscreenOnStop))
                Win32Checkbox("Disable screensaver when in fullscreen mode", isOn: setting(\.videoDisableScreensaver))
                Win32Checkbox("Stop playback on video window close", isOn: setting(\.videoStopOnClose))
                note("YarixAmp plays MP4, M4V and MOV with the decoders macOS has; the sound goes through the equalizer and visualization like any track.")
            }
        }
    }
}
