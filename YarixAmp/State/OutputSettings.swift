import Foundation

/// Core Audio output ▸ Configure: the Fading and Other tabs of Winamp 2.95's DirectSound output v2.2.6
/// (docs/UI-screens/plugins/plugin-direct-sound-*.png)
public struct OutputSettings: Codable, Equatable {
    /// The Fading tab's list, in its order
    public enum FadeEvent: Int, CaseIterable {
        case start, firstStart, endOfSong, pauseStop, seek

        public var title: String {
            switch self {
            case .start: return "start"
            case .firstStart: return "first start"
            case .endOfSong: return "end of song"
            case .pauseStop: return "pause/stop"
            case .seek: return "seek"
            }
        }
    }

    public struct Fade: Codable, Equatable {
        public var enabled: Bool
        public var useCustomTime = false
        public var customMs = 0
    }

    public var defaultFadeMs = 333
    public var oldStylePauseFade = false
    public var finishFadeOnQuit = true
    /// By `FadeEvent.rawValue`; 2.2.6 defaults: only pause/stop and seek fade
    public var fades: [Fade] = FadeEvent.allCases.map { Fade(enabled: $0 == .pauseStop || $0 == .seek) }
    public var removeSilence = false
    public var silenceCutoffDb: Double = -40

    public init() {}

    /// First run after 0.18: Options' "Fade out on Pause/Stop" (200 ms by default) carries over when it was changed
    init(legacyPauseFadeMs: Double) {
        guard legacyPauseFadeMs != AppState.legacyPauseFadeDefaultMs else { return }
        fades[FadeEvent.pauseStop.rawValue] = Fade(enabled: legacyPauseFadeMs > 0, useCustomTime: true, customMs: Int(legacyPauseFadeMs))
    }

    public subscript(event: FadeEvent) -> Fade {
        get { fades.indices.contains(event.rawValue) ? fades[event.rawValue] : Fade(enabled: false) }
        set {
            while fades.count <= event.rawValue { fades.append(Fade(enabled: false)) }
            fades[event.rawValue] = newValue
        }
    }

    /// The fade length of an event in seconds; 0 when it doesn't fade
    public func fadeLength(_ event: FadeEvent) -> TimeInterval {
        let fade = self[event]
        guard fade.enabled else { return 0 }
        return Double(max(0, fade.useCustomTime ? fade.customMs : defaultFadeMs)) / 1000
    }

    /// 2.2.6's FAQ: fades on start and at the end of a song turn gapless playback off; so does trimming silence
    public var blocksGapless: Bool { removeSilence || fadeLength(.start) > 0 || fadeLength(.endOfSong) > 0 }
}
