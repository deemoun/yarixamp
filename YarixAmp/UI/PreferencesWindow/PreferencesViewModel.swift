import SwiftUI
import AppKit

// MARK: - Preferences View Model
@MainActor
public class PreferencesViewModel: ObservableObject {
    @Published public var selectedTreeItem: PrefTreeItem = .setup
    
    // Window & Display State
    @Published var interfaceScale: InterfaceScale {
        didSet { PlayerCoordinator.shared.setInterfaceScale(interfaceScale) }
    }
    
    // Titles & Display State
    @Published public var marqueeFontMode: MarqueeFontMode {
        didSet {
            PersistenceManager.shared.state.marqueeFontMode = marqueeFontMode
            PersistenceManager.shared.saveSession()
            PlayerCoordinator.shared.mainView?.marquee.needsDisplay = true
            PlayerCoordinator.shared.mainView?.marquee.fontSettingsChanged()
        }
    }
    
    @Published public var desktopFontFamily: String {
        didSet {
            PersistenceManager.shared.state.desktopFontFamily = desktopFontFamily
            PersistenceManager.shared.saveSession()
            PlayerCoordinator.shared.mainView?.marquee.needsDisplay = true
            PlayerCoordinator.shared.mainView?.marquee.fontSettingsChanged()
        }
    }
    
    @Published public var desktopFontSize: Double {
        didSet {
            PersistenceManager.shared.state.desktopFontSize = desktopFontSize
            PersistenceManager.shared.saveSession()
            PlayerCoordinator.shared.mainView?.marquee.needsDisplay = true
            PlayerCoordinator.shared.mainView?.marquee.fontSettingsChanged()
        }
    }
    
    // Skins List
    @Published public var installedSkins: [URL] = []
    @Published public var selectedSkinURL: URL?
    
    // Playlist State
    @Published public var windowSnapDistance: Int {
        didSet {
            PersistenceManager.shared.state.windowSnapDistance = windowSnapDistance
            PersistenceManager.shared.saveSession()
            WindowLayoutManager.shared.snapThreshold = CGFloat(windowSnapDistance)
        }
    }
    
    @Published public var showNumbersInPlaylist: Bool {
        didSet {
            PersistenceManager.shared.state.showNumbersInPlaylist = showNumbersInPlaylist
            PersistenceManager.shared.saveSession()
            PlayerCoordinator.shared.plView?.needsDisplay = true
        }
    }
    
    @Published public var savePlaylistRelativePaths: Bool {
        didSet {
            PersistenceManager.shared.state.savePlaylistRelativePaths = savePlaylistRelativePaths
            PersistenceManager.shared.saveSession()
        }
    }
    
    @Published public var authenticShuffle: Bool {
        didSet {
            PersistenceManager.shared.state.authenticShuffle = authenticShuffle
            PersistenceManager.shared.saveSession()
        }
    }
    
    // Audio State
    @Published public var crossfadeSeconds: Double {
        didSet {
            PersistenceManager.shared.state.crossfadeSeconds = crossfadeSeconds
            PersistenceManager.shared.scheduleSave()
            AudioEngine.shared.crossfadeDuration = crossfadeSeconds
        }
    }
    
    @Published public var autoGenreEQ: Bool {
        didSet {
            PersistenceManager.shared.state.autoGenreEQ = autoGenreEQ
            PersistenceManager.shared.state.isEqAuto = autoGenreEQ
            PersistenceManager.shared.saveSession()
            PlayerCoordinator.shared.eqView?.autoToggle?.isOn = autoGenreEQ
        }
    }
    
    // Visualizer State
    @Published public var visualizerMode: VisualizerMode {
        didSet {
            PersistenceManager.shared.state.visualizerMode = visualizerMode
            PersistenceManager.shared.saveSession()
            if PlayerCoordinator.shared.mainView != nil {
                PlayerCoordinator.shared.setVisualizerMode(visualizerMode) // also re-gates the FFT tap
            }
        }
    }
    
    @Published public var visualizerShowPeaks: Bool {
        didSet {
            PersistenceManager.shared.state.visualizerShowPeaks = visualizerShowPeaks
            PersistenceManager.shared.saveSession()
            PlayerCoordinator.shared.mainView?.visualizer.showPeaks = visualizerShowPeaks
        }
    }
    
    @Published public var manualPlaylistAdvance: Bool {
        didSet {
            PersistenceManager.shared.state.manualPlaylistAdvance = manualPlaylistAdvance
            PersistenceManager.shared.saveSession()
            MainMenuManager.shared.updateStates()
        }
    }
    
    @Published public var visualizerOptions: VisualizerOptions {
        didSet {
            PersistenceManager.shared.state.visualizerOptions = visualizerOptions
            PersistenceManager.shared.saveSession()
            PlayerCoordinator.shared.mainView?.visualizer.options = visualizerOptions
        }
    }
    
    // Hotkeys State
    @Published public var isGlobalHotkeysEnabled: Bool {
        didSet {
            GlobalHotkeysController.shared.isEnabled = isGlobalHotkeysEnabled
        }
    }
    
    // DSP Effects State
    @Published public var isDspEnabled: Bool {
        didSet {
            PersistenceManager.shared.state.isDspEnabled = isDspEnabled
            PersistenceManager.shared.saveSession()
            AudioEngine.shared.setDspEnabled(isDspEnabled)
        }
    }
    
    @Published public var dspPitchSemitones: Double {
        didSet {
            PersistenceManager.shared.state.dspPitchSemitones = dspPitchSemitones
            PersistenceManager.shared.saveSession()
            AudioEngine.shared.setPitchSemitones(dspPitchSemitones)
        }
    }
    
    @Published public var dspPlaybackRate: Double {
        didSet {
            PersistenceManager.shared.state.dspPlaybackRate = dspPlaybackRate
            PersistenceManager.shared.saveSession()
            AudioEngine.shared.setPlaybackRate(dspPlaybackRate)
        }
    }
    
    @Published public var dspReverbMix: Double {
        didSet {
            PersistenceManager.shared.state.dspReverbMix = dspReverbMix
            PersistenceManager.shared.saveSession()
            AudioEngine.shared.setReverbMix(dspReverbMix)
        }
    }
    
    @Published public var dspReverbPreset: Int {
        didSet {
            PersistenceManager.shared.state.dspReverbPreset = dspReverbPreset
            PersistenceManager.shared.saveSession()
            AudioEngine.shared.setReverbPreset(index: dspReverbPreset)
        }
    }
    
    // Audio Output Devices
    @Published public var availableOutputDevices: [AudioOutputDevice] = []
    @Published public var selectedAudioOutputDeviceUID: String? = nil
    
    public init() {
        let state = PersistenceManager.shared.state
        self.interfaceScale = state.interfaceScale
        self.marqueeFontMode = state.marqueeFontMode
        self.desktopFontFamily = state.desktopFontFamily
        self.desktopFontSize = state.desktopFontSize
        self.windowSnapDistance = state.windowSnapDistance
        self.showNumbersInPlaylist = state.showNumbersInPlaylist
        self.savePlaylistRelativePaths = state.savePlaylistRelativePaths
        self.authenticShuffle = state.authenticShuffle
        self.crossfadeSeconds = state.crossfadeSeconds
        self.autoGenreEQ = state.autoGenreEQ
        self.isGlobalHotkeysEnabled = state.isGlobalHotkeysEnabled
        self.isDspEnabled = state.isDspEnabled
        self.dspPitchSemitones = state.dspPitchSemitones
        self.dspPlaybackRate = state.dspPlaybackRate
        self.dspReverbMix = state.dspReverbMix
        self.dspReverbPreset = state.dspReverbPreset
        self.visualizerMode = state.visualizerMode
        self.visualizerShowPeaks = state.visualizerShowPeaks
        self.visualizerOptions = state.visualizerOptions
        self.manualPlaylistAdvance = state.manualPlaylistAdvance
        
        self.availableOutputDevices = AudioDeviceManager.shared.availableDevices
        self.selectedAudioOutputDeviceUID = AudioDeviceManager.shared.selectedDeviceUID
        
        AudioDeviceManager.shared.onDevicesChanged = { [weak self] devs in
            DispatchQueue.main.async {
                self?.availableOutputDevices = devs
            }
        }
        AudioDeviceManager.shared.onActiveDeviceChanged = { [weak self] _ in
            DispatchQueue.main.async {
                self?.selectedAudioOutputDeviceUID = AudioDeviceManager.shared.selectedDeviceUID
            }
        }
        
        refreshSkins()
        watchSkinsFolder()
    }

    /// The skins folder, watched while Preferences is open: a skin deleted from the menu or in Finder, or one installed
    /// (dropped, downloaded, from a skin pack), is listed at once. The folder is read only when it changes.
    private var skinsFolderWatch: DispatchSourceFileSystemObject?

    private func watchSkinsFolder() {
        skinsFolderWatch?.cancel()
        skinsFolderWatch = nil
        let fd = open(SkinManager.shared.skinsDirectory.path, O_EVTONLY)
        guard fd >= 0 else { return }
        let source = DispatchSource.makeFileSystemObjectSource(fileDescriptor: fd, eventMask: .write, queue: .main)
        source.setEventHandler { [weak self] in MainActor.assumeIsolated { self?.refreshSkins() } }
        source.setCancelHandler { close(fd) }
        source.resume()
        skinsFolderWatch = source
    }

    deinit { skinsFolderWatch?.cancel() }
    
    public func selectOutputDevice(uid: String?) {
        self.selectedAudioOutputDeviceUID = uid
        AudioDeviceManager.shared.selectDevice(uid: uid)
    }
    
    public func refreshOutputDevices() {
        AudioDeviceManager.shared.refreshDevices()
        self.availableOutputDevices = AudioDeviceManager.shared.availableDevices
        self.selectedAudioOutputDeviceUID = AudioDeviceManager.shared.selectedDeviceUID
    }
    
    /// Reset effects: the values back to neutral; the plug-in stays selected, so its open Configure window keeps working
    public func resetDSP() {
        self.dspPitchSemitones = 0.0
        self.dspPlaybackRate = 1.0
        self.dspReverbMix = 0.0
        self.dspReverbPreset = 1
        AudioEngine.shared.resetDSP()
    }
    
    public func refreshSkins() {
        self.installedSkins = SkinManager.shared.installedSkins()
        self.selectedSkinURL = SkinManager.shared.currentSkinURL
    }
    
    public func selectSkin(url: URL?) {
        if let url = url {
            if SkinManager.shared.loadSkin(from: url) {
                selectedSkinURL = url
                PersistenceManager.shared.state.activeSkinPath = url.path
                PersistenceManager.shared.saveSession()
                PlayerCoordinator.shared.refreshAllViews()
                MainMenuManager.shared.updateStates()
            }
        } else {
            SkinManager.shared.resetToBaseSkin()
            selectedSkinURL = nil
            PersistenceManager.shared.saveSession()
            PlayerCoordinator.shared.refreshAllViews()
            MainMenuManager.shared.updateStates()
        }
    }
    
    /// Skins ▸ "Set skins directory...": list (and install) skins from another folder
    public func chooseSkinsDirectory() {
        let panel = NSOpenPanel()
        panel.canChooseFiles = false
        panel.canChooseDirectories = true
        panel.canCreateDirectories = true
        panel.directoryURL = SkinManager.shared.skinsDirectory
        panel.message = "Choose the folder YarixAmp lists skins from"
        guard panel.runModal() == .OK, let url = panel.url else { return }
        PersistenceManager.shared.state.skinsDirectoryPath = url.path
        PersistenceManager.shared.saveSession()
        refreshSkins()
        watchSkinsFolder()
    }
}

