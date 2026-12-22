import Foundation

public enum PlayerStatus: String, Codable {
    case stopped
    case playing
    case paused
}

public enum VisualizerMode: Int, Codable, CaseIterable {
    case spectrum = 0
    case oscilloscope = 1
    case off = 2
    
    public var next: VisualizerMode {
        VisualizerMode(rawValue: (self.rawValue + 1) % VisualizerMode.allCases.count) ?? .spectrum
    }
}

public enum TimeDisplayMode: String, Codable {
    case elapsed
    case remaining
}

public enum AudioChannelMode: String, Codable {
    case stereo
    case mono
}

public enum WindowID: Hashable, Codable {
    case main
    case equalizer
    case playlist
    case library
    case video
    /// Visualizer Studio: YarixAmp's own window, docked like Winamp's AVS window
    case studio
    /// Album Art plug-in (General Purpose)
    case albumArt
    /// A General Purpose plug-in's window (`"<plugin id>.<window id>"`)
    case plugin(String)

    public static let allCases: [WindowID] = [.main, .equalizer, .playlist, .library, .video, .studio, .albumArt]

    public var rawValue: String {
        switch self {
        case .main: "main"
        case .equalizer: "equalizer"
        case .playlist: "playlist"
        case .library: "library"
        case .video: "video"
        case .studio: "studio"
        case .albumArt: "albumArt"
        case .plugin(let key): "plugin.\(key)"
        }
    }
    
    /// The name window switchers, Mission Control and the Accessibility tree show (the skin draws its own title bar);
    /// a plug-in's window takes the title the plug-in declared
    public var title: String? {
        switch self {
        case .main: "YarixAmp"
        case .equalizer: "YarixAmp Equalizer"
        case .playlist: "YarixAmp Playlist Editor"
        case .library: "YarixAmp Library"
        case .video: "YarixAmp Video"
        case .studio: "YarixAmp Visualizer Studio"
        case .albumArt: "YarixAmp Album Art"
        case .plugin: nil
        }
    }

    /// Windows that stay at the base scale in Double Size mode: the playlist and general-purpose windows, and the equalizer
    /// when Preferences ▸ Options ▸ "Equalizer doublesize linked" is off
    public var keepsOwnSize: Bool {
        self == .equalizer ? !PersistenceManager.shared.state.eqDoubleSizeLinked : self != .main
    }
}

public enum ScaleFactor: Int, Codable {
    case x1 = 1
    case x2 = 2
    
    public var scale: CGFloat {
        CGFloat(rawValue)
    }
    
    public var toggle: ScaleFactor {
        self == .x1 ? .x2 : .x1
    }
}

public enum InterfaceScale: Int, Codable, CaseIterable {
    case standard = 100
    case large = 150
    case extraLarge = 200

    var multiplier: CGFloat { CGFloat(rawValue) / 100 }
}

// MARK: - Visualizer Options (Winamp 2.x "Visualization" menu)

public enum AnalyzerStyle: String, Codable, CaseIterable {
    case normal, fire, line
    public var title: String {
        switch self {
        case .normal: return "Normal style"
        case .fire: return "Fire style"
        case .line: return "Line style"
        }
    }
}

public enum AnalyzerBands: String, Codable, CaseIterable {
    case thick, thin
    public var title: String { self == .thick ? "Thick bands" : "Thin bands" }
    /// Bars across the 76 px visualizer
    public var count: Int { self == .thick ? AppConstants.Visualizer.numSpectrumBars : AppConstants.Visualizer.numThinBands }
}

public enum ScopeStyle: String, Codable, CaseIterable {
    case dot, line, solid
    public var title: String {
        switch self {
        case .dot: return "Dot scope"
        case .line: return "Line scope"
        case .solid: return "Solid scope"
        }
    }
}

public enum VisualizerFalloff: Int, Codable, CaseIterable {
    case slowest = 0, slow, moderate, fast, fastest
    public var title: String {
        switch self {
        case .slowest: return "Slowest"
        case .slow: return "Slow"
        case .moderate: return "Moderate"
        case .fast: return "Fast"
        case .fastest: return "Fastest"
        }
    }
    /// Height (0...1) a bar loses per frame (~43 fps)
    public var barStep: Float { [0.008, 0.016, 0.03, 0.05, 0.08][rawValue] }
    /// Height (0...1) a peak marker loses per frame
    public var peakStep: Float { [0.003, 0.006, 0.012, 0.02, 0.035][rawValue] }
}

public struct VisualizerOptions: Codable, Equatable {
    public var analyzerStyle: AnalyzerStyle = .normal
    public var bands: AnalyzerBands = .thick
    public var scopeStyle: ScopeStyle = .line // Winamp's default
    public var barFalloff: VisualizerFalloff = .moderate
    public var peakFalloff: VisualizerFalloff = .moderate
    public init() {}
}
