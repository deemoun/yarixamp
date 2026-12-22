import Cocoa
import Foundation

// MARK: - Skinned Popup Menu Component for Winamp Playlist
public struct SkinnedMenuItem {
    public let normalSlice: SpriteSlice
    public let selectedSlice: SpriteSlice
    public let action: () -> Void
    
    public init(normal: SpriteSlice, selected: SpriteSlice, action: @escaping () -> Void) {
        self.normalSlice = normal
        self.selectedSlice = selected
        self.action = action
    }
}

public class SkinnedPopupMenuView: WinampControlView {
    public let barSlice: SpriteSlice
    public let items: [SkinnedMenuItem]
    public var hoveredIndex: Int? = nil
    public var onClose: (() -> Void)? = nil
    private var mouseMonitor: Any? = nil
    
    public init(bar: SpriteSlice, items: [SkinnedMenuItem], onClose: (() -> Void)? = nil) {
        self.barSlice = bar
        self.items = items
        self.onClose = onClose
        let h = CGFloat(items.count * 18)
        super.init(frame: NSRect(x: 0, y: 0, width: 25, height: h))
        self.wantsLayer = true
    }
    
    public required init?(coder: NSCoder) {
        fatalError("init(coder:) has not been implemented")
    }
    
    deinit {
        if let monitor = mouseMonitor {
            NSEvent.removeMonitor(monitor)
        }
    }
    
    public override func viewDidMoveToWindow() {
        super.viewDidMoveToWindow()
        if window != nil {
            if mouseMonitor == nil {
                mouseMonitor = NSEvent.addLocalMonitorForEvents(matching: [.leftMouseDown, .rightMouseDown]) { [weak self] event in
                    guard let self = self else { return event }
                    let loc = self.convert(event.locationInWindow, from: nil)
                    if !self.bounds.contains(loc) {
                        self.close()
                    }
                    return event
                }
            }
        } else {
            if let monitor = mouseMonitor {
                NSEvent.removeMonitor(monitor)
                mouseMonitor = nil
            }
        }
    }
    
    public func close() {
        if let monitor = mouseMonitor {
            NSEvent.removeMonitor(monitor)
            mouseMonitor = nil
        }
        removeFromSuperview()
        onClose?()
    }
    
    public override func rightMouseDown(with event: NSEvent) {
        close()
    }
    
    public override func updateTrackingAreas() {
        super.updateTrackingAreas()
        for area in trackingAreas {
            removeTrackingArea(area)
        }
        let area = NSTrackingArea(
            rect: bounds,
            options: [.mouseMoved, .mouseEnteredAndExited, .activeInKeyWindow],
            owner: self,
            userInfo: nil
        )
        addTrackingArea(area)
    }
    
    /// The item under a point in this view (the 3 px bar on the left isn't one)
    func itemIndex(at pt: NSPoint) -> Int? {
        let idx = Int(floor(pt.y / 18))
        return idx >= 0 && idx < items.count && pt.x >= 3 && pt.x < bounds.width ? idx : nil
    }

    /// Press on the playlist button and drag (2.95): the item under the mouse lights up, releasing on it runs it;
    /// releasing on the button keeps the menu open for a click, anywhere else closes it
    func track(_ event: NSEvent, from button: NSView) {
        let index = itemIndex(at: convert(event.locationInWindow, from: nil))
        if event.type == .leftMouseDragged {
            if hoveredIndex != index { hoveredIndex = index; needsDisplay = true }
        } else if let index {
            let action = items[index].action
            close()
            action()
        } else if !button.bounds.contains(button.convert(event.locationInWindow, from: nil)) {
            close()
        }
    }

    public override func mouseMoved(with event: NSEvent) {
        let valid = itemIndex(at: convert(event.locationInWindow, from: nil))
        if hoveredIndex != valid {
            hoveredIndex = valid
            needsDisplay = true
        }
    }
    
    public override func mouseExited(with event: NSEvent) {
        if hoveredIndex != nil {
            hoveredIndex = nil
            needsDisplay = true
        }
    }
    
    public override func mouseDown(with event: NSEvent) {
        guard let idx = itemIndex(at: convert(event.locationInWindow, from: nil)) else {
            close()
            return
        }
        
        hoveredIndex = idx
        needsDisplay = true
        
        guard let win = self.window else { return }
        var keepTracking = true
        while keepTracking {
            guard let next = win.nextEvent(matching: [.leftMouseDragged, .leftMouseUp]) else { continue }
            let curIdx = itemIndex(at: convert(next.locationInWindow, from: nil))
            
            switch next.type {
            case .leftMouseDragged:
                let newHover = curIdx
                if hoveredIndex != newHover {
                    hoveredIndex = newHover
                    needsDisplay = true
                }
            case .leftMouseUp:
                keepTracking = false
                if let curIdx {
                    let action = items[curIdx].action
                    close()
                    action()
                } else {
                    close()
                }
            default:
                break
            }
        }
    }
    
    public override func draw(_ dirtyRect: NSRect) {
        guard let context = NSGraphicsContext.current?.cgContext else { return }
        context.interpolationQuality = .none
        
        // 1. Draw 3px vertical decorative bar on the left
        if let barImg = SkinManager.shared.image(for: barSlice) {
            context.drawSkinImage(barImg, in: NSRect(x: 0, y: 0, width: 3, height: bounds.height))
        }
        
        // 2. Draw each 22x18 menu item
        for (index, item) in items.enumerated() {
            let itemRect = NSRect(x: 3, y: CGFloat(index * 18), width: 22, height: 18)
            let isHovered = (hoveredIndex == index)
            let slice = isHovered ? item.selectedSlice : item.normalSlice
            if let img = SkinManager.shared.image(for: slice) {
                context.drawSkinImage(img, in: itemRect)
            }
        }
    }
}
