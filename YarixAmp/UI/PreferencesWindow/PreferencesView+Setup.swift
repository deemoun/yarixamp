import SwiftUI
import AppKit

// MARK: - Setup (Winamp "Winamp setup" page)
struct SetupSection: View {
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
