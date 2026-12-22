import SwiftUI
import CGoom
import AppKit

// MARK: - Preferences tree (Winamp 2.95: docs/UI-screens/pref-*.png)
/// Every node is a page, top-level ones included (Setup, Options, Plug-ins, Skins, Bookmarks), as in 2.95.
/// Video, Library and CD Ripping join Options when those features exist.
public enum PrefTreeItem: String, CaseIterable, Identifiable {
    case setup, fileTypes, agent
    case options, display, visualization, shuffle, video, library, cdRipping
    case plugins, input, output, visPlugin, dsp, general
    case skins, bookmarks
    
    public var id: String { rawValue }
    
    public var title: String {
        switch self {
        case .setup: return "Setup"
        case .fileTypes: return "File types"
        case .agent: return "Agent"
        case .options: return "Options"
        case .display: return "Display"
        case .visualization, .visPlugin: return "Visualization"
        case .shuffle: return "Shuffle"
        case .video: return "Video"
        case .library: return "Library"
        case .cdRipping: return "CD Ripping"
        case .plugins: return "Plug-ins"
        case .input: return "Input"
        case .output: return "Output"
        case .dsp: return "DSP/Effect"
        case .general: return "General Purpose"
        case .skins: return "Skins"
        case .bookmarks: return "Bookmarks"
        }
    }
    
    /// The node this page hangs under; nil for top-level nodes.
    public var parent: PrefTreeItem? {
        switch self {
        case .fileTypes, .agent: return .setup
        case .display, .visualization, .shuffle, .video, .library, .cdRipping: return .options
        case .input, .output, .visPlugin, .dsp, .general: return .plugins
        default: return nil
        }
    }
    
    public static var topLevel: [PrefTreeItem] { allCases.filter { $0.parent == nil } }
    public var children: [PrefTreeItem] { PrefTreeItem.allCases.filter { $0.parent == self } }
}


// MARK: - TreeView Dotted Branch Connector
public struct TreeConnector: View {
    public let isLast: Bool
    /// The dotted branches' grey (also the AVS editor's tree)
    public static let lineColor = Color(white: 0.65)
    public var color = lineColor
    public var height: CGFloat = 18
    
    public init(isLast: Bool, color: Color = lineColor, height: CGFloat = 18) {
        self.isLast = isLast
        self.color = color
        self.height = height
    }
    
    public var body: some View {
        Canvas { context, size in
            var path = Path()
            // Vertical dotted stem
            path.move(to: CGPoint(x: 6, y: 0))
            path.addLine(to: CGPoint(x: 6, y: isLast ? size.height / 2 : size.height))
            // Horizontal branch
            path.move(to: CGPoint(x: 6, y: size.height / 2))
            path.addLine(to: CGPoint(x: size.width - 2, y: size.height / 2))
            
            context.stroke(path, with: .color(color), style: StrokeStyle(lineWidth: 1, dash: [1, 1]))
        }
        .frame(width: 16, height: height)
    }
}

// MARK: - Preferences View
public struct PreferencesView: View {
    @ObservedObject public var viewModel: PreferencesViewModel
    @ObservedObject var hotkeysController = GlobalHotkeysController.shared
    public var onClose: (() -> Void)?
    /// Set: this view is a plug-in's Configure window, not the Preferences page tree
    private var configuring: PluginConfig?

    let availableFonts = ["Monaco", "Menlo", "Geneva", "SF Pro Display", "Courier New", "Helvetica"]
    
    @State var selectedInput = 0
    @State var skinDescription = ""
    @State var libraryTab = LibraryPrefsTab.general
    @State var generalPlugin = 0
    @State var outputTab = OutputConfigTab.device
    @State var fadeEvent = 0
    @State var statusRefreshMs = AppConstants.Audio.statusRefreshDefaultMs
    
    public init(viewModel: PreferencesViewModel, onClose: (() -> Void)? = nil) {
        self.viewModel = viewModel
        self.onClose = onClose
    }

    init(viewModel: PreferencesViewModel, configuring: PluginConfig, outputTab: OutputConfigTab = .device, onClose: @escaping () -> Void) {
        self.init(viewModel: viewModel, onClose: onClose)
        self.configuring = configuring
        _outputTab = State(initialValue: outputTab)
    }
    
    public var body: some View {
        Group {
            if let configuring { configureBody(configuring) } else { pages }
        }
        .environment(\.colorScheme, .light)
    }

    private var pages: some View {
        HStack(spacing: 8) {
            // Left Column: Classic Win32 TreeView & Close Button
            VStack(alignment: .center, spacing: 6) {
                // White Sunken TreeView Box
                ScrollView {
                    VStack(alignment: .leading, spacing: 0) {
                        ForEach(PrefTreeItem.topLevel) { item in
                            treeRow(item, isLast: false, indented: false)
                            let children = item.children
                            ForEach(Array(children.enumerated()), id: \.element.id) { index, child in
                                treeRow(child, isLast: index == children.count - 1, indented: true)
                            }
                        }
                    }
                    .padding(.vertical, 4)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .overlayScrollers()
                }
                .scrollBounceBehavior(.basedOnSize)
                .background(Color.white)
                .win32Sunken()
                .frame(width: 165)
                
                // Classic Win32 Close Button
                Win32Button("Close", width: 165, height: 23) {
                    onClose?()
                }
                .padding(.top, 2)
            }
            .frame(width: 165)
            
            // Right Column: Options & Controls in Win32 GroupBoxes
            VStack(alignment: .leading, spacing: 6) {
                ScrollView(.vertical, showsIndicators: true) {
                    VStack(alignment: .leading, spacing: 5) {
                        switch viewModel.selectedTreeItem {
                        case .setup: SetupSection()
                        case .fileTypes: FileTypesSection()
                        case .agent: AgentSection()
                        case .options: optionsSection
                        case .display: displaySection
                        case .visualization: visualizationSection
                        case .shuffle: shuffleSection
                        case .video: videoSection
                        case .library: librarySection
                        case .cdRipping: cdRippingSection
                        case .plugins: pluginsSection
                        case .input: inputSection
                        case .output: outputPluginSection
                        case .visPlugin: visPluginSection
                        case .dsp: dspPluginSection
                        case .general: generalSection
                        case .skins: skinsSection
                        case .bookmarks: BookmarksSection()
                        }
                    }
                    .padding(.trailing, 6)
                    .overlayScrollers()
                }
                .scrollBounceBehavior(.basedOnSize)
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
        }
        .padding(10)
        .frame(width: 560, height: 440)
        .background(Win32Colors.dialogBg)
    }
    
    // MARK: - Left TreeView Component
    /// One tree node; every node is a page (Winamp 2.95 tree: plain text, dotted branches for children).
    private func treeRow(_ item: PrefTreeItem, isLast: Bool, indented: Bool) -> some View {
        let isSelected = viewModel.selectedTreeItem == item
        return Button(action: { viewModel.selectedTreeItem = item }) {
            HStack(spacing: 2) {
                if indented { TreeConnector(isLast: isLast) }
                Text(item.title)
                    .font(.system(size: 11))
                    .foregroundColor(isSelected ? .white : Win32Colors.text)
                    .padding(.horizontal, 3)
                    .padding(.vertical, 1)
                    .background(isSelected ? Win32Colors.selectionHighlight : Color.clear)
                Spacer()
            }
            .padding(.horizontal, indented ? 2 : 4)
            .padding(.vertical, indented ? 0 : 1)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .focusable(false)
    }
    
    /// A setting stored in AppState, redrawing the page when it changes.
    func setting<Value>(_ keyPath: WritableKeyPath<AppState, Value>, onChange: ((Value) -> Void)? = nil) -> Binding<Value> {
        Binding(
            get: { PersistenceManager.shared.state[keyPath: keyPath] },
            set: { value in
                viewModel.objectWillChange.send()
                PersistenceManager.shared.state[keyPath: keyPath] = value
                PersistenceManager.shared.scheduleSave()
                onChange?(value)
            }
        )
    }
    
    func note(_ text: String) -> some View {
        Text(text)
            .font(.system(size: 10))
            .foregroundColor(Win32Colors.secondaryText)
            .fixedSize(horizontal: false, vertical: true)
    }
}
