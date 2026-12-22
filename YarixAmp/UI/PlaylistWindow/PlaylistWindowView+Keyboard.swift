import Cocoa
import Foundation

extension PlaylistWindowView {
    // MARK: - Keyboard Navigation (Playlist Editor hotkeys)
    
    public override func keyDown(with event: NSEvent) {
        let flags = event.modifierFlags.intersection([.shift, .control, .option, .command])
        if handlePlaylistKey(keyCode: event.keyCode, characters: event.hotkeyCharacters ?? "", flags: flags) {
            return
        }
        // Everything else (Z/X/C/V/B, Ctrl+P, ...) goes to the window-level Winamp hotkeys
        super.keyDown(with: event)
    }
    
    /// Handles a playlist-specific key. Returns false when the key should fall through to the global hotkeys.
    @discardableResult
    public func handlePlaylistKey(keyCode: UInt16, characters: String, flags: NSEvent.ModifierFlags) -> Bool {
        let chars = characters.lowercased()
        let count = playlist.tracks.count
        let extend = flags.contains(.shift)
        let mods = flags.intersection([.command, .control, .option, .shift])
        
        // Winamp 2.95 playlist editor keys (docs/UI-screens/shortkeys.txt)
        switch (keyCode, mods) {
        case (AppConstants.KeyCodes.upArrow, [.option]): playlist.moveSelected(by: -1); needsDisplay = true; return true
        case (AppConstants.KeyCodes.downArrow, [.option]): playlist.moveSelected(by: 1); needsDisplay = true; return true
        case (AppConstants.KeyCodes.deleteKey, [.option]), (AppConstants.KeyCodes.forwardDelete, [.option]): handleRemoveDeadFiles(); return true
        case (AppConstants.KeyCodes.deleteKey, [.control, .shift]), (AppConstants.KeyCodes.forwardDelete, [.control, .shift]): handleClearAll(); return true
        case (AppConstants.KeyCodes.digit1, [.control, .shift]): handleSortTitle(); return true
        case (AppConstants.KeyCodes.digit2, [.control, .shift]): handleSortFilename(); return true
        case (AppConstants.KeyCodes.digit3, [.control, .shift]): handleSortPath(); return true
        default: break
        }
        switch (chars, mods) {
        case ("n", [.control]): handleClearAll(); return true
        case ("o", [.control]): handleLoadList(); return true
        case ("s", [.control]): handleSaveList(); return true
        case ("i", [.control]): handleInvertSelection(); return true
        case ("r", [.control]): handleReverse(); return true
        case ("r", [.control, .shift]): handleRandomize(); return true
        default: break
        }
        
        switch keyCode {
        case AppConstants.KeyCodes.deleteKey, AppConstants.KeyCodes.forwardDelete:
            if flags.contains(.command) || flags.contains(.control) {
                // Winamp Ctrl+Del: crop — keep only the selection
                guard !playlist.selectedIndices.isEmpty else { return true }
                playlist.crop()
                cursorIndex = nil
                selectionAnchorIndex = nil
                clampScrollOffset()
                needsDisplay = true
                return true
            }
            guard let first = playlist.selectedIndices.min() else { return true }
            playlist.removeSelected()
            if playlist.tracks.isEmpty {
                cursorIndex = nil
                selectionAnchorIndex = nil
            } else {
                let next = min(first, playlist.tracks.count - 1)
                moveCursor(to: next, extendSelection: false)
            }
            clampScrollOffset()
            needsDisplay = true
            return true
        case AppConstants.KeyCodes.returnKey, AppConstants.KeyCodes.enterKey:
            guard let idx = cursorIndex.flatMap({ $0 < count ? $0 : nil }) ?? playlist.selectedIndices.min() ?? playlist.currentIndex,
                  idx < count else { return true }
            playlist.currentIndex = idx
            onPlayTrack?(playlist.tracks[idx])
            return true
        case AppConstants.KeyCodes.upArrow:
            guard count > 0 else { return true }
            moveCursor(to: max(0, currentCursor() - 1), extendSelection: extend)
            return true
        case AppConstants.KeyCodes.downArrow:
            guard count > 0 else { return true }
            let cur = currentCursor()
            moveCursor(to: cur < 0 ? 0 : min(count - 1, cur + 1), extendSelection: extend)
            return true
        case AppConstants.KeyCodes.pageUp:
            guard count > 0 else { return true }
            moveCursor(to: max(0, currentCursor() - pageStep), extendSelection: extend)
            return true
        case AppConstants.KeyCodes.pageDown:
            guard count > 0 else { return true }
            moveCursor(to: min(count - 1, max(0, currentCursor()) + pageStep), extendSelection: extend)
            return true
        case AppConstants.KeyCodes.home:
            guard count > 0 else { return true }
            moveCursor(to: 0, extendSelection: extend)
            return true
        case AppConstants.KeyCodes.end:
            guard count > 0 else { return true }
            moveCursor(to: count - 1, extendSelection: extend)
            return true
        default:
            break
        }
        
        if chars == "e" && flags.intersection([.command, .control, .option, .shift]) == [.control] {
            contextEditPlaylistEntry()
            return true
        }
        if chars == "a" && (flags.contains(.command) || flags.contains(.control)) && !flags.contains(.option) { // ⌃⌥A: playlist on top
            playlist.selectAll()
            needsDisplay = true
            return true
        }
        if flags.contains(.option) && (chars == "3" || keyCode == AppConstants.KeyCodes.digit3) {
            let idx = cursorIndex.flatMap({ $0 < count ? $0 : nil }) ?? playlist.selectedIndices.min()
            PlayerCoordinator.shared.showTrackInfoWindow(trackIndex: idx)
            return true
        }
        // In the Playlist Editor both J and Ctrl+J open Jump to File
        if chars == "j" && (flags.isEmpty || flags == .control) {
            PlayerCoordinator.shared.showJumpToFileWindow()
            return true
        }
        return false
    }
    
    /// Edit ▸ Select All (⌘A) arrives here through the responder chain
    public override func selectAll(_ sender: Any?) {
        playlist.selectAll()
        needsDisplay = true
    }
    
    private func currentCursor() -> Int {
        let count = playlist.tracks.count
        if let c = cursorIndex, c < count { return c }
        if let sel = playlist.selectedIndices.max() { return sel }
        if let cur = playlist.currentIndex, cur < count { return cur }
        return -1
    }
    
    private func moveCursor(to index: Int, extendSelection: Bool) {
        if extendSelection {
            let anchor = selectionAnchorIndex ?? max(0, currentCursor())
            selectionAnchorIndex = anchor
            playlist.selectedIndices = Set(min(anchor, index)...max(anchor, index))
        } else {
            playlist.selectedIndices = [index]
            selectionAnchorIndex = index
        }
        cursorIndex = index
        scrollToMakeVisible(index)
        needsDisplay = true
    }
    
    /// Page Up / Page Down move by a fifth of a page, as in Winamp 2.95
    private var pageStep: Int { max(1, visibleRowCount() / 5) }

    func visibleRowCount() -> Int {
        max(1, Int(scrollableRect.height / AppConstants.Playlist.trackRowHeight))
    }

    var scrollableRect: NSRect {
        let top = AppConstants.Playlist.Layout.topBarHeight
        let left = AppConstants.Playlist.Layout.leftBorderWidth
        let bottom = AppConstants.Playlist.Layout.bottomBarHeight
        return NSRect(x: left, y: top, width: max(0, bounds.width - left), height: max(0, bounds.height - top - bottom))
    }
    
    /// Scrolls the list so `index` is visible: centered (on launch / restore) or with minimal movement.
    public func scrollToTrack(_ index: Int, centered: Bool) {
        guard index >= 0, index < playlist.tracks.count else { return }
        if centered {
            scrollOffset = max(0, index - visibleRowCount() / 2)
            clampScrollOffset()
        } else {
            scrollToMakeVisible(index)
        }
        needsDisplay = true
    }
    
    public func isTrackVisible(_ index: Int) -> Bool {
        index >= scrollOffset && index < scrollOffset + visibleRowCount()
    }
    
    public var firstVisibleTrackIndex: Int { scrollOffset }
    
    private func scrollToMakeVisible(_ index: Int) {
        let rows = visibleRowCount()
        if index < scrollOffset {
            scrollOffset = index
        } else if index >= scrollOffset + rows {
            scrollOffset = index - rows + 1
        }
        clampScrollOffset()
    }
}
