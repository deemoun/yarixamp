import Cocoa
import Carbon.HIToolbox

extension RetroVisualizerView {
    // MARK: - Input & Hotkeys
    public override func mouseMoved(with event: NSEvent) {
        triggerHUD()
    }

    public override func mouseDown(with event: NSEvent) {
        triggerHUD()
        mouseDownEvent = event
    }

    public override func mouseDragged(with event: NSEvent) {
        if let down = mouseDownEvent {
            mouseDownEvent = nil
            if let win = window as? WinampWindow, !win.styleMask.contains(.fullScreen) {
                draggedWindow = win
                win.startWindowDrag(with: down)
            }
        }
        draggedWindow?.continueWindowDrag(with: event)
    }

    public override func mouseUp(with event: NSEvent) {
        if let win = draggedWindow {
            draggedWindow = nil
            win.endWindowDrag(with: event)
            return
        }
        // A click does nothing, as in the plug-ins: presets come from the right-click menu
        mouseDownEvent = nil
    }
    
    public override func keyDown(with event: NSEvent) {
        triggerHUD()
        // The same keys in all four: F or ⌥Return full screen, Space / Tab the next of the four, , . the previous / next
        // preset (physical keys, so б / ю on a Russian layout), Esc close
        let modifiers = event.modifierFlags.intersection([.command, .control, .option, .shift])
        let key = Int(event.keyCode)
        if (modifiers.isEmpty && key == kVK_ANSI_F)
            || (modifiers == [.option] && (key == kVK_Return || key == kVK_ANSI_KeypadEnter)) {
            onToggleFullScreen?()
            return
        }
        if modifiers.isEmpty {
            switch key {
            case kVK_Space, kVK_Tab: cyclePreset(); return
            case kVK_ANSI_Comma: stepPreset(by: -1); return
            case kVK_ANSI_Period: stepPreset(by: 1); return
            case kVK_Escape: onExit?(); return
            default: break
            }
        }
        if currentPreset == .goom && handleGoomKey(event) { return }
        if currentPreset == .avs && handleAVSKey(event) { return }

        switch event.keyCode {
        case 8: // 'C' -> Toggle Play / Pause
            PlayerCoordinator.shared.handlePlayPause()
        case 123: // Left Arrow -> Prev Track
            PlayerCoordinator.shared.handlePrev()
        case 124: // Right Arrow -> Next Track
            PlayerCoordinator.shared.handleNext()
        case 126: // Up Arrow -> Volume Up
            PlayerCoordinator.shared.increaseVolume()
        case 125: // Down Arrow -> Volume Down
            PlayerCoordinator.shared.decreaseVolume()
        default:
            super.keyDown(with: event)
        }
    }

    /// , . in whichever is shown: the built-ins, MilkDrop's presets, GOOM's effects, AVS's presets
    private func stepPreset(by step: Int) {
        switch currentPreset {
        case .milkdrop:
            milkdropView?.nextPreset(backwards: step < 0)
            updateAnimation()
            updateInfo()
        case .goom:
            let count = Self.goomEffects.count
            let current = goomView?.lastForcedEffect.map { $0 - 1 } ?? (step > 0 ? -1 : 0)
            goomView?.forceEffect(((current + step) % count + count) % count + 1)
        case .avs:
            stepAVSPreset(by: step)
        default:
            let builtIns = StudioVisualizerPreset.builtIns
            guard let index = builtIns.firstIndex(of: currentPreset) else { return }
            currentPreset = builtIns[((index + step) % builtIns.count + builtIns.count) % builtIns.count]
        }
    }

    private func handleGoomKey(_ event: NSEvent) -> Bool {
        let modifiers = event.modifierFlags.intersection([.command, .control, .option, .shift])
        let key = Int(event.keyCode)
        guard modifiers.isEmpty else { return PlayerCoordinator.shared.handleKeyDown(event) }
        if let effect = Self.goomEffects.firstIndex(where: { $0.key == key }) {
            goomView?.forceEffect(effect + 1)
            return true
        }
        switch key {
        case kVK_ANSI_M: goomView?.toggleCube()
        case kVK_ANSI_KeypadPlus where goomView?.isCube == true: goomView?.moveCamera(by: -1)
        case kVK_ANSI_KeypadMinus where goomView?.isCube == true: goomView?.moveCamera(by: 1)
        default: return PlayerCoordinator.shared.handleKeyDown(event)
        }
        return true
    }

    /// One layout for all four, AVS's: the window's commands, then the presets (MilkDrop's and AVS's folders),
    /// then the shown one's settings. L stays the player's Open file everywhere
    public override func menu(for event: NSEvent) -> NSMenu? {
        if currentPreset == .avs, avsView != nil { return avsMenu() }
        let menu = NSMenu()
        menu.autoenablesItems = false // "Fullscreen" as AVS titles it, not AppKit's "Enter Full Screen"
        let fullScreen = NSMenuItem(title: "Fullscreen", action: #selector(NSWindow.toggleFullScreen(_:)), keyEquivalent: "")
        fullScreen.target = window
        menu.addItem(fullScreen)
        menu.addItem(.separator())
        if currentPreset == .milkdrop {
            // Where AVS has its editor: a search over all the presets, too many to scroll through
            let find = NSMenuItem(title: "Find Preset…", action: #selector(findMilkdropPreset), keyEquivalent: "")
            find.target = self
            find.isEnabled = milkdropView?.presets.isEmpty == false
            menu.insertItem(find, at: 1)
            addMilkdropPresetItems(in: MilkdropView.presetsFolder, to: menu)
            milkdropView?.rescanPresets() // presets dropped into the folder show up next time
            return menu
        }
        let presets = NSMenu()
        let presetsItem = NSMenuItem(title: "Presets", action: nil, keyEquivalent: "")
        presetsItem.submenu = presets
        menu.addItem(presetsItem)
        if currentPreset.isBuiltIn {
            for (index, preset) in StudioVisualizerPreset.builtIns.enumerated() {
                addChoice(preset.title, tag: index, checked: preset == currentPreset, action: #selector(chooseBuiltIn(_:)), to: presets)
            }
            if isScrolling { addScrollingItems(to: menu) }
            return menu
        }
        for (index, effect) in Self.goomEffects.enumerated() {
            addChoice(effect.title, tag: index + 1, checked: goomView?.lastForcedEffect == index + 1,
                      action: #selector(chooseGoomEffect(_:)), to: presets)
        }
        menu.addItem(.separator())
        for factor in [1, 2, 4] {
            let item = NSMenuItem(title: "Zoom \(factor)×", action: #selector(zoomGoom(_:)), keyEquivalent: "")
            item.target = self
            item.tag = factor
            menu.addItem(item)
        }
        return menu
    }

    /// MilkDrop's presets by folder, as AVS lists its own; a folder fills when it opens, so thousands cost nothing up front
    private func addMilkdropPresetItems(in folder: URL, to menu: NSMenu) {
        guard let view = milkdropView else { return }
        let (subfolders, presets) = Self.folderContents(of: folder, in: view.presets)
        for name in subfolders {
            let item = NSMenuItem(title: name, action: nil, keyEquivalent: "")
            let submenu = NSMenu(title: folder.appendingPathComponent(name, isDirectory: true).path)
            submenu.delegate = self
            item.submenu = submenu
            menu.addItem(item)
        }
        for preset in presets {
            let item = NSMenuItem(title: preset.deletingPathExtension().lastPathComponent,
                                  action: #selector(chooseMilkdropPreset(_:)), keyEquivalent: "")
            item.target = self
            item.representedObject = preset
            item.state = preset == view.currentPresetURL ? .on : .off
            menu.addItem(item)
        }
    }

    /// The folders (sorted as Finder sorts them) and presets right inside `folder`, out of the scanned preset list
    static func folderContents(of folder: URL, in presets: [URL]) -> (subfolders: [String], presets: [URL]) {
        let folderPath = folder.pathComponents
        var subfolders: [String] = []
        var inside: [URL] = []
        for preset in presets {
            let path = preset.pathComponents
            guard path.count > folderPath.count, Array(path.prefix(folderPath.count)) == folderPath else { continue }
            if path.count == folderPath.count + 1 {
                inside.append(preset)
            } else if !subfolders.contains(path[folderPath.count]) {
                subfolders.append(path[folderPath.count])
            }
        }
        return (subfolders.sorted { $0.localizedStandardCompare($1) == .orderedAscending }, inside)
    }

    @objc private func findMilkdropPreset() {
        guard let view = milkdropView else { return }
        let presets = view.presets // a rescan may finish while the dialog is open
        let root = MilkdropView.presetsFolder.pathComponents.count
        let names = presets.map { $0.deletingPathExtension().pathComponents.dropFirst(root).joined(separator: "/") }
        guard let chosen = Win32Dialog.find(title: "Find preset", prompt: "Search for preset:", items: names,
                                            current: view.currentPresetURL.flatMap { presets.firstIndex(of: $0) }),
              let index = view.presets.firstIndex(of: presets[chosen]) else { return }
        applyMilkdropPreset(at: index)
    }

    @objc private func chooseMilkdropPreset(_ item: NSMenuItem) {
        guard let url = item.representedObject as? URL, let index = milkdropView?.presets.firstIndex(of: url) else { return }
        applyMilkdropPreset(at: index)
    }

    private func addChoice(_ title: String, tag: Int, checked: Bool, action: Selector, to menu: NSMenu) {
        let item = NSMenuItem(title: title, action: action, keyEquivalent: "")
        item.target = self
        item.tag = tag
        item.state = checked ? .on : .off
        menu.addItem(item)
    }

    @objc private func chooseBuiltIn(_ item: NSMenuItem) { currentPreset = StudioVisualizerPreset.builtIns[item.tag] }
    @objc private func chooseGoomEffect(_ item: NSMenuItem) { goomView?.forceEffect(item.tag) }

    @objc private func zoomGoom(_ item: NSMenuItem) {
        guard let window, !window.styleMask.contains(.fullScreen) else { return }
        let options = PersistenceManager.shared.state.goomOptions
        let width = goomView?.isCube == true ? GoomView.cubeTextureSize : options.renderWidth
        let height = goomView?.isCube == true ? GoomView.cubeTextureSize : options.renderHeight
        let insets = GenWindowFrameView.insets
        let scale = PersistenceManager.shared.state.interfaceScale.multiplier
        window.setContentSize(NSSize(width: (CGFloat(width * item.tag) + insets.left + insets.right) * scale,
                                     height: (CGFloat(height * item.tag) + insets.top + insets.bottom) * scale))
    }
    
    /// Space: the built-ins (back to the one last shown), MilkDrop, GOOM, AVS
    public func cyclePreset() {
        switch currentPreset {
        case .milkdrop: currentPreset = .goom
        case .goom: currentPreset = .avs
        case .avs: currentPreset = PersistenceManager.shared.state.studioBuiltIn
        default: currentPreset = .milkdrop
        }
    }

}

extension RetroVisualizerView: NSMenuDelegate {
    /// A MilkDrop folder's submenu, its path as the title, filled the first time it opens
    public func menuNeedsUpdate(_ menu: NSMenu) {
        guard menu.items.isEmpty else { return }
        addMilkdropPresetItems(in: URL(fileURLWithPath: menu.title, isDirectory: true), to: menu)
    }
}
