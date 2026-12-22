import Cocoa
import Foundation

extension PlaylistWindowView {
    // MARK: - Mouse Interaction & Resizing
    // MARK: - Skin Cursors (Winamp: PNORMAL, PTBAR, PCLOSE, PWINBUT, PSIZE, PVSCROLL, PWSNORM, PWSSIZE)
    
    public func applySkinCursorNames() {
        closeButton?.skinCursorName = "PCLOSE"
        shadeButton?.skinCursorName = "PWINBUT"
        invalidateSkinCursorsRecursively()
    }
    
    var resizeGripRect: NSRect {
        let gripSize = AppConstants.Playlist.Layout.resizeGripSize
        return isShadeMode
            ? NSRect(x: bounds.width - gripSize, y: 0, width: gripSize, height: AppConstants.Playlist.Layout.shadeHeight)
            : NSRect(x: bounds.width - gripSize, y: bounds.height - gripSize, width: gripSize, height: gripSize)
    }
    
    var scrollTrackRect: NSRect {
        let topH = AppConstants.Playlist.Layout.topBarHeight
        let botH = AppConstants.Playlist.Layout.bottomBarHeight
        return NSRect(x: bounds.width - AppConstants.Playlist.Layout.rightBorderWidth, y: topH,
                      width: AppConstants.Playlist.Layout.rightBorderWidth, height: max(0, bounds.height - topH - botH))
    }

    public override var acceptsFirstResponder: Bool { true }
    
    public override func mouseDown(with event: NSEvent) {
        window?.makeFirstResponder(self)
        let local = convert(event.locationInWindow, from: nil)
        let gripSize = AppConstants.Playlist.Layout.resizeGripSize
        let topH = AppConstants.Playlist.Layout.topBarHeight
        let botH = AppConstants.Playlist.Layout.bottomBarHeight
        
        // 1. Check resize grip (bottom-right 20x20 in normal, right 20x14 in shade)
        let resizeRect = isShadeMode
            ? NSRect(x: bounds.width - gripSize, y: 0, width: gripSize, height: AppConstants.Playlist.Layout.shadeHeight)
            : NSRect(x: bounds.width - gripSize, y: bounds.height - gripSize, width: gripSize, height: gripSize)
        if resizeRect.contains(local) {
            guard let win = self.window as? WinampWindow else { return }
            startResizeDrag(with: event, in: win)
            return
        }
        
        // 2. Titlebar double-click (toggles shade)
        let titleH = isShadeMode ? AppConstants.Playlist.Layout.shadeHeight : topH
        if event.clickCount == 2 && local.y <= titleH {
            onToggleShade?()
            return
        }
        
        // 3. Titlebar drag (moves window)
        if local.y <= titleH {
            guard let win = self.window as? WinampWindow else { return }
            win.startWindowDrag(with: event)
            trackWindowDrag(with: event, in: win)
            return
        }
        
        // 4. Scrollbar track click and interactive dragging
        let scrollTrackRect = NSRect(
            x: bounds.width - AppConstants.Playlist.Layout.rightBorderWidth,
            y: topH,
            width: AppConstants.Playlist.Layout.rightBorderWidth,
            height: bounds.height - topH - botH
        )
        if scrollTrackRect.contains(local) {
            let rowH = AppConstants.Playlist.trackRowHeight
            let trackHeight = bounds.height - topH - botH
            let visibleRows = Int(trackHeight / rowH)
            
            guard playlist.tracks.count > visibleRows else { return }
            
            let maxScroll = playlist.tracks.count - visibleRows
            let thumbH = AppConstants.Playlist.Layout.scrollbarThumbHeight
            let travelRange = max(1.0, trackHeight - thumbH)
            let currentThumbY = topH + (CGFloat(scrollOffset) / CGFloat(maxScroll)) * travelRange
            let thumbRect = NSRect(
                x: bounds.width - AppConstants.Playlist.Layout.rightBorderWidth,
                y: currentThumbY,
                width: AppConstants.Playlist.Layout.rightBorderWidth,
                height: thumbH
            )
            
            let thumbClickOffsetY: CGFloat
            if thumbRect.contains(local) {
                // Clicked directly on thumb: keep relative grab point
                thumbClickOffsetY = local.y - currentThumbY
            } else {
                // Clicked on track: jump thumb center to click location
                let targetThumbY = local.y - thumbH / 2.0
                let clampedThumbY = max(topH, min(topH + travelRange, targetThumbY))
                let norm = (clampedThumbY - topH) / travelRange
                scroll(to: Int(round(norm * CGFloat(maxScroll))))
                thumbClickOffsetY = thumbH / 2.0
            }
            
            isDraggingScrollThumb = true
            setNeedsDisplay(scrollTrackRect)
            
            guard let win = self.window else { return }
            var keepTracking = true
            while keepTracking {
                guard let nextEvent = win.nextEvent(matching: [.leftMouseDragged, .leftMouseUp]) else { continue }
                switch nextEvent.type {
                case .leftMouseDragged:
                    let currentPoint = convert(nextEvent.locationInWindow, from: nil)
                    let targetThumbY = currentPoint.y - thumbClickOffsetY
                    let clampedThumbY = max(topH, min(topH + travelRange, targetThumbY))
                    let norm = (clampedThumbY - topH) / travelRange
                    scroll(to: Int(round(norm * CGFloat(maxScroll))))
                case .leftMouseUp:
                    keepTracking = false
                    isDraggingScrollThumb = false
                    setNeedsDisplay(scrollTrackRect)
                default:
                    break
                }
            }
            return
        }
        
        // 5. Track list click
        let listRect = NSRect(
            x: AppConstants.Playlist.Layout.leftBorderWidth,
            y: topH,
            width: bounds.width - (AppConstants.Playlist.Layout.leftBorderWidth + AppConstants.Playlist.Layout.rightBorderWidth),
            height: bounds.height - topH - botH
        )
        if listRect.contains(local) {
            guard let win = self.window as? WinampWindow else { return }
            let rowH = AppConstants.Playlist.trackRowHeight
            let clickedRow = Int((local.y - topH) / rowH)
            let trackIndex = scrollOffset + clickedRow
            if trackIndex < playlist.tracks.count {
                cursorIndex = trackIndex
                if event.clickCount == 2 {
                    if event.modifierFlags.contains(.option) || local.x >= (listRect.maxX - 45) {
                        // Double-click on duration column or Option+double-click -> Track Info
                        PlayerCoordinator.shared.showTrackInfoWindow(trackIndex: trackIndex)
                    } else {
                        // Double-click -> Play track immediately
                        playlist.currentIndex = trackIndex
                        onPlayTrack?(playlist.tracks[trackIndex])
                    }
                } else {
                    // Single click with modifier or drag
                    if event.modifierFlags.contains(.shift) {
                        let anchor = selectionAnchorIndex ?? (playlist.currentIndex ?? trackIndex)
                        let lower = min(anchor, trackIndex)
                        let upper = max(anchor, trackIndex)
                        playlist.selectedIndices = Set(lower...upper)
                        needsDisplay = true
                    } else if event.modifierFlags.contains(.command) || event.modifierFlags.contains(.control) {
                        if playlist.selectedIndices.contains(trackIndex) {
                            playlist.selectedIndices.remove(trackIndex)
                        } else {
                            playlist.selectedIndices.insert(trackIndex)
                        }
                        selectionAnchorIndex = trackIndex
                        needsDisplay = true
                    } else {
                        // If clicking an unselected track, immediately select only it
                        if !playlist.selectedIndices.contains(trackIndex) {
                            playlist.selectedIndices = [trackIndex]
                            selectionAnchorIndex = trackIndex
                            needsDisplay = true
                        }
                        // Track drag for interactive reordering
                        startTrackDrag(with: event, clickedIndex: trackIndex, in: win)
                    }
                }
                needsDisplay = true
            }
        }
    }

    public override func scrollWheel(with event: NSEvent) {
        guard !isShadeMode else { return }
        if event.hasPreciseScrollingDeltas {
            if event.phase.contains(.began) || event.phase.contains(.cancelled) { pendingScrollRows = 0 }
            let rowHeight = convert(NSRect(x: 0, y: 0, width: 1, height: AppConstants.Playlist.trackRowHeight), to: nil).height
            guard rowHeight > 0 else { return }
            pendingScrollRows -= event.scrollingDeltaY / rowHeight
            let rows = Int(pendingScrollRows)
            pendingScrollRows -= CGFloat(rows)
            if rows != 0 { scroll(to: scrollOffset + rows) }
        } else if event.deltaY != 0 {
            // A mouse wheel (no precise deltas; a trackpad and Magic Mouse have them) goes the way it turns, as in Windows:
            // away is up the list even with macOS natural scrolling (which the trackpad above keeps), unless the user
            // chose to follow it
            let away = event.wheelAway(event.deltaY)
            pendingScrollRows = 0
            scroll(to: scrollOffset + (away > 0 ? -1 : 1))
        }
    }
    
    /// Interactive playlist resizing loop snapped to canonical 25px horizontal and 29px vertical steps
    private func startResizeDrag(with initialEvent: NSEvent, in win: WinampWindow) {
        let initialMouse = win.convertPoint(toScreen: initialEvent.locationInWindow)
        let initialFrame = win.frame
        let initialSize = bounds.size
        let scale = WindowLayoutManager.shared.scale(for: .playlist)
        let isShade = self.isShadeMode
        
        var keepTracking = true
        while keepTracking {
            guard let nextEvent = win.nextEvent(matching: [.leftMouseDragged, .leftMouseUp]) else { continue }
            switch nextEvent.type {
            case .leftMouseDragged:
                let currentMouse = win.convertPoint(toScreen: nextEvent.locationInWindow)
                let deltaX = (currentMouse.x - initialMouse.x) / scale
                let deltaY = (initialMouse.y - currentMouse.y) / scale
                
                let stepsX = round(deltaX / AppConstants.Window.resizeStepX)
                let baseWidth = max(AppConstants.Window.width, round(initialSize.width))
                let newWidth = max(AppConstants.Window.width, baseWidth + stepsX * AppConstants.Window.resizeStepX)
                
                let newHeight: CGFloat
                if isShade {
                    newHeight = AppConstants.Window.shadeHeight
                } else {
                    let stepsY = round(deltaY / AppConstants.Window.resizeStepY)
                    let baseHeight = max(AppConstants.Window.height, round(initialSize.height))
                    newHeight = max(AppConstants.Window.height, baseHeight + stepsY * AppConstants.Window.resizeStepY)
                }
                
                let size = WindowLayoutManager.scaled(NSSize(width: newWidth, height: newHeight))
                let newFrame = NSRect(x: initialFrame.minX, y: initialFrame.maxY - size.height, width: size.width, height: size.height)
                if newFrame != win.frame {
                    win.setFrame(newFrame, display: true, animate: false)
                    win.updateContentScale(scale, logicalSize: NSSize(width: newWidth, height: newHeight))
                }
                
            case .leftMouseUp:
                keepTracking = false
                WindowLayoutManager.shared.updateAdjacencies()
                PlayerCoordinator.shared.saveWindowLayout()
                
            default:
                break
            }
        }
    }
    
    /// Interactive track drag reordering loop
    private func startTrackDrag(with initialEvent: NSEvent, clickedIndex: Int, in win: WinampWindow) {
        let initialPoint = convert(initialEvent.locationInWindow, from: nil)
        var hasStartedDragging = false
        var keepTracking = true
        
        let rowH = AppConstants.Playlist.trackRowHeight
        let topH = AppConstants.Playlist.Layout.topBarHeight
        let botH = AppConstants.Playlist.Layout.bottomBarHeight
        
        while keepTracking {
            guard let nextEvent = win.nextEvent(matching: [.leftMouseDragged, .leftMouseUp]) else { continue }
            switch nextEvent.type {
            case .leftMouseDragged:
                let currentPoint = convert(nextEvent.locationInWindow, from: nil)
                if !hasStartedDragging {
                    let dragDistance = hypot(currentPoint.x - initialPoint.x, currentPoint.y - initialPoint.y)
                    if dragDistance >= 4 {
                        hasStartedDragging = true
                    }
                }
                
                if hasStartedDragging {
                    let visibleRows = Int((bounds.height - topH - botH) / rowH)
                    // Auto-scroll when dragging outside the track list boundaries
                    if currentPoint.y < topH {
                        scrollOffset = max(0, scrollOffset - 1)
                    } else if currentPoint.y > bounds.height - botH {
                        let maxOffset = max(0, playlist.tracks.count - visibleRows)
                        scrollOffset = min(maxOffset, scrollOffset + 1)
                    }
                    
                    // Calculate drop insertion index
                    let relY = currentPoint.y - topH
                    let rowFloat = relY / rowH
                    let targetRow = Int(round(rowFloat))
                    let targetIndex = max(0, min(playlist.tracks.count, scrollOffset + targetRow))
                    if dropInsertionIndex != targetIndex {
                        dropInsertionIndex = targetIndex
                        needsDisplay = true
                    }
                }
                
            case .leftMouseUp:
                keepTracking = false
                if hasStartedDragging, let targetIndex = dropInsertionIndex {
                    dropInsertionIndex = nil
                    playlist.moveTracks(from: playlist.selectedIndices, to: targetIndex)
                    needsDisplay = true
                } else {
                    dropInsertionIndex = nil
                    // If we didn't drag, and clicked on a previously multi-selected item, collapse selection now
                    if !initialEvent.modifierFlags.contains(.shift) &&
                       !initialEvent.modifierFlags.contains(.command) &&
                       !initialEvent.modifierFlags.contains(.control) {
                        playlist.selectedIndices = [clickedIndex]
                        selectionAnchorIndex = clickedIndex
                    }
                    needsDisplay = true
                }
                
            default:
                break
            }
        }
    }
}
