import SwiftUI
import AppKit

// MARK: - Win32 Tab Control (property sheet)
/// Tabs and page drawn as one control, like a Win32 property sheet: the selected tab is taller,
/// regular weight, and opens into the page (no border line under it); other tabs sit 2 px lower.
public struct Win32TabView<T: Hashable & RawRepresentable, Content: View>: View where T.RawValue == String {
    public let tabs: [T]
    @Binding public var selectedTab: T
    public let content: Content

    private let tabHeight: CGFloat = 20

    public init(tabs: [T], selectedTab: Binding<T>, @ViewBuilder content: () -> Content) {
        self.tabs = tabs
        self._selectedTab = selectedTab
        self.content = content()
    }

    public var body: some View {
        VStack(spacing: 0) {
            HStack(alignment: .bottom, spacing: 0) {
                ForEach(tabs, id: \.self) { tab in
                    tabButton(tab)
                }
                // Page top edge continues to the right of the tabs
                VStack(spacing: 0) {
                    Spacer(minLength: 0)
                    Rectangle().fill(Win32Colors.borderLight).frame(height: 1)
                }
                .frame(height: tabHeight)
            }
            .padding(.leading, 2)

            content
                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
                .background(Win32Colors.dialogBg)
                .overlay(pageBorder)
        }
    }

    private func tabButton(_ tab: T) -> some View {
        let isSelected = tab == selectedTab
        return Button(action: { selectedTab = tab }) {
            Text(tab.rawValue)
                .font(.system(size: 11))
                .foregroundColor(Win32Colors.text)
                .lineLimit(1)
                .fixedSize()
                .padding(.horizontal, isSelected ? 10 : 8)
                .frame(height: isSelected ? tabHeight : tabHeight - 2)
                .background(Win32Colors.dialogBg)
                .overlay(tabBorder(isSelected: isSelected))
                .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .focusable(false)
        .padding(.horizontal, isSelected ? -2 : 0) // selected tab overlaps its neighbours by 2 px
        .zIndex(isSelected ? 1 : 0)
    }

    private func tabBorder(isSelected: Bool) -> some View {
        ZStack {
            // Top highlight (inset 1 px at the ends: Win32's clipped tab corners)
            VStack(spacing: 0) {
                Rectangle().fill(Win32Colors.borderLight).frame(height: 1).padding(.horizontal, 1)
                Spacer(minLength: 0)
                // Unselected tabs sit on the page's top edge; the selected one opens into the page
                Rectangle().fill(isSelected ? Win32Colors.dialogBg : Win32Colors.borderLight).frame(height: 1)
            }
            HStack(spacing: 0) {
                Rectangle().fill(Win32Colors.borderLight).frame(width: 1).padding(.top, 1)
                Spacer(minLength: 0)
                Rectangle().fill(Win32Colors.borderShadow).frame(width: 1).padding(.top, 1)
                Rectangle().fill(Win32Colors.borderDark).frame(width: 1).padding(.top, 2)
            }
        }
    }

    private var pageBorder: some View {
        ZStack {
            HStack(spacing: 0) {
                Rectangle().fill(Win32Colors.borderLight).frame(width: 1)
                Spacer(minLength: 0)
                Rectangle().fill(Win32Colors.borderShadow).frame(width: 1)
                Rectangle().fill(Win32Colors.borderDark).frame(width: 1)
            }
            VStack(spacing: 0) {
                Spacer(minLength: 0)
                Rectangle().fill(Win32Colors.borderShadow).frame(height: 1)
                Rectangle().fill(Win32Colors.borderDark).frame(height: 1)
            }
        }
    }
}
