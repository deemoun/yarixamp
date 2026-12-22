import SwiftUI
import AppKit
import ServiceManagement

struct FileTypesSection: View {
    @ObservedObject private var manager = FileAssociationManager.shared
    @ObservedObject private var icons = DocumentIconManager.shared
    @State private var registerOnStart = PersistenceManager.shared.state.registerFileTypesOnStart
    @State private var enqueueByDefault = PersistenceManager.shared.state.enqueueAsDefaultAction
    @State private var playCDs = PersistenceManager.shared.state.playInsertedAudioCDs
    @State private var busy = false

    var body: some View {
        Win32GroupBox("File type setup") {
            HStack(alignment: .top, spacing: 8) {
                VStack(alignment: .leading, spacing: 5) {
                    Win32GroupBox("Associated extensions") {
                        HStack(alignment: .top, spacing: 6) {
                            extensionList
                            VStack(spacing: 8) {
                                Win32Button("Select\nall", width: 62, height: 40) { run { await manager.selectAll() } }
                                Win32Button("Select\nnone", width: 62, height: 40) { run { await manager.selectNone() } }
                            }
                        }
                    }
                    if let error = manager.lastError {
                        Text(error)
                            .font(.system(size: 10))
                            .foregroundColor(.red)
                    }
                }

                VStack(alignment: .leading, spacing: 5) {
                    iconBox("File icon", kind: .audio)
                    iconBox("Playlist icon", kind: .playlist)
                    if let error = icons.lastError {
                        Text(error).font(.system(size: 10)).foregroundColor(.red).fixedSize(horizontal: false, vertical: true)
                    } else if !icons.canChangeIcons {
                        Text("Icons can be changed in local builds only")
                            .font(.system(size: 10)).foregroundColor(Win32Colors.secondaryText).fixedSize(horizontal: false, vertical: true)
                    }
                    Win32Checkbox("Register types on YarixAmp start", isOn: Binding(
                        get: { registerOnStart },
                        set: { registerOnStart = $0; PersistenceManager.shared.state.registerFileTypesOnStart = $0; PersistenceManager.shared.saveSession() }
                    ))
                    Win32Checkbox("Associate with audio CDs (play a CD when it's inserted)", isOn: Binding(
                        get: { playCDs },
                        set: { playCDs = $0; PersistenceManager.shared.state.playInsertedAudioCDs = $0; PersistenceManager.shared.saveSession() }
                    ))
                    Win32Checkbox("Enqueue as default action", isOn: Binding(
                        get: { enqueueByDefault },
                        set: { enqueueByDefault = $0; PersistenceManager.shared.state.enqueueAsDefaultAction = $0; PersistenceManager.shared.saveSession() }
                    ))
                    Text("Finder: right-click ▸ Services ▸ Play / Enqueue in YarixAmp")
                        .font(.system(size: 10))
                        .foregroundColor(Win32Colors.secondaryText)
                        .fixedSize(horizontal: false, vertical: true)
                }
                .frame(width: 128)
            }
        }
        .onAppear { manager.refresh() }
        .disabled(busy)
    }

    private static let extensionListWidth: CGFloat = 84
    private static let extensionListHeight: CGFloat = 336

    /// Win32 multi-select list box: highlighted rows are the extensions that open in YarixAmp
    private var extensionList: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 0) {
                ForEach(manager.entries) { entry in
                    let isOn = manager.isAssociated(entry.ext)
                    Button(action: { run { await manager.setAssociated(entry.ext, !isOn) } }) {
                        Text(entry.ext)
                            .font(.system(size: 11))
                            .foregroundColor(isOn ? .white : Win32Colors.text)
                            .padding(.horizontal, 4)
                            .frame(maxWidth: .infinity, minHeight: 15, alignment: .leading)
                            .background(isOn ? Win32Colors.selectionHighlight : Color.clear)
                            .contentShape(Rectangle())
                    }
                    .buttonStyle(.plain)
                    .focusable(false)
                }
            }
            .padding(2)
            .overlayScrollers()
        }
        .frame(width: Self.extensionListWidth, height: Self.extensionListHeight)
        .background(Color.white)
        .win32Sunken()
    }

    /// Winamp's icon chooser: vertical slider on the left, the icon Finder will show on the right
    private func iconBox(_ title: String, kind: DocumentIconManager.Kind) -> some View {
        let iconSize: CGFloat = 64
        return Win32GroupBox(title) {
            HStack(spacing: 10) {
                Win32VerticalTickSlider(
                    position: Binding(
                        get: { icons.selection[kind] ?? 0 },
                        set: { icons.preview($0, for: kind) } // dragging only changes the preview
                    ),
                    count: DocumentIconManager.resourceIDs.count,
                    height: iconSize,
                    onCommit: { Task { await icons.commit(for: kind) } } // applied once, on release
                )
                .disabled(!icons.canChangeIcons)
                if let image = icons.previewImage(for: kind) {
                    Image(nsImage: image)
                        .interpolation(.none) // original 32 px pixel art, doubled
                        .resizable()
                        .frame(width: iconSize, height: iconSize)
                } else {
                    Color.clear.frame(width: iconSize, height: iconSize)
                }
                Spacer(minLength: 0)
            }
        }
        .fixedSize(horizontal: false, vertical: true)
    }

    private func run(_ work: @escaping () async -> Void) {
        busy = true
        Task { @MainActor in
            await work()
            busy = false
        }
    }
}

// MARK: - Setup ▸ Agent (Winamp's agent: tray icon, file types; on macOS: login item and menu bar icon)
struct AgentSection: View {
    @State private var openAtLogin = LoginItem.isEnabled
    @State private var loginStatus = LoginItem.statusText
    @State private var showMenuBarIcon = PersistenceManager.shared.state.showMenuBarIcon
    @State private var maintainTypes = PersistenceManager.shared.state.registerFileTypesOnStart

    var body: some View {
        Win32GroupBox("Agent") {
            VStack(alignment: .leading, spacing: 4) {
                Win32Checkbox("Open YarixAmp at login", isOn: Binding(
                    get: { openAtLogin },
                    set: { newValue in
                        LoginItem.setEnabled(newValue)
                        openAtLogin = LoginItem.isEnabled
                        loginStatus = LoginItem.statusText
                    }
                ))
                if let loginStatus {
                    Text(loginStatus).font(.system(size: 10)).foregroundColor(Win32Colors.secondaryText).padding(.leading, 19)
                }
                Win32Checkbox("Show YarixAmp icon in the menu bar", isOn: Binding(
                    get: { showMenuBarIcon },
                    set: { newValue in
                        showMenuBarIcon = newValue
                        PersistenceManager.shared.state.showMenuBarIcon = newValue
                        PersistenceManager.shared.saveSession()
                        StatusBarManager.shared.setVisible(newValue)
                    }
                ))
                Win32Checkbox("Maintain file associations", isOn: Binding(
                    get: { maintainTypes },
                    set: { newValue in
                        maintainTypes = newValue
                        PersistenceManager.shared.state.registerFileTypesOnStart = newValue
                        PersistenceManager.shared.saveSession()
                    }
                ))
            }
        }
    }
}

// MARK: - Setup (Winamp "Winamp setup" page)
struct SetupSection: View {
    @State private var cdLookup = PersistenceManager.shared.state.musicBrainzCDLookup == true
    @State private var offline = PersistenceManager.shared.state.networkOffline
    @State private var proxy = PersistenceManager.shared.state.httpProxy
    @State private var cacheLimit = PersistenceManager.shared.state.cacheLimitBytes
    @State private var cacheInUse = CacheStore.size()

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            Win32GroupBox("YarixAmp setup") {
                VStack(alignment: .leading, spacing: 6) {
                    Win32GroupBox("Internet settings") {
                        VStack(alignment: .leading, spacing: 4) {
                            Win32RadioButton("Use the system Internet connection", isSelected: !offline) { setOffline(false) }
                            Win32RadioButton("No Internet connection available", isSelected: offline) { setOffline(true) }
                            Win32Checkbox("Look up audio CDs on MusicBrainz", isOn: $cdLookup)
                                .disabled(offline)
                                .onChange(of: cdLookup) { _, enabled in
                                    PersistenceManager.shared.state.musicBrainzCDLookup = enabled
                                    PersistenceManager.shared.saveSession()
                                }
                            Win32GroupBox("HTTP proxy: 'Server:Port' (blank for none)") {
                                VStack(alignment: .leading, spacing: 4) {
                                    Win32TextField(text: Binding(
                                        get: { proxy },
                                        set: { newValue in
                                            proxy = newValue
                                            PersistenceManager.shared.state.httpProxy = newValue
                                            PersistenceManager.shared.scheduleSave()
                                        }
                                    ))
                                    if !proxy.trimmingCharacters(in: .whitespaces).isEmpty && YarixAmpNetwork.parseProxy(proxy) == nil {
                                        Text("Use the form server:port, e.g. proxy.example.com:8080")
                                            .font(.system(size: 10)).foregroundColor(.red)
                                    }
                                }
                            }
                            .disabled(offline)
                        }
                    }
                }
            }
            Win32GroupBox("Cache") {
                VStack(alignment: .leading, spacing: 4) {
                    Text("Converted plug-in files (and server tracks only a plug-in can play) are kept here so they play at once next time.")
                        .font(.system(size: 10))
                        .foregroundColor(Win32Colors.secondaryText)
                        .fixedSize(horizontal: false, vertical: true)
                    HStack(spacing: 6) {
                        Text("Maximum size:").font(.system(size: 11)).foregroundColor(Win32Colors.text)
                        Win32ComboBox(selection: Binding(
                            get: { cacheLimit },
                            set: { newLimit in
                                cacheLimit = newLimit
                                PersistenceManager.shared.state.cacheLimitBytes = newLimit
                                PersistenceManager.shared.scheduleSave()
                                CacheStore.trim(limit: newLimit, keeping: CacheStore.activeFile())
                                cacheInUse = CacheStore.size()
                            }
                        ), options: CacheStore.limits.map { (value: $0.bytes, title: $0.title) }, width: 90)
                        Spacer()
                    }
                    HStack(spacing: 6) {
                        Text("In use: \(CacheStore.formattedSize(cacheInUse))")
                            .font(.system(size: 11))
                            .foregroundColor(Win32Colors.text)
                        Spacer()
                        Win32Button("Clear cache", width: 85) {
                            CacheStore.clear(keeping: CacheStore.activeFile())
                            cacheInUse = CacheStore.size()
                        }
                        .disabled(cacheInUse == 0)
                    }
                }
            }
        }
        .onAppear { cacheInUse = CacheStore.size() }
    }

    private func setOffline(_ value: Bool) {
        offline = value
        YarixAmpNetwork.setOffline(value)
        PersistenceManager.shared.saveSession()
        PlayerCoordinator.shared.generalPlugins.offlineChanged()
    }
}

/// "Open at login" through ServiceManagement (macOS 13+).
enum LoginItem {
    static var isEnabled: Bool { SMAppService.mainApp.status == .enabled }

    static var statusText: String? {
        switch SMAppService.mainApp.status {
        case .requiresApproval: return "Allow YarixAmp in System Settings ▸ General ▸ Login Items"
        default: return nil
        }
    }

    static func setEnabled(_ enabled: Bool) {
        do {
            if enabled {
                try SMAppService.mainApp.register()
            } else {
                try SMAppService.mainApp.unregister()
            }
        } catch {
            print("YarixAmp: login item change failed: \(error)")
        }
    }
}
