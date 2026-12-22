import Cocoa
import CoreGraphics
import Carbon.HIToolbox

/// Visualizer presets available in Retro Visualizer Studio
public enum StudioVisualizerPreset: Int, CaseIterable {
    case fireSpectrum = 0
    case phosphorOscilloscope = 1
    case neonCyber = 2
    case matrixRain = 3
    case solarOrb = 4
    case milkdrop = 5
    case goom = 6
    case avs = 7
    case spectrogram = 8
    case waveform = 9

    /// YarixAmp's own visualizations: one entry of the Studio, picked from the right-click menu
    static let builtIns = allCases.filter(\.isBuiltIn)
    var isBuiltIn: Bool { ![.milkdrop, .goom, .avs].contains(self) }
    
    public var title: String {
        switch self {
        case .fireSpectrum: return "Fire Spectrum & Peak Glow"
        case .phosphorOscilloscope: return "Retro Phosphor CRT Oscilloscope"
        case .neonCyber: return "Neon Cyber City Spectrum"
        case .matrixRain: return "Matrix Digital Rain"
        case .solarOrb: return "Solar Radial Orb"
        case .milkdrop: return "Milkdrop (projectM)"
        case .goom: return "What A Goom!"
        case .avs: return "Advanced Visualization Studio"
        case .spectrogram: return "Spectrogram"
        case .waveform: return "Waveform"
        }
    }
}

/// A high-performance 60 FPS retro visualizer canvas with multiple classic AVS-inspired modes,
/// CRT phosphor glow, floor reflections, particle dynamics, and an auto-fading HUD.
public final class RetroVisualizerView: NSView {
    
    // MARK: - Properties
    public var currentPreset: StudioVisualizerPreset = .fireSpectrum {
        didSet {
            rememberPreset()
            triggerHUD()
            syncMilkdrop()
            syncGoom()
            syncAVS()
            updateAnimation()
            onPresetChanged?(currentPreset)
            needsDisplay = true
        }
    }

    // Milkdrop sits on top of the view as a GL subview and exists only while it is the shown preset
    var milkdropView: MilkdropView?
    private var milkdropStarted = false
    /// The hints over every visualizer, shown on a switch or a mouse move, then faded away together:
    /// "60 FPS · name" at the top right, the track and the keys at the bottom left
    private let hud = PassThroughView()
    private let infoLabel = NSTextField(labelWithString: "")
    private let trackLabel = NSTextField(labelWithString: "")
    private var infoName = ""
    private var infoFadeOut: DispatchWorkItem?
    private var infoTick = 0
    private static let infoShownFor: TimeInterval = 3
    private static let infoFadeDuration: TimeInterval = 0.8
    private(set) var isOnScreen = false
    lazy var spectrogram = Spectrogram(speed: PersistenceManager.shared.state.scrollSpeed)
    lazy var scrollingWaveform = ScrollingWaveform(speed: PersistenceManager.shared.state.scrollSpeed)
    /// The scrolling built-ins, each with its own colors
    var isScrolling: Bool { currentPreset == .spectrogram || currentPreset == .waveform }
    private(set) var isPlaying = false
    var goomView: GoomView?
    var avsView: AVSView?
    // GOOM's filter IDs are zero-based, while its force-effect commands start at 1.
    static let goomEffects = [
        (key: kVK_F1, title: "Normal"), (key: kVK_F2, title: "Wave"),
        (key: kVK_F3, title: "Crystal Ball"), (key: kVK_F4, title: "Scrunch"),
        (key: kVK_F5, title: "Amulette"), (key: kVK_F6, title: "Water"),
        (key: kVK_F7, title: "Hypercos I"), (key: kVK_F8, title: "Hypercos II")
    ]

    /// The plate is as wide as its text, cut off (with …) only when the window is narrower
    private func layoutInfo() {
        hud.frame = bounds
        let width = max(0, min(infoLabel.intrinsicContentSize.width, bounds.width - 20))
        infoLabel.frame = NSRect(x: bounds.width - width - 10, y: bounds.height - 26, width: width, height: 18)
        let track = trackLabel.intrinsicContentSize
        trackLabel.frame = NSRect(x: 10, y: 10, width: max(0, min(track.width, bounds.width - 20)), height: track.height)
    }

    private static let sharedKeyHints = "Right-click presets · , . prev/next · Space next plug-in · F full screen · Esc close"
    /// The keys of the shown kind of visualizer
    private var keyHints: String {
        switch currentPreset {
        case .goom: return "\(Self.sharedKeyHints) · F1–F8 effect · M cube"
        case .avs: return "\(Self.sharedKeyHints) · R random switching · T name"
        default: return Self.sharedKeyHints
        }
    }

    /// Artist, title, transport and time, then the keys
    private var trackText: NSAttributedString {
        let player = PlayerCoordinator.shared
        let track = player.playlist.currentTrack
        let engine = player.audioEngine
        let status = engine.status == .playing ? "PLAYING" : engine.status == .paused ? "PAUSED" : "STOPPED"
        func clock(_ seconds: TimeInterval) -> String { String(format: "%02d:%02d", Int(seconds) / 60, Int(seconds) % 60) }
        let total = track?.duration ?? 0
        let time = total > 0 ? "\(clock(engine.currentTime)) / \(clock(total))" : "\(clock(engine.currentTime)) (LIVE)"
        let paragraph = NSMutableParagraphStyle()
        paragraph.lineBreakMode = .byTruncatingTail
        let text = NSMutableAttributedString()
        for (line, font, white) in [
            (track.map(\.artist) ?? "YarixAmp \(AppConstants.App.version)", NSFont.monospacedSystemFont(ofSize: 12, weight: .medium), 0.75),
            (track?.title ?? "Visualizer Studio", NSFont.systemFont(ofSize: 18, weight: .bold), 1),
            ("\(status)  \(time)", NSFont.monospacedSystemFont(ofSize: 12, weight: .medium), 0.75),
            (keyHints, NSFont.systemFont(ofSize: 10), 0.55)
        ] where !line.isEmpty {
            text.append(NSAttributedString(string: (text.length == 0 ? " " : "\n ") + line + " ", attributes: [
                .font: font, .foregroundColor: NSColor(white: white, alpha: 1), .paragraphStyle: paragraph
            ]))
        }
        return text
    }

    /// What the line says for the shown visualizer; an error stays up instead of fading
    private var infoContent: (fps: Int, name: String, error: Bool) {
        switch currentPreset {
        case .milkdrop:
            guard let view = milkdropView, !view.initializationFailed else { return (0, "MilkDrop could not start", true) }
            if let failed = view.failedPresetName { return (0, "Could not load \(failed)", true) }
            return (view.fps, view.presetName, false)
        case .goom: return (Int(goomView?.fps ?? 0), StudioVisualizerPreset.goom.title, false)
        case .avs: return (Int((avsView?.fps ?? 0).rounded()), avsView?.presetName ?? StudioVisualizerPreset.avs.title, false)
        default: return (currentFPS, currentPreset.title, false)
        }
    }

    /// Refreshes the line; it comes up when asked to or when the name changed (MilkDrop's and AVS's own switching)
    func updateInfo(show: Bool = false) {
        let info = infoContent
        // MilkDrop keeps drawing a moment after a preset change while paused (its preview)
        let previewing = currentPreset == .milkdrop && milkdropView.map { Date() < $0.renderUntil } == true
        let stopped = PlayerCoordinator.shared.audioEngine.status == .stopped
        let status = !isPlaying && !previewing ? (stopped ? "stopped" : "paused") : info.fps > 0 ? "\(info.fps) FPS" : "starting"
        infoLabel.stringValue = info.error ? " \(info.name) " : " \(status)  ·  \(info.name) "
        trackLabel.attributedStringValue = trackText
        layoutInfo()
        let renamed = info.name != infoName
        infoName = info.name
        guard show || renamed || info.error else { return }
        infoFadeOut?.cancel()
        hud.alphaValue = 1
        guard !info.error else { return }
        let fadeOut = DispatchWorkItem { [weak self] in
            NSAnimationContext.runAnimationGroup { context in
                context.duration = Self.infoFadeDuration
                self?.hud.animator().alphaValue = 0
            }
        }
        infoFadeOut = fadeOut
        DispatchQueue.main.asyncAfter(deadline: .now() + Self.infoShownFor, execute: fadeOut)
    }

    /// The line stays above MilkDrop, GOOM and AVS, which come and go as subviews
    public override func didAddSubview(_ subview: NSView) {
        super.didAddSubview(subview)
        if subview !== hud, hud.superview === self { addSubview(hud, positioned: .above, relativeTo: nil) }
    }

    private func syncMilkdrop(closing: Bool = false) {
        if currentPreset == .milkdrop && !closing {
            guard isOnScreen, !milkdropStarted else { return }
            milkdropStarted = true
            if let view = MilkdropView(studioFrame: bounds) {
                view.isOnScreen = true
                addSubview(view)
                milkdropView = view
                view.onPresetsChanged = { [weak self] in
                    self?.updateAnimation()
                    self?.updateInfo()
                }
            }
            updateInfo()
        } else {
            milkdropView?.shutdown()
            milkdropView?.removeFromSuperview()
            milkdropView = nil
            milkdropStarted = false
        }
    }

    public override func layout() {
        super.layout()
        layoutInfo()
    }

    func applyMilkdropPreset(at row: Int) {
        milkdropView?.selectPreset(at: row, smooth: false)
        updateAnimation()
        updateInfo()
    }

    private func syncGoom(closing: Bool = false) {
        if currentPreset == .goom && !closing {
            if let goomView {
                goomView.setVisible(isOnScreen)
                return
            }
            guard isOnScreen else { return }
            let view = GoomView(frame: bounds)
            addSubview(view)
            view.setVisible(true)
            goomView = view
            let insets = GenWindowFrameView.insets
            window?.contentMinSize = NSSize(width: CGFloat(GoomOptions.widths.lowerBound) + insets.left + insets.right,
                                           height: CGFloat(GoomOptions.heights.lowerBound) + insets.top + insets.bottom)
        } else if let view = goomView {
            view.removeFromSuperview()
            goomView = nil
            window?.contentMinSize = RetroVisualizerWindow.studioMinimumSize
        }
    }
    
    // Audio Data
    public var spectrum: [Float] = Array(repeating: 0.0, count: 64)
    public var waveform: [Float] = Array(repeating: 0.0, count: 128)
    
    // Peak tracking
    var peakHeights: [Float] = Array(repeating: 0.0, count: 64)
    private var peakVelocity: [Float] = Array(repeating: 0.0, count: 64)
    
    // Display link / Animation Timer
    private var displayTimer: Timer?
    private var lastFrameTime: TimeInterval = Date().timeIntervalSince1970
    private var fpsCounter: Int = 0
    private var currentFPS: Int = 60
    private var fpsTimer: TimeInterval = 0
    
    // Matrix Rain State
    struct MatrixDrop {
        var x: CGFloat
        var y: CGFloat
        var speed: CGFloat
        var chars: [Character]
    }
    var matrixDrops: [MatrixDrop] = []
    
    // Solar Orb Particles
    struct SolarParticle {
        var angle: CGFloat
        var distance: CGFloat
        var speed: CGFloat
        var size: CGFloat
        var alpha: CGFloat
    }
    var solarParticles: [SolarParticle] = []
    
    // HUD overlay state
    
    // Actions
    public var onExit: (() -> Void)?
    public var onToggleFullScreen: (() -> Void)?
    var onPresetChanged: ((StudioVisualizerPreset) -> Void)?
    
    // MARK: - Lifecycle
    public override init(frame frameRect: NSRect) {
        super.init(frame: frameRect)
        wantsLayer = true
        layer?.backgroundColor = NSColor.black.cgColor
        setupTrackingArea()
        infoLabel.font = .monospacedSystemFont(ofSize: 11, weight: .medium)
        infoLabel.textColor = .white
        infoLabel.lineBreakMode = .byTruncatingTail
        infoLabel.alignment = .right
        for label in [infoLabel, trackLabel] {
            label.drawsBackground = true
            label.backgroundColor = NSColor.black.withAlphaComponent(0.55)
            hud.addSubview(label)
        }
        trackLabel.maximumNumberOfLines = 4
        hud.alphaValue = 0
        addSubview(hud)
        initMatrixDrops()
        initSolarParticles()
    }
    
    public required init?(coder: NSCoder) {
        fatalError("init(coder:) has not been implemented")
    }
    
    deinit {
        displayTimer?.invalidate()
    }
    
    public override var acceptsFirstResponder: Bool { true }
    
    private func setupTrackingArea() {
        let area = NSTrackingArea(
            rect: bounds,
            options: [.mouseMoved, .activeAlways, .inVisibleRect],
            owner: self,
            userInfo: nil
        )
        addTrackingArea(area)
    }
    
    func setActivity(visible: Bool, playing: Bool) {
        let opened = visible && !isOnScreen
        isOnScreen = visible
        isPlaying = playing
        syncMilkdrop()
        syncGoom()
        syncAVS()
        milkdropView?.isOnScreen = visible
        if !visible || !playing { milkdropView?.stopPresetClock() }
        updateAnimation()
        updateInfo(show: opened)
    }

    func updateAnimation() {
        let milkdrop = currentPreset == .milkdrop
        let canRenderMilkdrop = milkdropView.map { !$0.initializationFailed } ?? false
        VisualizerPCMFeed.setActive(isOnScreen && isPlaying && (goomView != nil || avsView != nil || isScrolling || (milkdrop && canRenderMilkdrop)))
        let previewing = milkdropView.map { Date() < $0.renderUntil } ?? false
        // AVS freezes on pause, as the other visualizers: no frames, no CPU
        guard isOnScreen && (!milkdrop || (canRenderMilkdrop && (isPlaying || previewing))) && (avsView == nil || isPlaying) else {
            displayTimer?.invalidate()
            displayTimer = nil
            updateInfo()
            return
        }
        let goomLimit = currentPreset == .goom ? PersistenceManager.shared.state.goomOptions.frameLimit : 60
        let fps = goomLimit == 0 ? window?.screen?.maximumFramesPerSecond ?? 60 : goomLimit
        let interval = 1.0 / Double(max(1, fps))
        guard displayTimer?.timeInterval != interval else { return }
        displayTimer?.invalidate()
        lastFrameTime = Date().timeIntervalSince1970
        // .common: the default mode pauses while another window is being dragged (event tracking), and the picture froze
        let timer = Timer(timeInterval: interval, repeats: true) { [weak self] _ in
            self?.renderTick()
        }
        RunLoop.main.add(timer, forMode: .common)
        displayTimer = timer
    }
    
    func closeVisualization() {
        isOnScreen = false
        syncMilkdrop(closing: true)
        syncGoom(closing: true)
        syncAVS(closing: true)
        updateAnimation()
    }

    // A drag moves the window (the window has no title bar to grab)
    var mouseDownEvent: NSEvent?
    /// The window being moved by this drag, with the same magnetic docking as its frame's title bar
    var draggedWindow: WinampWindow?

    /// Colors of the shown one (the spectrogram and the waveform keep their own) and the shared scroll speed
    /// What is shown is the selected vis plug-in, as Preferences ▸ Visualization lists them, and the Studio opens on it again
    private func rememberPreset() {
        var state = PersistenceManager.shared.state
        state.studioPreset = currentPreset
        if currentPreset.isBuiltIn { state.studioBuiltIn = currentPreset }
        state.goomPluginSelected = currentPreset == .goom
        state.avsPluginSelected = currentPreset == .avs
        PersistenceManager.shared.state = state
        PersistenceManager.shared.scheduleSave()
    }

    func addScrollingItems(to menu: NSMenu) {
        let state = PersistenceManager.shared.state
        let current = currentPreset == .spectrogram ? state.spectrogramPalette : state.waveformPalette
        let colors = NSMenu()
        for palette in VisualizerPalette.allCases {
            let item = NSMenuItem(title: palette.title, action: #selector(chooseScrollingPalette(_:)), keyEquivalent: "")
            item.target = self
            item.tag = palette.rawValue
            item.state = palette == current ? .on : .off
            colors.addItem(item)
        }
        let colorsItem = NSMenuItem(title: "Colors", action: nil, keyEquivalent: "")
        colorsItem.submenu = colors
        menu.addItem(.separator())
        menu.addItem(colorsItem)
        menu.addItem(.separator())
        for speed in ScrollSpeed.allCases {
            let item = NSMenuItem(title: speed.title, action: #selector(chooseScrollSpeed(_:)), keyEquivalent: "")
            item.target = self
            item.tag = speed.rawValue
            item.state = speed == state.scrollSpeed ? .on : .off
            menu.addItem(item)
        }
    }

    @objc private func chooseScrollingPalette(_ item: NSMenuItem) {
        let palette = VisualizerPalette(rawValue: item.tag) ?? .classic
        if currentPreset == .spectrogram {
            PersistenceManager.shared.state.spectrogramPalette = palette
        } else {
            PersistenceManager.shared.state.waveformPalette = palette
        }
        PersistenceManager.shared.scheduleSave()
        needsDisplay = true
    }

    @objc private func chooseScrollSpeed(_ item: NSMenuItem) {
        let speed = ScrollSpeed(rawValue: item.tag) ?? .normal
        PersistenceManager.shared.state.scrollSpeed = speed
        PersistenceManager.shared.scheduleSave()
        spectrogram.setSpeed(speed)
        scrollingWaveform.setSpeed(speed)
        needsDisplay = true
    }
    
    func triggerHUD() {
        updateInfo(show: true)
        needsDisplay = true
    }
    
    // MARK: - Update Tick
    private func renderTick() {
        infoTick += 1
        if infoTick % 30 == 0 { updateInfo() }
        if let avsView {
            avsView.renderFrame(playing: isPlaying)
            if isPlaying { switchAVSPresetIfDue() }
            return
        }
        if let goomView {
            goomView.renderFrame(playing: isPlaying)
            return
        }
        if currentPreset == .milkdrop, let milkdropView {
            guard !milkdropView.initializationFailed && (isPlaying || Date() < milkdropView.renderUntil) else {
                updateAnimation()
                return
            }
            milkdropView.renderFrame(playing: isPlaying)
            return
        }
        let now = Date().timeIntervalSince1970
        let delta = now - lastFrameTime
        lastFrameTime = now
        
        // FPS calculation
        fpsCounter += 1
        fpsTimer += delta
        if fpsTimer >= 1.0 {
            currentFPS = fpsCounter
            fpsCounter = 0
            fpsTimer = 0
        }
        
        // Update peak physics
        for i in 0..<min(spectrum.count, peakHeights.count) {
            let val = spectrum[i]
            if val >= peakHeights[i] {
                peakHeights[i] = val
                peakVelocity[i] = 0.0
            } else {
                peakVelocity[i] += 0.003 // Gravity
                peakHeights[i] = max(0.0, peakHeights[i] - peakVelocity[i])
            }
        }
        
        // Update matrix rain
        let h = bounds.height
        for i in 0..<matrixDrops.count {
            matrixDrops[i].y -= matrixDrops[i].speed
            if matrixDrops[i].y < -200 {
                matrixDrops[i].y = h + CGFloat.random(in: 20...100)
                matrixDrops[i].speed = CGFloat.random(in: 4...12)
            }
        }
        
        if currentPreset == .spectrogram { spectrogram.advance(playing: isPlaying) }
        if currentPreset == .waveform { scrollingWaveform.advance(playing: isPlaying) }

        // Update solar orb particles
        for i in 0..<solarParticles.count {
            solarParticles[i].angle += solarParticles[i].speed * 0.015
        }
        
        needsDisplay = true
    }
}

/// The hints' layer: it never takes the clicks and drags meant for the visualizer under it
private final class PassThroughView: NSView {
    override func hitTest(_ point: NSPoint) -> NSView? { nil }
}
