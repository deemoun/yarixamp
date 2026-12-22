import SwiftUI
import AppKit

/// Core Audio output ▸ Configure: the tabs of Winamp 2.95's DirectSound output v2.2.6
/// (docs/UI-screens/plugins/plugin-direct-sound-*.png). Buffering isn't there: Core Audio has no such buffer.
enum OutputConfigTab: String, CaseIterable {
    case device = "Device", fading = "Fading", other = "Other", status = "Status"
}

extension PreferencesView {
    static let outputPageHeight: CGFloat = 384

    var outputConfigTabs: some View {
        Win32TabView(tabs: OutputConfigTab.allCases, selectedTab: $outputTab) {
            VStack(alignment: .leading, spacing: 6) {
                switch outputTab {
                case .device: outputDeviceTab
                case .fading: outputFadingTab
                case .other: outputOtherTab
                case .status: outputStatusTab
                }
                if outputTab != .status { Spacer(minLength: 0) }
            }
            .padding(8)
        }
        .frame(height: Self.outputPageHeight)
    }

    /// Left of Close: the plug-in's version and Reset all, as in 2.2.6
    var outputConfigFooter: some View {
        HStack(spacing: 6) {
            label("v\(AppConstants.App.version)")
            Spacer()
            Win32Button("Reset all") {
                viewModel.objectWillChange.send()
                PersistenceManager.shared.state.output = OutputSettings()
                PersistenceManager.shared.scheduleSave()
                viewModel.crossfadeSeconds = 0
            }
        }
    }

    private func label(_ text: String) -> some View {
        Text(text).font(.system(size: 11)).foregroundColor(Win32Colors.text).fixedSize()
    }

    // MARK: Device

    private var outputDeviceTab: some View {
        VStack(alignment: .leading, spacing: 8) {
            HStack(spacing: 6) {
                Win32ComboBox(selection: Binding(get: { viewModel.selectedAudioOutputDeviceUID ?? "" },
                                                 set: { viewModel.selectOutputDevice(uid: $0.isEmpty ? nil : $0) }),
                              options: [("", "System default")] + viewModel.availableOutputDevices.map { ($0.uid, $0.displayName) })
                Win32Button("Refresh", width: 64) { viewModel.refreshOutputDevices() }
            }
            Win32GroupBox("Device info") {
                VStack(alignment: .leading, spacing: 2) {
                    if let device = AudioDeviceManager.shared.activeDevice {
                        label("Name: \(device.name)")
                        label("Connection: \(device.transportType.rawValue)")
                        label("Channels: \(device.channelCount)")
                        label("Sample rate: \(Int(device.sampleRate)) Hz")
                    } else {
                        label("No output device.")
                    }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            .fixedSize(horizontal: false, vertical: true)
            note("Note that info above is what macOS reports for the device YarixAmp plays through.")
            note("FAQ: \"System default\" is the output device chosen in macOS System Settings ▸ Sound; YarixAmp follows it when it changes.")
        }
    }

    // MARK: Fading

    private var outputFadingTab: some View {
        let output = PersistenceManager.shared.state.output
        let event = OutputSettings.FadeEvent(rawValue: fadeEvent) ?? .start
        return VStack(alignment: .leading, spacing: 5) {
            HStack(spacing: 4) {
                label("Default fade length:")
                Win32NumberField(value: setting(\.output.defaultFadeMs), range: AppConstants.Audio.fadeMsRange, width: 44)
                label("ms")
            }
            Win32Checkbox("Old-style fade on pause", isOn: setting(\.output.oldStylePauseFade))
            Win32Checkbox("Don't abort fadeout when YarixAmp is shutting down", isOn: setting(\.output.finishFadeOnQuit))
            PluginListBox(rows: OutputSettings.FadeEvent.allCases.map { "on \($0.title)" + (output[$0].enabled ? "" : " (disabled)") },
                          selection: $fadeEvent, height: 80)
            Win32GroupBox("Fade on \(event.title) settings") {
                VStack(alignment: .leading, spacing: 4) {
                    Win32Checkbox("Enabled", isOn: setting(\.output[event].enabled))
                    HStack(spacing: 4) {
                        Win32Checkbox("Use custom fade time:", isOn: setting(\.output[event].useCustomTime)).fixedSize()
                        Win32NumberField(value: setting(\.output[event].customMs), range: AppConstants.Audio.fadeMsRange, width: 44)
                            .disabled(!output[event].useCustomTime)
                        label("ms")
                        Spacer(minLength: 0)
                    }
                    .disabled(!output[event].enabled)
                }
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            .fixedSize(horizontal: false, vertical: true)
            note("FAQ: fades on end of song and on start turn gapless playback off.")
            // YarixAmp's own, at the bottom (Winamp crossfaded with a third-party output plug-in)
            Win32GroupBox("YarixAmp") {
                VStack(alignment: .leading, spacing: 2) {
                    HStack {
                        label("Crossfade between tracks:")
                        Spacer()
                        label(viewModel.crossfadeSeconds > 0 ? "\(Int(viewModel.crossfadeSeconds)) s" : "Off")
                    }
                    Win32Slider(value: $viewModel.crossfadeSeconds, in: AppConstants.Audio.crossfadeSecondsRange, step: 1)
                    note("Files only; not with Stop after current, Manual advance or inside a CUE album. Takes the place of the fade on end of song.")
                }
            }
            .fixedSize(horizontal: false, vertical: true)
        }
    }

    // MARK: Other

    private var outputOtherTab: some View {
        let cutoff = setting(\.output.silenceCutoffDb)
        return Win32GroupBox("Silence remover") {
            VStack(alignment: .leading, spacing: 4) {
                Win32Checkbox("Remove silence at the beginning / end of track", isOn: setting(\.output.removeSilence))
                label("Cutoff:")
                Win32Slider(value: cutoff, in: AppConstants.Audio.silenceCutoffDbRange, step: AppConstants.Audio.silenceCutoffDbStep)
                label(String(format: "%.1f dB", cutoff.wrappedValue)).frame(maxWidth: .infinity)
                note("Note: up to \(Int(AppConstants.Audio.silenceScanSeconds)) seconds of silence is removed at each end, from the next track that starts; the tracks of a CUE album and network files play whole. Turns gapless playback off.")
            }
        }
        .fixedSize(horizontal: false, vertical: true)
    }

    // MARK: Status

    private var outputStatusTab: some View {
        VStack(alignment: .leading, spacing: 6) {
            TimelineView(.periodic(from: .now, by: Double(max(AppConstants.Audio.statusRefreshMsRange.lowerBound, statusRefreshMs)) / 1000)) { _ in
                ScrollView {
                    Text(AudioEngine.shared.outputStatusText)
                        .font(.system(size: 11))
                        .foregroundColor(Win32Colors.text)
                        .frame(maxWidth: .infinity, alignment: .topLeading)
                        .padding(3)
                }
                .background(Color.white)
                .win32Sunken()
            }
            HStack(spacing: 4) {
                Win32Button("Copy") {
                    NSPasteboard.general.clearContents()
                    NSPasteboard.general.setString(AudioEngine.shared.outputStatusText, forType: .string)
                }
                Spacer()
                label("Refresh every")
                Win32NumberField(value: $statusRefreshMs, range: AppConstants.Audio.statusRefreshMsRange, width: 40)
                label("ms")
            }
        }
    }
}
