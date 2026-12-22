import Cocoa
import Foundation

extension PlaylistWindowView {
    // MARK: - Drop files / folders / playlists from Finder (Winamp: inserted at the drop position)
    
    /// Insertion index for a point in view coordinates (rows split at their middle; below the list = end).
    func dropIndex(at point: NSPoint) -> Int {
        let topH = AppConstants.Playlist.Layout.topBarHeight
        let rowH = AppConstants.Playlist.trackRowHeight
        guard !isShadeMode, point.y >= topH else { return isShadeMode ? playlist.tracks.count : scrollOffset }
        let row = Int(((point.y - topH) / rowH).rounded())
        return max(0, min(playlist.tracks.count, scrollOffset + row))
    }
    
    public override func draggingEntered(_ sender: NSDraggingInfo) -> NSDragOperation {
        draggingUpdated(sender)
    }
    
    /// Rows dragged from a Library list: entries as they are, files or not
    private func libraryTracks(_ sender: NSDraggingInfo) -> [TrackItem]? {
        guard sender.draggingPasteboard.types?.contains(LibraryActions.dragType) == true,
              let tracks = LibraryActions.draggedTracks, !tracks.isEmpty else { return nil }
        return tracks
    }

    public override func draggingUpdated(_ sender: NSDraggingInfo) -> NSDragOperation {
        guard libraryTracks(sender) != nil || !PlayerCoordinator.droppedFileURLs(from: sender.draggingPasteboard).isEmpty else { return [] }
        let index = dropIndex(at: convert(sender.draggingLocation, from: nil))
        if dropInsertionIndex != index {
            dropInsertionIndex = index
            needsDisplay = true
        }
        return .copy
    }
    
    public override func draggingExited(_ sender: NSDraggingInfo?) {
        dropInsertionIndex = nil
        needsDisplay = true
    }
    
    public override func performDragOperation(_ sender: NSDraggingInfo) -> Bool {
        let urls = PlayerCoordinator.droppedFileURLs(from: sender.draggingPasteboard)
        let index = dropInsertionIndex ?? dropIndex(at: convert(sender.draggingLocation, from: nil))
        dropInsertionIndex = nil
        needsDisplay = true
        if let tracks = libraryTracks(sender) {
            guard !LibraryActions.refusesRipping(tracks) else { return false }
            PlayerCoordinator.shared.handleTracksDroppedInPlaylist(tracks, at: index)
            return true
        }
        guard !urls.isEmpty else { return false }
        if let onFilesDropped {
            onFilesDropped(urls.map(\.path), index)
        } else {
            PlayerCoordinator.shared.handleFilesDroppedInPlaylist(urls.map(\.path), at: index)
        }
        return true
    }
}
