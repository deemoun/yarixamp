import SwiftUI
import AppKit

extension PreferencesView {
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
}
