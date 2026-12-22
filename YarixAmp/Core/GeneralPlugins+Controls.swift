import CoreGraphics
import Foundation

/// `window.skin`: `skin_text` fills a text control; `window.skin.layout`: `skin_set` moves, hides, turns off and fills controls
/// (text, a bar's level, an image's picture) and gives them tooltips
extension GeneralPluginHost {
    func receiveSkin(_ name: String, _ command: [String: Any], from id: String) -> (code: PluginErrorCode, message: String)? {
        if name == "skin_text" {
            guard let textID = command["id"] as? String, let text = command["text"] as? String else { return (.invalid, "skin_text needs id and text strings") }
            guard let view = windows.skinView(pluginID: id), view.skin.textIDs.contains(textID) else { return (.notFound, "no text \(textID) in the plug-in's skin") }
            view.setText(String(text.prefix(PluginSkin.Constants.maxTextLength)), id: textID)
            return nil
        }
        guard let items = command["controls"] as? [[String: Any]], !items.isEmpty, items.count == (command["controls"] as? [Any])?.count else {
            return (.invalid, "skin_set needs a controls array of objects")
        }
        guard items.count <= PluginSkin.Constants.maxControls else { return (.limit, "control limit exceeded") }
        guard let view = windows.skinView(pluginID: id) else { return (.notFound, "the plug-in has no skinned window") }
        // All checked first, then applied: a bad item changes nothing
        typealias Change = (index: Int, origin: CGPoint?, visible: Bool?, enabled: Bool?, level: Double?, picture: CGImage?, clear: Bool,
                            tip: String?)
        var changes: [Change] = []
        var texts: [(id: String, text: String)] = []
        for item in items {
            let key = item["setting"] as? String, controlID = item["id"] as? String, text = item["text"] as? String
            let origin = PluginSkin.point(item["at"]), visible = PluginManager.strictBool(item["visible"])
            let enabled = PluginManager.strictBool(item["enabled"])
            let level = (item["value"] as? NSNumber).flatMap { PluginManager.strictBool($0) == nil ? $0.doubleValue : nil }
            let image = item["image"] as? String, tip = item["tip"] as? String
            let name = key ?? controlID ?? ""
            guard (key == nil) != (controlID == nil), (origin == nil) == (item["at"] == nil), (visible == nil) == (item["visible"] == nil),
                  (enabled == nil) == (item["enabled"] == nil), (text == nil) == (item["text"] == nil),
                  (level == nil) == (item["value"] == nil), (image == nil) == (item["image"] == nil), (tip == nil) == (item["tip"] == nil),
                  controlID != nil || (text == nil && level == nil && image == nil),
                  origin != nil || visible != nil || enabled != nil || text != nil || level != nil || image != nil || tip != nil else {
                return (.invalid, "each skin_set control needs setting or id, and at, visible, enabled, tip or (with id) text, value or image")
            }
            let indices = view.skin.controls.indices.filter { index in
                let control = view.skin.controls[index]
                return key.map { control.setting == $0 } ?? (control.id == controlID)
            }
            guard !indices.isEmpty else { return (.notFound, "no control \(name) in the plug-in's skin") }
            let kind = view.skin.controls[indices[0]].kind
            if text != nil, kind != .text { return (.invalid, "text fits only a text control, \(name) is \(kind.rawValue)") }
            if let level {
                guard kind == .bar else { return (.invalid, "value fits only a bar, \(name) is \(kind.rawValue)") }
                guard level.isFinite, (0...1).contains(level) else { return (.invalid, "value must be 0...1") }
            }
            var picture: CGImage?
            if let image {
                guard kind == .image else { return (.invalid, "image fits only an image control, \(name) is \(kind.rawValue)") }
                if !image.isEmpty {
                    picture = PluginSkin.picture(base64: image)
                    guard picture != nil else {
                        return (.invalid, "image must be base64 PNG or JPEG, up to \(PluginSkin.Constants.maxPictureBytes >> 10) KB and \(PluginSkin.Constants.maxPictureSide) px a side")
                    }
                }
            }
            if let origin {
                guard indices.count == 1 else { return (.invalid, "at needs one control, \(name) has \(indices.count)") }
                let rect = CGRect(origin: origin, size: view.skin.controls[indices[0]].rect.size)
                guard CGRect(origin: .zero, size: view.skin.size).contains(rect) else { return (.invalid, "at puts \(name) outside the window") }
            }
            let shortTip = tip.map { String($0.prefix(PluginSkin.Constants.maxTextLength)) }
            changes += indices.map { ($0, origin, visible, enabled, level, picture, image?.isEmpty == true, shortTip) }
            if let controlID, let text { texts.append((controlID, String(text.prefix(PluginSkin.Constants.maxTextLength)))) }
        }
        for change in changes {
            view.set(change.index, origin: change.origin, visible: change.visible, enabled: change.enabled, level: change.level,
                     picture: change.picture, clearPicture: change.clear, tip: change.tip)
        }
        if changes.contains(where: { $0.origin != nil || $0.visible != nil || $0.tip != nil }) { view.tipsChanged() }
        texts.forEach { view.setText($0.text, id: $0.id) }
        return nil
    }
}

/// `window.controls`: `window_controls` lays out a lines window's bars, `window_set` changes one control
extension GeneralPluginHost {
    func receiveControls(_ name: String, _ command: [String: Any], from id: String) -> (code: PluginErrorCode, message: String)? {
        guard let windowID = command["window"] as? String else { return (.invalid, "invalid window id") }
        if windows.view(pluginID: id, windowID: windowID) == nil {
            return windows.window(pluginID: id, windowID: windowID) == nil
                ? (.notFound, "unknown window \(windowID)") : (.invalid, "window \(windowID) has no lines")
        }
        if name == "window_set" {
            guard let control = command["id"] as? String else { return (.invalid, "invalid control id") }
            let text = command["text"] as? String
            let value = PluginManager.strictBool(command["value"])
            let enabled = PluginManager.strictBool(command["enabled"])
            guard (text != nil) == (command["text"] != nil), (value != nil) == (command["value"] != nil),
                  (enabled != nil) == (command["enabled"] != nil), text != nil || value != nil || enabled != nil else {
                return (.invalid, "window_set needs text, value or enabled")
            }
            return windows.setControl(control, text: text, value: value, enabled: enabled, pluginID: id, windowID: windowID)
                .map { ($0, $0 == .notFound ? "no control \(control) in window \(windowID)" : "value fits only a check") }
        }
        guard let items = command["controls"] as? [Any] else { return (.invalid, "controls must be an array") }
        guard items.count <= PluginControl.Constants.maxControls else { return (.limit, "control limit exceeded") }
        let controls = items.compactMap { ($0 as? [String: Any]).flatMap(PluginControl.init) }
        guard controls.count == items.count else { return (.invalid, "invalid control") }
        guard Set(controls.map(\.id)).count == controls.count else { return (.invalid, "control ids must be unique") }
        return windows.setControls(controls, pluginID: id, windowID: windowID).map { ($0, "unknown window \(windowID)") }
    }
}
