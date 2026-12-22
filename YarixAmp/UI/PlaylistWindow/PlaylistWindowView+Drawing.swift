import Cocoa
import Foundation

extension PlaylistWindowView {
    // MARK: - Drawing Tracks & Frame
    public override func draw(_ dirtyRect: NSRect) {
        guard let context = NSGraphicsContext.current?.cgContext else { return }
        context.interpolationQuality = .none
        // The list may have shrunk under the scroll position (Clear All, Load list, the Library replacing it): rows past the end draw nothing
        clampScrollOffset()

        let isKey = drawsActiveTitleBar
        typealias Layout = AppConstants.Playlist.Layout
        
        if isShadeMode {
            // Draw Shade Mode Bar (height: 14)
            // Left: 25px, Mid: tiled 25px, Right: 50px
            let rightSlice = isKey ? SpriteCatalog.plShadeRightSel : SpriteCatalog.plShadeRight
            if let leftImg = SkinManager.shared.image(for: SpriteCatalog.plShadeLeft) {
                context.drawSkinImage(leftImg, in: NSRect(x: 0, y: 0, width: Layout.cornerPieceWidth, height: Layout.shadeHeight))
            }
            if let midImg = SkinManager.shared.image(for: SpriteCatalog.plShadeMiddle) {
                context.drawTiledHorizontal(
                    image: midImg,
                    from: Layout.cornerPieceWidth,
                    to: bounds.width - 50.0,
                    y: 0,
                    width: Layout.cornerPieceWidth,
                    height: Layout.shadeHeight
                )
            }
            if let rightImg = SkinManager.shared.image(for: rightSlice) {
                context.drawSkinImage(rightImg, in: NSRect(x: bounds.width - 50.0, y: 0, width: 50.0, height: Layout.shadeHeight))
            }
            
            // Draw shade track title and duration
            if let track = playlist.currentTrack {
                let trackIdx = (playlist.currentIndex ?? 0) + 1
                let durStr = track.formattedDuration
                let durWidth = CGFloat(durStr.count) * AppConstants.Font.charWidth
                let rightMargin = bounds.width - 55.0
                let durX = max(5.0, rightMargin - durWidth)
                
                let maxTitleWidth = max(0, durX - 10.0 - 5.0)
                let maxChars = Int(maxTitleWidth / AppConstants.Font.charWidth)
                let rawTitle = "\(trackIdx). \(track.displayName)"
                let titleStr = (rawTitle.count > maxChars) ? (String(rawTitle.prefix(max(0, maxChars - 1))) + "…") : rawTitle
                
                BitmapFont.draw(string: titleStr, in: context, at: CGPoint(x: 5, y: 4))
                BitmapFont.draw(string: durStr, in: context, at: CGPoint(x: durX, y: 4))
            } else {
                let noFile = "[No file]"
                BitmapFont.draw(string: noFile, in: context, at: CGPoint(x: 5, y: 4))
                let totalStr = playlist.formattedTotalDuration
                let totalX = bounds.width - 55.0 - CGFloat(totalStr.count) * AppConstants.Font.charWidth
                BitmapFont.draw(string: totalStr, in: context, at: CGPoint(x: max(5.0, totalX), y: 4))
            }
            return
        }
        
        let topH = Layout.topBarHeight
        if dirtyRect.minY < topH {
            let leftSlice = isKey ? SpriteCatalog.plTopLeftSel : SpriteCatalog.plTopLeft
            let titleSlice = isKey ? SpriteCatalog.plTopTitleSel : SpriteCatalog.plTopTitle
            let tileSlice = isKey ? SpriteCatalog.plTopTileSel : SpriteCatalog.plTopTile
            let rightSlice = isKey ? SpriteCatalog.plTopRightSel : SpriteCatalog.plTopRight

            // 1. Draw Top Bar (height: 20 in normal mode)
            // Authentic Winamp geometry: Left corner (25px), Centered Title (100px), Right corner (25px)
            let titleW = Layout.titlePieceWidth
            let leftW = Layout.cornerPieceWidth
            let rightW = Layout.cornerPieceWidth
            let titleX = round((bounds.width - titleW) / 2.0)

            if let leftImg = SkinManager.shared.image(for: leftSlice) {
                context.drawSkinImage(leftImg, in: NSRect(x: 0, y: 0, width: leftW, height: topH))
            }
            if let tileImg = SkinManager.shared.image(for: tileSlice) {
                context.drawTiledHorizontal(image: tileImg, from: leftW, to: titleX, y: 0, width: leftW, height: topH)
            }
            if let titleImg = SkinManager.shared.image(for: titleSlice) {
                context.drawSkinImage(titleImg, in: NSRect(x: titleX, y: 0, width: titleW, height: topH))
            }
            if let tileImg = SkinManager.shared.image(for: tileSlice) {
                context.drawTiledHorizontal(image: tileImg, from: titleX + titleW, to: bounds.width - rightW, y: 0, width: leftW, height: topH)
            }
            if let rightImg = SkinManager.shared.image(for: rightSlice) {
                context.drawSkinImage(rightImg, in: NSRect(x: bounds.width - rightW, y: 0, width: rightW, height: topH))
            }
        }

        // 2. Draw Bottom Bar (height: 38)
        let botH = Layout.bottomBarHeight
        let botY = bounds.height - botH
        let redrawBottom = dirtyRect.maxY > botY
        if redrawBottom {
            if let bLeft = SkinManager.shared.image(for: SpriteCatalog.plBottomLeft) {
                context.drawSkinImage(bLeft, in: NSRect(x: 0, y: botY, width: Layout.bottomLeftWidth, height: botH))
            }
            if let bTile = SkinManager.shared.image(for: SpriteCatalog.plBottomTile) {
                context.drawTiledHorizontal(
                    image: bTile,
                    from: Layout.bottomLeftWidth,
                    to: bounds.width - Layout.bottomRightWidth,
                    y: botY,
                    width: Layout.bottomTileWidth,
                    height: botH
                )
            }
            if let bRight = SkinManager.shared.image(for: SpriteCatalog.plBottomRight) {
                context.drawSkinImage(bRight, in: NSRect(x: bounds.width - Layout.bottomRightWidth, y: botY, width: Layout.bottomRightWidth, height: botH))
            }
        }

        // 2b. Draw Left and Right Side Borders
        if dirtyRect.minX < Layout.leftBorderWidth, let lTile = SkinManager.shared.image(for: SpriteCatalog.plLeftTile) {
            context.drawTiledVertical(image: lTile, x: 0, from: topH, to: botY, width: Layout.leftBorderWidth, height: Layout.sideBorderTileHeight)
        }
        if let rTile = SkinManager.shared.image(for: SpriteCatalog.plRightTile) {
            context.drawTiledVertical(image: rTile, x: bounds.width - Layout.rightBorderWidth, from: topH, to: botY, width: Layout.rightBorderWidth, height: Layout.sideBorderTileHeight)
        }
        
        // 3. Draw Track List Area
        let listHeight = bounds.height - topH - botH
        guard listHeight > 0 else { return }
        let listRect = NSRect(x: Layout.leftBorderWidth, y: topH, width: bounds.width - (Layout.leftBorderWidth + Layout.rightBorderWidth), height: listHeight)
        let style = SkinManager.shared.currentSkin?.playlistStyle ?? PlaylistStyle()
        
        // Track list background
        context.setFillColor(style.normalBGColor.cgColor)
        context.fill(listRect)
        
        // Draw track rows
        let rowH = AppConstants.Playlist.trackRowHeight
        let visibleRows = max(1, Int(listRect.height / rowH))
        let fontSize = AppConstants.Playlist.trackFontSize
        let font = NSFont(name: style.fontName, size: fontSize) ?? NSFont.monospacedSystemFont(ofSize: fontSize, weight: .regular)
        
        let paragraphStyle = NSMutableParagraphStyle()
        paragraphStyle.lineBreakMode = .byClipping // letters are cut at the duration column, no ellipsis
        let durationStyle = NSMutableParagraphStyle()
        durationStyle.alignment = .right
        
        // Time ticks only invalidate the mini time rect in the bottom bar: skip laying out track text then
        let rowsToDraw = dirtyRect.intersects(listRect) ? visibleRows : 0
        // Rows that came on screen (scrolling, resizing, tracks still arriving) have their tags read first
        let shown = [scrollOffset, visibleRows, playlist.tracks.count]
        if rowsToDraw > 0, shown != prefetchedRows {
            prefetchedRows = shown
            playlist.prefetchFirst(scrollOffset..<(scrollOffset + visibleRows))
        }
        for i in 0..<rowsToDraw {
            let trackIndex = scrollOffset + i
            guard trackIndex < playlist.tracks.count else { break }
            let track = playlist.tracks[trackIndex]
            
            let rowY = listRect.minY + CGFloat(i) * rowH
            let rowRect = NSRect(x: listRect.minX, y: rowY, width: listRect.width, height: rowH)
            
            let isSelected = playlist.selectedIndices.contains(trackIndex)
            let isCurrent = (playlist.currentIndex == trackIndex)
            
            // Draw selection background
            if isSelected {
                context.setFillColor(style.selectedBGColor.cgColor)
                context.fill(rowRect)
            }
            
            // Text color: selected/current = white, normal = green
            let textColor = (isSelected || isCurrent) ? style.currentColor : style.normalColor
            let attrs: [NSAttributedString.Key: Any] = [
                .font: font,
                .foregroundColor: textColor,
                .paragraphStyle: paragraphStyle
            ]
            
            // Duration on the right, measured; the title uses all the room up to it (Winamp clips the title
            // right before the time instead of reserving a fixed 52 px column)
            let durStr = track.formattedDuration
            let durWidth = ceil((durStr as NSString).size(withAttributes: [.font: font]).width)
            let durRect = NSRect(x: rowRect.maxX - 3 - durWidth, y: rowRect.minY + 1, width: durWidth + 1, height: rowH - 1)
            let titleStr = track.formattedTitle(with: trackIndex + 1)
            let textRect = NSRect(x: rowRect.minX + 2, y: rowRect.minY + 1,
                                  width: max(0, durRect.minX - 6 - (rowRect.minX + 2)), height: rowH - 1)
            (titleStr as NSString).draw(in: textRect, withAttributes: attrs)
            
            let durAttrs: [NSAttributedString.Key: Any] = [
                .font: font,
                .foregroundColor: textColor,
                .paragraphStyle: durationStyle
            ]
            (durStr as NSString).draw(in: durRect, withAttributes: durAttrs)
        }
        
        // 3b. Draw Drop Insertion Indicator Line for Track Reordering
        if let dropIndex = dropInsertionIndex {
            let relativeRow = dropIndex - scrollOffset
            let insertY = listRect.minY + CGFloat(relativeRow) * rowH
            if insertY >= listRect.minY && insertY <= listRect.maxY + 1 {
                context.setFillColor(NSColor.white.cgColor)
                context.fill(NSRect(x: listRect.minX, y: insertY - 1, width: listRect.width, height: 2))
            }
        }
        
        // 4. Draw Scrollbar Handle
        let trackHeight = listRect.height
        if trackHeight > 0 && playlist.tracks.count > visibleRows {
            let maxScroll = max(1, playlist.tracks.count - visibleRows)
            let ratio = CGFloat(scrollOffset) / CGFloat(maxScroll)
            let thumbY = topH + ratio * max(0, trackHeight - Layout.scrollbarThumbHeight)
            let thumbSlice = isDraggingScrollThumb ? SpriteCatalog.plScrollHandleSelected : SpriteCatalog.plScrollHandle
            if let thumbImg = SkinManager.shared.image(for: thumbSlice) {
                context.drawSkinImage(thumbImg, in: NSRect(
                    x: bounds.width - Layout.scrollbarOffsetFromRight,
                    y: thumbY,
                    width: Layout.scrollbarThumbWidth,
                    height: Layout.scrollbarThumbHeight
                ))
            }
        }
        
        if redrawBottom {
            // 5. Draw Running Duration in bottom bar (selectedTime / totalTime)
            let runMsg = playlist.runningTimeMessage
            BitmapFont.draw(string: runMsg, in: context, at: CGPoint(
                x: bounds.width - Layout.runningTimeOffsetFromRight,
                y: botY + Layout.runningTimeYOffsetFromBottom
            ))

            // 6. Draw Mini Track Time in bottom bar
            let mins = Int(currentTime) / 60
            let secs = Int(currentTime) % 60
            BitmapFont.drawMiniTime(
                minutes: mins,
                seconds: secs,
                isNegative: false,
                status: status,
                isBlinkVisible: isBlinkVisible,
                in: context,
                at: CGPoint(
                    x: bounds.width - Layout.miniTimeOffsetFromRight,
                    y: botY + Layout.miniTimeYOffsetFromBottom
                )
            )
        }
    }
}
