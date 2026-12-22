import Cocoa

/// A plug-in's skinned window (`window.skin`, `PluginSkin`): the background and its controls at the plug-in's current
/// settings. Sliders drag (the wheel steps them), toggles and choices act on release inside, close hides the window,
/// and anywhere else moves it with the player's docking.
final class PluginSkinView: WinampControlView {
    private enum Constants {
        /// Wheel notches from one end of a slider to the other
        static let wheelStepsPerRange = 20
        /// A trackpad's precise deltas are points, a mouse's are notches
        static let preciseDeltaPerNotch: CGFloat = 10
    }

    /// Its controls move and hide as the plug-in says (`skin_set`)
    private(set) var skin: PluginSkin
    private let settings: [PluginManager.GeneralSetting]
    private let values: () -> [String: PluginSettingValue]
    var onChange: ((_ key: String, _ value: PluginSettingValue) -> Void)?
    var onClose: (() -> Void)?
    /// A `button` control clicked: its id
    var onButton: ((_ id: String) -> Void)?

    /// What the plug-in put in its `text` controls (`skin_text`), by id
    private var texts: [String: String] = [:]
    /// The control the mouse holds (drawn pressed)
    private var pressed: Int? { didSet { if oldValue != pressed { needsDisplay = true } } }
    private var wheelRemainder: CGFloat = 0
    private var tipTrackingArea: NSTrackingArea?
    private lazy var accessibilityElements: [PluginSkinAccessibilityElement] = skin.controls.indices.map {
        PluginSkinAccessibilityElement(view: self, index: $0)
    }

    init(skin: PluginSkin, settings: [PluginManager.GeneralSetting], values: @escaping () -> [String: PluginSettingValue]) {
        self.skin = skin
        self.settings = settings
        self.values = values
        super.init(frame: CGRect(origin: .zero, size: skin.size))
        setAccessibilityElement(true)
        setAccessibilityRole(.group)
        setAccessibilityLabel(skin.title)
    }

    required init?(coder: NSCoder) { fatalError("init(coder:) has not been implemented") }

    func setText(_ text: String, id: String) {
        texts[id] = text
        needsDisplay = true
        if let index = skin.controls.firstIndex(where: { $0.text?.id == id }) {
            NSAccessibility.post(element: accessibilityElements[index], notification: .valueChanged)
        }
    }

    fileprivate func text(_ control: PluginSkin.Control) -> String {
        guard let style = control.text else { return "" }
        return texts[style.id] ?? style.initial
    }

    /// `skin_set`, checked by the host: a control moved (its size stays), shown or hidden, turned on or off, a bar's level,
    /// an image's picture (`clearPicture` takes it away), a tooltip (empty takes it away; `tipsChanged` then shows it)
    func set(_ index: Int, origin: CGPoint?, visible: Bool?, enabled: Bool?, level: Double? = nil, picture: CGImage? = nil,
             clearPicture: Bool = false, tip: String? = nil) {
        if let tip {
            skin.controls[index].tip = tip.isEmpty ? nil : tip
            accessibilityElements[index].setAccessibilityHelp(skin.controls[index].tip)
        }
        if let origin { skin.controls[index].rect.origin = origin }
        if let visible { skin.controls[index].visible = visible }
        if let enabled { skin.controls[index].enabled = enabled }
        if let level { skin.controls[index].level = min(1, max(0, level)) }
        if let picture { skin.controls[index].picture = picture } else if clearPicture { skin.controls[index].picture = nil }
        accessibilityElements[index].setAccessibilityFrameInParentSpace(skin.controls[index].rect)
        needsDisplay = true
    }

    /// The tooltip of the control under `point`: the topmost shown one with a `tip`
    func tip(at point: CGPoint) -> String? {
        skin.controls.last { $0.visible && $0.tip != nil && $0.rect.contains(point) }?.tip
    }

    /// After `skin_set` moved, hid or retitled controls: the tooltip under the mouse follows, once for the whole line
    func tipsChanged() {
        guard let window, CursorToolTip.shared.owner === self else { return }
        showTip(at: convert(window.mouseLocationOutsideOfEventStream, from: nil))
    }

    private func showTip(at point: CGPoint) {
        if let tip = tip(at: point) { CursorToolTip.shared.show(tip, for: self) } else { CursorToolTip.shared.hide(for: self) }
    }

    // MARK: Tooltip: the system's waits a second and stays put; this one comes quickly and follows the cursor

    override func updateTrackingAreas() {
        super.updateTrackingAreas()
        if let tipTrackingArea { removeTrackingArea(tipTrackingArea) }
        let area = NSTrackingArea(rect: .zero, options: [.mouseMoved, .mouseEnteredAndExited, .activeAlways, .inVisibleRect], owner: self)
        addTrackingArea(area)
        tipTrackingArea = area
    }

    override func mouseMoved(with event: NSEvent) { showTip(at: convert(event.locationInWindow, from: nil)) }
    override func mouseExited(with event: NSEvent) { CursorToolTip.shared.hide(for: self, now: true) }
    override func viewWillMove(toWindow newWindow: NSWindow?) {
        super.viewWillMove(toWindow: newWindow)
        CursorToolTip.shared.hide(for: self, now: true)
    }

    func settingsChanged() {
        needsDisplay = true
        accessibilityElements.forEach { NSAccessibility.post(element: $0, notification: .valueChanged) }
    }

    // MARK: Values

    fileprivate func setting(_ control: PluginSkin.Control) -> PluginManager.GeneralSetting? {
        settings.first { $0.key == control.setting }
    }

    fileprivate func fraction(_ control: PluginSkin.Control) -> Double {
        guard let range = setting(control)?.range, range.upperBound > range.lowerBound,
              case .int(let value)? = control.setting.flatMap({ values()[$0] }) else { return 0 }
        return Double(value - range.lowerBound) / Double(range.upperBound - range.lowerBound)
    }

    fileprivate func isOn(_ control: PluginSkin.Control) -> Bool {
        switch control.setting.flatMap({ values()[$0] }) {
        case .bool(let value)?: value
        case .string(let value)?: value == control.value
        default: false
        }
    }

    fileprivate func setSlider(_ control: PluginSkin.Control, fraction: Double) {
        guard let key = control.setting, let range = setting(control)?.range else { return }
        let value = range.lowerBound + Int((min(1, max(0, fraction)) * Double(range.upperBound - range.lowerBound)).rounded())
        guard values()[key] != .int(value) else { return }
        onChange?(key, .int(value))
        needsDisplay = true
    }

    /// One slider step (a wheel notch, VoiceOver's increment) up or down
    fileprivate func step(_ control: PluginSkin.Control, by steps: Int) {
        guard control.enabled, let range = setting(control)?.range, range.upperBound > range.lowerBound else { return }
        let size = range.upperBound - range.lowerBound
        let unit = Double(max(1, size / Constants.wheelStepsPerRange)) / Double(size)
        setSlider(control, fraction: fraction(control) + Double(steps) * unit)
    }

    fileprivate func activate(_ index: Int) {
        let control = skin.controls[index]
        guard control.enabled else { return }
        switch control.kind {
        case .toggle: if let key = control.setting { onChange?(key, .bool(!isOn(control))) }
        case .choice: if let key = control.setting, let value = control.value { onChange?(key, .string(value)) }
        case .close: onClose?()
        case .button: if let id = control.id { onButton?(id) }
        case .slider, .text, .bar, .image: return
        }
        needsDisplay = true
    }

    // MARK: Drawing

    override func draw(_ dirtyRect: NSRect) {
        guard let ctx = NSGraphicsContext.current?.cgContext else { return }
        if let background = skin.sprite(skin.background) { ctx.drawSkinImage(background, in: bounds) }
        if let title = skin.titleInactive, !drawsActiveTitleBar { draw(title, in: CGRect(origin: .zero, size: title.size), ctx) }
        for (index, control) in skin.controls.enumerated() where control.visible && control.rect.intersects(dirtyRect) {
            let held = pressed == index
            switch control.kind {
            case .slider:
                let thumb = control.thumbRect(fraction: fraction(control))
                if let track = control.track { draw(track, in: control.rect, ctx) }
                if let fill = control.fill { drawFill(fill, of: control, upTo: control.isVertical ? thumb.midY : thumb.midX, in: ctx) }
                if let sprite = (held ? control.pressed : nil) ?? control.sprite { draw(sprite, in: thumb, ctx) }
            case .bar:
                if let track = control.track { draw(track, in: control.rect, ctx) }
                let rect = control.rect, level = CGFloat(control.level)
                if let fill = control.fill {
                    drawFill(fill, of: control, upTo: control.isVertical ? rect.maxY - level * rect.height : rect.minX + level * rect.width, in: ctx)
                }
            case .image:
                if let picture = control.picture { drawPicture(picture, in: control.rect, ctx) }
            case .toggle where !control.enabled, .choice where !control.enabled, .button where !control.enabled:
                if let sprite = control.disabled { draw(sprite, in: control.rect, ctx) }
            case .toggle, .choice:
                if let sprite = (held ? control.pressed : nil) ?? (isOn(control) ? control.sprite : nil) { draw(sprite, in: control.rect, ctx) }
            case .close, .button:
                if held, let sprite = control.pressed { draw(sprite, in: control.rect, ctx) }
            case .text:
                if let style = control.text { drawText(text(control), style: style, in: control.rect) }
            }
        }
    }

    /// One line, vertically centred, cut short with an ellipsis when it doesn't fit
    private func drawText(_ string: String, style: PluginSkin.TextStyle, in rect: CGRect) {
        guard !string.isEmpty else { return }
        let paragraph = NSMutableParagraphStyle()
        paragraph.alignment = style.alignment.textAlignment
        paragraph.lineBreakMode = .byTruncatingTail
        let font = NSFont.systemFont(ofSize: style.size, weight: style.bold ? .bold : .regular)
        let text = NSAttributedString(string: string, attributes: [.font: font, .paragraphStyle: paragraph,
                                                                   .foregroundColor: NSColor(cgColor: style.color) ?? .white])
        let height = ceil(text.size().height)
        text.draw(with: CGRect(x: rect.minX, y: rect.midY - height / 2, width: rect.width, height: height),
                  options: [.usesLineFragmentOrigin, .truncatesLastVisibleLine])
    }

    /// The lit track from the low end up to `edge` (a slider's thumb middle, a bar's level): y when vertical, else x
    private func drawFill(_ fill: CGRect, of control: PluginSkin.Control, upTo edge: CGFloat, in ctx: CGContext) {
        let rect = control.rect
        if control.isVertical {
            let top = edge.rounded()
            guard top < rect.maxY else { return }
            draw(CGRect(x: fill.minX, y: fill.minY + top - rect.minY, width: fill.width, height: rect.maxY - top),
                 in: CGRect(x: rect.minX, y: top, width: rect.width, height: rect.maxY - top), ctx)
        } else {
            let right = edge.rounded()
            guard right > rect.minX else { return }
            draw(CGRect(x: fill.minX, y: fill.minY, width: right - rect.minX, height: fill.height),
                 in: CGRect(x: rect.minX, y: rect.minY, width: right - rect.minX, height: rect.height), ctx)
        }
    }

    /// Filling the frame, cut to it (a cover that isn't square loses its sides, not its proportions)
    private func drawPicture(_ picture: CGImage, in rect: CGRect, _ ctx: CGContext) {
        let scale = max(rect.width / CGFloat(picture.width), rect.height / CGFloat(picture.height))
        let size = CGSize(width: CGFloat(picture.width) * scale, height: CGFloat(picture.height) * scale)
        ctx.saveGState()
        ctx.clip(to: rect)
        ctx.interpolationQuality = .high
        ctx.drawSkinImage(picture, in: CGRect(x: rect.midX - size.width / 2, y: rect.midY - size.height / 2, width: size.width, height: size.height))
        ctx.restoreGState()
    }

    private func draw(_ sprite: CGRect, in rect: CGRect, _ ctx: CGContext) {
        if let image = skin.sprite(sprite) { ctx.drawSkinImage(image, in: rect) }
    }

    // MARK: Mouse

    override func mouseDown(with event: NSEvent) {
        CursorToolTip.shared.hide(for: self, now: true)
        guard let win = window else { return }
        let point = convert(event.locationInWindow, from: nil)
        guard let index = skin.control(at: point) else {
            if let dockable = win as? WinampWindow {
                dockable.startWindowDrag(with: event)
                trackWindowDrag(with: event, in: dockable)
            } else {
                win.performDrag(with: event)
            }
            return
        }
        let control = skin.controls[index]
        guard control.enabled else { return }
        pressed = index
        defer { pressed = nil }
        if control.kind == .slider {
            let current = fraction(control)
            let grab = control.grab(at: point, fraction: current)
            // On the thumb a click alone changes nothing (its place is rounded to whole points); on the track it jumps
            if !control.thumbRect(fraction: current).contains(point) { setSlider(control, fraction: control.fraction(at: point, grab: grab)) }
            while let next = win.nextEvent(matching: [.leftMouseDragged, .leftMouseUp]), next.type == .leftMouseDragged {
                setSlider(control, fraction: control.fraction(at: convert(next.locationInWindow, from: nil), grab: grab))
            }
            return
        }
        var inside = true
        while let next = win.nextEvent(matching: [.leftMouseDragged, .leftMouseUp]) {
            inside = control.rect.contains(convert(next.locationInWindow, from: nil))
            pressed = inside ? index : nil
            if next.type == .leftMouseUp { break }
        }
        if inside { activate(index) }
    }

    override func scrollWheel(with event: NSEvent) {
        guard let index = skin.control(at: convert(event.locationInWindow, from: nil)), skin.controls[index].kind == .slider else {
            return super.scrollWheel(with: event)
        }
        wheelRemainder += event.hasPreciseScrollingDeltas ? event.scrollingDeltaY / Constants.preciseDeltaPerNotch : event.scrollingDeltaY
        let steps = Int(wheelRemainder)
        guard steps != 0 else { return }
        wheelRemainder -= CGFloat(steps)
        step(skin.controls[index], by: steps)
    }

    // MARK: Accessibility

    override func accessibilityChildren() -> [Any]? { accessibilityElements.filter { $0.isShown } }
}

/// A skinned window's tooltip: in a moment under the cursor, then along with it; across a gap between controls it waits
/// a little before it goes, so a sweep over a chart's columns doesn't flicker
final class CursorToolTip {
    static let shared = CursorToolTip()
    private enum Constants {
        static let delay: TimeInterval = 0.3
        static let grace: TimeInterval = 0.15
        /// Below and to the right of the arrow, as the system's
        static let offset = CGSize(width: 10, height: 22)
        static let padding = CGSize(width: 6, height: 3)
        static let cornerRadius: CGFloat = 4
    }

    private(set) weak var owner: NSView?
    /// The first show, after `delay` (moving on the control doesn't put it off), and the close after `grace`
    private var showing: DispatchWorkItem?
    private var closing: DispatchWorkItem?
    private let label = NSTextField(labelWithString: "")
    private lazy var panel: NSPanel = {
        let panel = NSPanel(contentRect: .zero, styleMask: [.borderless, .nonactivatingPanel], backing: .buffered, defer: true)
        panel.level = .popUpMenu
        panel.ignoresMouseEvents = true
        panel.isOpaque = false
        panel.backgroundColor = .clear
        panel.hasShadow = true
        let effect = NSVisualEffectView()
        effect.material = .toolTip
        effect.state = .active
        effect.wantsLayer = true
        effect.layer?.cornerRadius = Constants.cornerRadius
        label.font = .toolTipsFont(ofSize: 0)
        label.textColor = .labelColor
        effect.addSubview(label)
        panel.contentView = effect
        return panel
    }()

    func show(_ text: String, for view: NSView) {
        closing?.cancel()
        closing = nil
        owner = view
        label.stringValue = text
        label.sizeToFit()
        label.setFrameOrigin(NSPoint(x: Constants.padding.width, y: Constants.padding.height))
        panel.setContentSize(NSSize(width: label.frame.width + 2 * Constants.padding.width,
                                    height: label.frame.height + 2 * Constants.padding.height))
        if panel.isVisible { return follow() }
        if showing == nil { showing = later(Constants.delay) { [weak self] in self?.showing = nil; self?.follow() } }
    }

    /// Leaving a control waits `grace` (another may come); leaving the window, a click or a closed window: at once
    func hide(for view: NSView, now: Bool = false) {
        guard owner === view else { return }
        showing?.cancel()
        showing = nil
        if now {
            closing?.cancel()
            closing = nil
            close()
        } else if closing == nil {
            closing = later(Constants.grace) { [weak self] in self?.closing = nil; self?.close() }
        }
    }

    private func follow() {
        let mouse = NSEvent.mouseLocation
        var origin = NSPoint(x: mouse.x + Constants.offset.width, y: mouse.y - Constants.offset.height - panel.frame.height)
        if let screen = NSScreen.screens.first(where: { $0.frame.contains(mouse) })?.visibleFrame {
            origin.x = min(origin.x, screen.maxX - panel.frame.width)
            if origin.y < screen.minY { origin.y = mouse.y + Constants.offset.width }
        }
        panel.setFrameOrigin(origin)
        panel.orderFrontRegardless()
    }

    private func close() {
        owner = nil
        panel.orderOut(nil)
    }

    private func later(_ delay: TimeInterval, _ work: @escaping () -> Void) -> DispatchWorkItem {
        let item = DispatchWorkItem(block: work)
        DispatchQueue.main.asyncAfter(deadline: .now() + delay, execute: item)
        return item
    }
}

/// A skinned control as VoiceOver sees it: slider (value, increment / decrement), check box or button
private final class PluginSkinAccessibilityElement: NSAccessibilityElement {
    private weak var view: PluginSkinView?
    private let index: Int

    init(view: PluginSkinView, index: Int) {
        self.view = view
        self.index = index
        super.init()
        let control = view.skin.controls[index]
        setAccessibilityParent(view)
        setAccessibilityFrameInParentSpace(control.rect)
        let title = view.setting(control)?.title ?? control.setting ?? ""
        switch control.kind {
        case .slider: setAccessibilityRole(.slider); setAccessibilityLabel(title)
        case .toggle: setAccessibilityRole(.checkBox); setAccessibilityLabel(title)
        case .choice: setAccessibilityRole(.radioButton); setAccessibilityLabel("\(title): \(control.value ?? "")")
        case .close: setAccessibilityRole(.button); setAccessibilityLabel("Close")
        case .text: setAccessibilityRole(.staticText)
        case .bar: setAccessibilityRole(.levelIndicator)
        case .image: setAccessibilityRole(.image)
        case .button: setAccessibilityRole(.button); setAccessibilityLabel(control.title ?? control.id ?? "")
        }
    }

    private var control: PluginSkin.Control? { view?.skin.controls[index] }

    override func accessibilityValue() -> Any? {
        guard let view, let control else { return nil }
        switch control.kind {
        case .slider: return Int((view.fraction(control) * 100).rounded())
        case .bar: return Int((control.level * 100).rounded())
        case .toggle, .choice: return view.isOn(control) ? 1 : 0
        case .text: return view.text(control)
        case .close, .image, .button: return nil
        }
    }

    var isShown: Bool { control?.visible ?? false }
    override func isAccessibilityEnabled() -> Bool { control?.enabled ?? false }
    override func accessibilityPerformIncrement() -> Bool { step(1) }
    override func accessibilityPerformDecrement() -> Bool { step(-1) }

    override func accessibilityPerformPress() -> Bool {
        guard let view, let control, control.kind.isInteractive, control.kind != .slider else { return false }
        view.activate(index)
        return true
    }

    private func step(_ steps: Int) -> Bool {
        guard let view, let control, control.kind == .slider else { return false }
        view.step(control, by: steps)
        return true
    }
}
