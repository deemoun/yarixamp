import Foundation

/// An item a plug-in put in the playlist's item menu
struct PluginMenuItem: Equatable {
    let pluginID: String
    let id: String
    let title: String
}

/// `menu.items`: a plug-in's own items at the bottom of the playlist's item menu. Picking one sends the plug-in the
/// selected entries; what it does with them (Finder tags, a folder to open) is the plug-in's. `playlist.selection`:
/// the selected entries each time the selection settles, for a window that follows it.
extension GeneralPluginHost {
    /// The running plug-ins' items, by plug-in title, each plug-in's in the order it sent them
    var playlistMenuItems: [PluginMenuItem] {
        func title(_ id: String) -> String { plugins[id]?.title ?? id }
        return processes.keys.sorted { title($0).localizedCaseInsensitiveCompare(title($1)) == .orderedAscending }
            .flatMap { menus[$0] ?? [] }
    }

    /// The `menu` command: replaces all of the plug-in's items; `[]` removes them. A bad item changes nothing
    func receiveMenu(_ command: [String: Any], from id: String) -> (code: PluginErrorCode, message: String)? {
        guard let raw = command["items"] as? [Any] else { return (.invalid, "menu needs an items array") }
        guard raw.count <= Constants.menuItemLimit else { return (.limit, "at most \(Constants.menuItemLimit) menu items") }
        var items: [PluginMenuItem] = []
        for entry in raw {
            let limits = PluginWindowManager.Constants.self
            guard let item = entry as? [String: Any], let itemID = item["id"] as? String, !itemID.isEmpty,
                  itemID.count <= limits.maxIDLength, itemID.unicodeScalars.allSatisfy(limits.idCharacters.contains),
                  !items.contains(where: { $0.id == itemID }) else {
                return (.invalid, "each menu item needs a unique id of letters, digits, _ and -, up to \(limits.maxIDLength)")
            }
            guard let title = item["title"] as? String, !title.trimmingCharacters(in: .whitespaces).isEmpty else {
                return (.invalid, "each menu item needs a title")
            }
            items.append(PluginMenuItem(pluginID: id, id: itemID, title: String(title.prefix(limits.maxTitleLength))))
        }
        menus[id] = items
        return nil
    }

    /// The user picked the item: its plug-in gets the selected entries
    func pick(_ item: PluginMenuItem) {
        guard menus[item.pluginID]?.contains(item) == true, let process = processes[item.pluginID] else { return }
        process.send(["event": "menu_click", "id": item.id, "tracks": actions.selection().map(trackFields)])
    }

    private var selectionReaders: [String] {
        processes.keys.filter { plugins[$0]?.requires.contains(Constants.selectionCapability) == true }
    }

    /// Called on every change to the selection; the event goes out once, `selectionDelay` after the first of a burst
    func selectionChanged() {
        guard !selectionScheduled, !selectionReaders.isEmpty else { return }
        selectionScheduled = true
        DispatchQueue.main.asyncAfter(deadline: .now() + Constants.selectionDelay) { [weak self] in
            guard let self else { return }
            selectionScheduled = false
            let event = selectionEvent()
            selectionReaders.forEach { self.processes[$0]?.send(event) }
        }
    }

    func sendSelection(to id: String) {
        guard selectionReaders.contains(id) else { return }
        processes[id]?.send(selectionEvent())
    }

    private func selectionEvent() -> [String: Any] {
        ["event": "selection", "tracks": actions.selection().map(trackFields)]
    }
}
