import SwiftUI
import AppKit

extension PreferencesView {
    // MARK: - Section 6: Skins
    // MARK: - Skins (docs/UI-screens/pref-skins.png)
    /// Inside a group box that fills the page (Input plug-ins, Skins, Bookmarks), as in 2.95: the list takes what the rest leaves,
    /// only it scrolls, and the page ends level with the tree
    static let fullPageHeight: CGFloat = 358

    var skinsSection: some View {
        Win32GroupBox("Skins") {
            VStack(alignment: .leading, spacing: 4) {
                ScrollView {
                    VStack(alignment: .leading, spacing: 0) {
                        skinRow(AppConstants.Skins.baseTitle, url: nil)
                        if let hd = SkinManager.shared.baseHDSkinURL { skinRow(AppConstants.Skins.baseHDTitle, url: hd) }
                        ForEach(viewModel.installedSkins, id: \.self) { url in skinRow(SkinManager.listName(for: url), url: url) }
                    }
                    .padding(2) // the same inset as the plug-in lists
                    .overlayScrollers()
                }
                .frame(maxHeight: .infinity)
                .background(Color.white)
                .win32Sunken()
                ScrollView {
                    Text(skinDescription)
                        .font(.system(size: 11))
                        .foregroundColor(Win32Colors.text)
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .padding(3)
                        .textSelection(.enabled)
                        .overlayScrollers()
                }
                .frame(height: 64)
                .background(Win32Colors.dialogBg)
                .win32Sunken()
                HStack(spacing: 8) {
                    Win32Button("Set skins directory...", width: nil) { viewModel.chooseSkinsDirectory() }
                    Spacer()
                }
                HStack {
                    Spacer()
                    Button("Get more skins") { PlayerCoordinator.shared.handleGetMoreSkins() }
                        .buttonStyle(.link)
                        .font(.system(size: 11))
                }
            }
            .frame(height: Self.fullPageHeight)
        }
        .task(id: viewModel.selectedSkinURL) {
            let url = viewModel.selectedSkinURL
            skinDescription = await Task.detached { SkinManager.skinDescription(of: url) }.value
        }
    }

    private func skinRow(_ title: String, url: URL?) -> some View {
        let selected = viewModel.selectedSkinURL?.path == url?.path
        // A button, as PluginListBox's rows: it takes the first click on an inactive Preferences
        return Button { viewModel.selectSkin(url: url) } label: {
            Text(title)
                .font(.system(size: 11))
                .foregroundColor(selected ? .white : Win32Colors.text)
                .lineLimit(1)
                .padding(.horizontal, 4)
                .frame(maxWidth: .infinity, minHeight: 15, alignment: .leading)
                .background(selected ? Win32Colors.selectionHighlight : Color.clear)
                .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
    }
}
