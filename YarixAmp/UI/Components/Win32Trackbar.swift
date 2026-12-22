import SwiftUI
import AppKit

// MARK: - Win32 vertical trackbar with tick marks (TBS_VERT | TBS_AUTOTICKS)
/// Integer positions 0..<count, top to bottom, like Winamp's File icon / Playlist icon sliders.
/// AppKit-backed (mouseDown tracking loop) so press-and-drag is reliable inside dialogs.
public struct Win32VerticalTickSlider: NSViewRepresentable {
    @Binding public var position: Int
    public let count: Int
    public var height: CGFloat = 76
    /// Called once when the drag / click ends (expensive work belongs here, not in `position`'s setter)
    public var onCommit: (() -> Void)?
    @Environment(\.isEnabled) private var isEnabled

    public init(position: Binding<Int>, count: Int, height: CGFloat = 76, onCommit: (() -> Void)? = nil) {
        self._position = position
        self.count = max(1, count)
        self.height = height
        self.onCommit = onCommit
    }

    public func makeNSView(context: Context) -> Win32VerticalTickSliderView {
        Win32VerticalTickSliderView(frame: NSRect(x: 0, y: 0, width: Win32VerticalTickSliderView.width, height: height))
    }

    public func updateNSView(_ view: Win32VerticalTickSliderView, context: Context) {
        view.count = count
        view.position = position
        view.isEnabled = isEnabled
        view.onChange = { newValue in if newValue != position { position = newValue } }
        view.onCommit = onCommit
    }

    public func sizeThatFits(_ proposal: ProposedViewSize, nsView: Win32VerticalTickSliderView, context: Context) -> CGSize? {
        CGSize(width: Win32VerticalTickSliderView.width, height: height)
    }
}

public final class Win32VerticalTickSliderView: NSView {
    static let width: CGFloat = 28
    private let thumbWidth: CGFloat = 20
    private let thumbHeight: CGFloat = 10

    var count = 10 { didSet { needsDisplay = true } }
    var position = 0 { didSet { if oldValue != position { needsDisplay = true } } }
    var isEnabled = true { didSet { needsDisplay = true } }
    var onChange: ((Int) -> Void)?
    var onCommit: (() -> Void)?

    public override var isFlipped: Bool { true }
    public override var mouseDownCanMoveWindow: Bool { false }
    public override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }

    private var step: CGFloat { count > 1 ? (bounds.height - thumbHeight) / CGFloat(count - 1) : 0 }

    private func position(at point: NSPoint) -> Int {
        guard count > 1, step > 0 else { return 0 }
        return min(count - 1, max(0, Int(((point.y - thumbHeight / 2) / step).rounded())))
    }

    public override func mouseDown(with event: NSEvent) {
        guard isEnabled else { return }
        func track(_ e: NSEvent) {
            let p = position(at: convert(e.locationInWindow, from: nil))
            if p != position {
                position = p
                onChange?(p)
            }
        }
        track(event)
        // Standard AppKit tracking loop: follow the mouse until the button is released
        while let next = window?.nextEvent(matching: [.leftMouseDragged, .leftMouseUp]) {
            track(next)
            if next.type == .leftMouseUp { break }
        }
        onCommit?()
    }

    public override func draw(_ dirtyRect: NSRect) {
        let light = NSColor.white, shadow = NSColor(white: 128 / 255, alpha: 1), dark = NSColor(white: 64 / 255, alpha: 1)
        let face = NSColor(red: 212 / 255, green: 208 / 255, blue: 200 / 255, alpha: 1)
        let alpha: CGFloat = isEnabled ? 1 : 0.5

        // Sunken channel
        let channel = NSRect(x: thumbWidth / 2 - 2, y: 2, width: 4, height: bounds.height - 4)
        NSColor.white.withAlphaComponent(alpha).setFill(); channel.fill()
        shadow.withAlphaComponent(alpha).setFill()
        NSRect(x: channel.minX, y: channel.minY, width: channel.width, height: 1).fill()
        NSRect(x: channel.minX, y: channel.minY, width: 1, height: channel.height).fill()
        light.setFill()
        NSRect(x: channel.minX, y: channel.maxY - 1, width: channel.width, height: 1).fill()
        NSRect(x: channel.maxX - 1, y: channel.minY, width: 1, height: channel.height).fill()

        // Ticks
        NSColor.black.withAlphaComponent(alpha).setFill()
        for i in 0..<count {
            NSRect(x: thumbWidth + 3, y: (thumbHeight / 2 + CGFloat(i) * step).rounded(.down), width: 3, height: 1).fill()
        }

        // Raised thumb pointing at the ticks
        let y = (CGFloat(position) * step).rounded(.down)
        let tip = thumbWidth - 5
        let outline = NSBezierPath()
        outline.move(to: NSPoint(x: 0, y: y))
        outline.line(to: NSPoint(x: tip, y: y))
        outline.line(to: NSPoint(x: thumbWidth, y: y + thumbHeight / 2))
        outline.line(to: NSPoint(x: tip, y: y + thumbHeight))
        outline.line(to: NSPoint(x: 0, y: y + thumbHeight))
        outline.close()
        face.setFill(); outline.fill()
        let highlight = NSBezierPath()
        highlight.move(to: NSPoint(x: 0.5, y: y + thumbHeight - 0.5))
        highlight.line(to: NSPoint(x: 0.5, y: y + 0.5))
        highlight.line(to: NSPoint(x: tip, y: y + 0.5))
        highlight.line(to: NSPoint(x: thumbWidth - 0.5, y: y + thumbHeight / 2))
        light.setStroke(); highlight.lineWidth = 1; highlight.stroke()
        let lowlight = NSBezierPath()
        lowlight.move(to: NSPoint(x: 0.5, y: y + thumbHeight - 0.5))
        lowlight.line(to: NSPoint(x: tip, y: y + thumbHeight - 0.5))
        lowlight.line(to: NSPoint(x: thumbWidth - 0.5, y: y + thumbHeight / 2))
        dark.setStroke(); lowlight.lineWidth = 1; lowlight.stroke()
    }
}

// MARK: - Win32 Trackbar (slider)
/// Sunken groove with a raised rectangular thumb, as in Win32 trackbar controls.
public struct Win32Slider: View {
    @Binding public var value: Double
    public let range: ClosedRange<Double>
    public var step: Double
    
    @Environment(\.isEnabled) private var isEnabled
    private let thumbWidth: CGFloat = 11
    private let thumbHeight: CGFloat = 21
    
    public init(value: Binding<Double>, in range: ClosedRange<Double>, step: Double = 0) {
        self._value = value
        self.range = range
        self.step = step
    }
    
    public var body: some View {
        GeometryReader { geo in
            let travel = max(1, geo.size.width - thumbWidth)
            let span = range.upperBound - range.lowerBound
            let fraction = span > 0 ? (value - range.lowerBound) / span : 0
            ZStack(alignment: .leading) {
                Rectangle()
                    .fill(Color.white)
                    .frame(height: 4)
                    .win32Sunken()
                    .padding(.horizontal, thumbWidth / 2)
                Rectangle()
                    .fill(Win32Colors.dialogBg)
                    .frame(width: thumbWidth, height: thumbHeight)
                    .win32Raised()
                    .offset(x: CGFloat(fraction) * travel)
            }
            .frame(height: geo.size.height)
            .contentShape(Rectangle())
            .gesture(DragGesture(minimumDistance: 0).onChanged { drag in
                guard isEnabled, span > 0 else { return }
                let f = min(1, max(0, Double((drag.location.x - thumbWidth / 2) / travel)))
                var newValue = range.lowerBound + f * span
                if step > 0 {
                    newValue = (newValue / step).rounded() * step
                }
                value = min(range.upperBound, max(range.lowerBound, newValue))
            })
        }
        .frame(height: thumbHeight)
        .opacity(isEnabled ? 1 : 0.6)
    }
}
