import SwiftUI
import AppKit

// MARK: - Win32 Classic Theme Colors
public enum Win32Colors {
    public static let dialogBg = Color(red: 212/255, green: 208/255, blue: 200/255) // #D4D0C8
    public static let windowBg = Color.white
    public static let borderLight = Color.white
    public static let borderShadow = Color(red: 128/255, green: 128/255, blue: 128/255) // #808080
    public static let borderDark = Color(red: 64/255, green: 64/255, blue: 64/255) // #404040
    public static let selectionBlue = Color(red: 10/255, green: 36/255, blue: 106/255) // #0A246A
    /// The selected row in every list (tree, plug-ins, skins, dialogs): the accent colour macOS highlights menu items with
    public static let selectionHighlight = Color(nsColor: .controlAccentColor)
    public static let text = Color.black
    public static let secondaryText = Color(white: 0.25)
    public static let textDisabled = Color(red: 128/255, green: 128/255, blue: 128/255)
}

// MARK: - Win32 3D Borders
public struct Win32SunkenBorder: ViewModifier {
    public var cornerRadius: CGFloat = 0
    public var isHidden = false
    public func body(content: Content) -> some View {
        content
            .overlay(
                ZStack {
                    // Top and Left dark shadows
                    VStack(spacing: 0) {
                        Rectangle().fill(Win32Colors.borderShadow).frame(height: 1)
                        Rectangle().fill(Win32Colors.borderDark).frame(height: 1)
                        Spacer()
                    }
                    HStack(spacing: 0) {
                        Rectangle().fill(Win32Colors.borderShadow).frame(width: 1)
                        Rectangle().fill(Win32Colors.borderDark).frame(width: 1)
                        Spacer()
                    }
                    // Bottom and Right highlights
                    VStack(spacing: 0) {
                        Spacer()
                        Rectangle().fill(Win32Colors.dialogBg).frame(height: 1)
                        Rectangle().fill(Win32Colors.borderLight).frame(height: 1)
                    }
                    HStack(spacing: 0) {
                        Spacer()
                        Rectangle().fill(Win32Colors.dialogBg).frame(width: 1)
                        Rectangle().fill(Win32Colors.borderLight).frame(width: 1)
                    }
                }
                .opacity(isHidden ? 0 : 1)
            )
    }
}

public struct Win32RaisedBorder: ViewModifier {
    public var isPressed: Bool = false
    public func body(content: Content) -> some View {
        content
            .overlay(
                ZStack {
                    if isPressed {
                        VStack(spacing: 0) {
                            Rectangle().fill(Win32Colors.borderDark).frame(height: 1)
                            Rectangle().fill(Win32Colors.borderShadow).frame(height: 1)
                            Spacer()
                        }
                        HStack(spacing: 0) {
                            Rectangle().fill(Win32Colors.borderDark).frame(width: 1)
                            Rectangle().fill(Win32Colors.borderShadow).frame(width: 1)
                            Spacer()
                        }
                    } else {
                        // Top and Left highlights (the face-coloured inner line would paint a notch into the white
                        // corner, and the face is that colour anyway)
                        VStack(spacing: 0) {
                            Rectangle().fill(Win32Colors.borderLight).frame(height: 1)
                            Spacer()
                        }
                        HStack(spacing: 0) {
                            Rectangle().fill(Win32Colors.borderLight).frame(width: 1)
                            Spacer()
                        }
                        // Bottom and Right shadows
                        VStack(spacing: 0) {
                            Spacer()
                            Rectangle().fill(Win32Colors.borderShadow).frame(height: 1)
                            Rectangle().fill(Win32Colors.borderDark).frame(height: 1)
                        }
                        HStack(spacing: 0) {
                            Spacer()
                            Rectangle().fill(Win32Colors.borderShadow).frame(width: 1)
                            Rectangle().fill(Win32Colors.borderDark).frame(width: 1)
                        }
                    }
                }
            )
    }
}

public extension View {
    func win32Sunken() -> some View {
        self.modifier(Win32SunkenBorder())
    }
    func win32Raised(isPressed: Bool = false) -> some View {
        self.modifier(Win32RaisedBorder(isPressed: isPressed))
    }
}


// MARK: - Small triangle glyph (◄ ►) drawn as a shape, so both directions have identical size
public struct Win32TriangleIcon: View {
    public enum Direction { case left, right }
    public let direction: Direction
    @Environment(\.isEnabled) private var isEnabled

    public init(_ direction: Direction) {
        self.direction = direction
    }

    public var body: some View {
        Path { path in
            if direction == .left {
                path.move(to: CGPoint(x: 4, y: 0)); path.addLine(to: CGPoint(x: 0, y: 4)); path.addLine(to: CGPoint(x: 4, y: 8))
            } else {
                path.move(to: CGPoint(x: 0, y: 0)); path.addLine(to: CGPoint(x: 4, y: 4)); path.addLine(to: CGPoint(x: 0, y: 8))
            }
            path.closeSubpath()
        }
        .fill(isEnabled ? Win32Colors.text : Win32Colors.textDisabled)
        .frame(width: 4, height: 8)
    }
}

// MARK: - Scroll bars that show only while scrolling
/// With a mouse connected and "Show scroll bars: automatically", macOS keeps every scroll bar on screen; this puts the
/// enclosing scroll view back to the trackpad's overlay bars, shown only while scrolling. Put it on the content inside
/// the ScrollView. macOS resets the style when the pointing device changes, so it is set again then.
private struct OverlayScrollers: NSViewRepresentable {
    func makeNSView(context: Context) -> NSView { Probe() }
    func updateNSView(_ nsView: NSView, context: Context) { (nsView as? Probe)?.apply() }

    final class Probe: NSView {
        private var observer: NSObjectProtocol?
        override func viewDidMoveToWindow() {
            super.viewDidMoveToWindow()
            apply()
            observer = observer ?? NotificationCenter.default.addObserver(forName: NSScroller.preferredScrollerStyleDidChangeNotification,
                                                                          object: nil, queue: .main) { [weak self] _ in
                // After AppKit has set the scroll views to the new style
                DispatchQueue.main.async { self?.apply() }
            }
        }
        func apply() {
            guard let scroll = enclosingScrollView else { return }
            scroll.scrollerStyle = .overlay
            scroll.verticalScrollElasticity = .none
            scroll.horizontalScrollElasticity = .none
        }
        deinit { observer.map(NotificationCenter.default.removeObserver) }
    }
}

public extension View {
    func overlayScrollers() -> some View { background(OverlayScrollers()) }
}
