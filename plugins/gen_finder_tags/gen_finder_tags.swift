import Foundation

enum Constants {
    static let windowID = "tags"
    static let windowTitle = "Finder Tags"
    static let windowHeight = 232
    static let menuID = "tags"
    static let menuTitle = "Finder Tags..."
    /// Where Finder keeps a file's tags: a binary plist of strings "name\n<colour number>"
    static let attribute = "com.apple.metadata:_kMDItemUserTags"
    static let maxFiles = 2000
    static let maxTagLength = 100
    // shortcut: only the first 100 selected files are watched for changes made in Finder, raise if people tag bigger batches
    static let maxWatched = 100
    /// Changes to watched files within this time redraw once: writing a tag to many files fires an event per file
    static let redrawDelay: TimeInterval = 0.2
}

/// Finder's seven colour tags in its menu order, with the colour numbers it writes after each name
let colors: [(name: String, number: Int)] = [("Red", 6), ("Orange", 7), ("Yellow", 5), ("Green", 2), ("Blue", 4), ("Purple", 3), ("Gray", 1)]
/// A dot of each colour number for the lines: the window draws plain text, and emoji keep their colour
let dots: [Int: String] = [6: "🔴", 7: "🟠", 5: "🟡", 2: "🟢", 4: "🔵", 3: "🟣", 1: "⚪"]

private func send(_ object: [String: Any]) {
    guard var data = try? JSONSerialization.data(withJSONObject: object, options: [.sortedKeys]) else { return }
    data.append(0x0a)
    FileHandle.standardOutput.write(data)
}

struct Tag: Equatable {
    let name: String
    let color: Int

    /// "Red\n6" as Finder writes it; a tag without a colour may have no number
    init(_ raw: String) {
        let parts = raw.split(separator: "\n", maxSplits: 1, omittingEmptySubsequences: false)
        name = String(parts[0])
        color = parts.count > 1 ? Int(parts[1]) ?? 0 : 0
    }

    init(name: String, color: Int) {
        self.name = name
        self.color = color
    }

    var raw: String { "\(name)\n\(color)" }
}

/// A file's Finder tags, read and written as Finder does
enum TagFile {
    static func read(_ path: String) -> [Tag] {
        let size = getxattr(path, Constants.attribute, nil, 0, 0, 0)
        guard size > 0 else { return [] }
        var data = Data(count: size)
        let read = data.withUnsafeMutableBytes { getxattr(path, Constants.attribute, $0.baseAddress, size, 0, 0) }
        guard read == size, let names = try? PropertyListSerialization.propertyList(from: data, format: nil) as? [String] else { return [] }
        return names.map(Tag.init)
    }

    /// Replaces the file's tags; none removes the attribute
    static func write(_ tags: [Tag], to path: String) throws {
        if tags.isEmpty {
            guard removexattr(path, Constants.attribute, 0) == 0 || errno == ENOATTR else { throw error() }
            return
        }
        let data = try PropertyListSerialization.data(fromPropertyList: tags.map(\.raw), format: .binary, options: 0)
        let result = data.withUnsafeBytes { setxattr(path, Constants.attribute, $0.baseAddress, data.count, 0, 0) }
        guard result == 0 else { throw error() }
    }

    private static func error() -> Error {
        NSError(domain: NSPOSIXErrorDomain, code: Int(errno), userInfo: [NSLocalizedDescriptionKey: String(cString: strerror(errno))])
    }
}

final class FinderTagsPlugin {
    private var files: [String] = []
    /// The tags each line stands for: the colours, then the files' other tags
    private var lineTags: [Tag] = []
    private var status = ""
    private var shown = false
    private var watchers: [DispatchSourceFileSystemObject] = []
    private var redrawPending = false
    /// Events and file changes are handled one at a time
    private let queue = DispatchQueue(label: "YarixAmpFinderTags")

    /// The colour tags under the names this Mac's Finder shows them ("Красный" on a Mac set up in Russian)
    // shortcut: assumes the user kept Finder's seven favourites in their default order and colours, read them from Finder's tag list if that changes
    /// Read on each redraw: tags renamed in Finder's settings show up at once
    private var colorTags: [Tag] {
        let names = (UserDefaults(suiteName: "com.apple.finder")?.stringArray(forKey: "FavoriteTagNames") ?? []).filter { !$0.isEmpty }
        return colors.enumerated().map { Tag(name: names.count == colors.count ? names[$0] : $1.name, color: $1.number) }
    }

    func run() {
        while let line = readLine() {
            guard let data = line.data(using: .utf8),
                  let event = try? JSONSerialization.jsonObject(with: data) as? [String: Any],
                  let name = event["event"] as? String else { continue }
            if name == "quit" { break }
            queue.sync { handle(name, event) }
        }
        exit(0)
    }

    private func handle(_ name: String, _ event: [String: Any]) {
        switch name {
        case "hello":
            send(["cmd": "menu", "items": [["id": Constants.menuID, "title": Constants.menuTitle]]])
            send(["cmd": "window", "id": Constants.windowID, "title": Constants.windowTitle, "height": Constants.windowHeight])
            send(["cmd": "window_controls", "window": Constants.windowID, "controls": [
                ["id": "name", "type": "edit", "text": ""],
                ["id": "add", "type": "button", "text": "Add"],
                ["id": "status", "type": "label", "text": "", "bar": "bottom"],
            ]])
        case "menu_click":
            guard event["id"] as? String == Constants.menuID else { return }
            pick(event["tracks"] as? [[String: Any]] ?? [])
            draw()
            send(["cmd": "window_show", "window": Constants.windowID])
        case "selection":
            // The window follows the entry clicked in the playlist
            pick(event["tracks"] as? [[String: Any]] ?? [])
            if shown { draw() }
        case "window_shown":
            shown = true
            draw()
        case "window_hidden":
            shown = false
            watch()
        case "window_click":
            guard let line = (event["line"] as? NSNumber)?.intValue, lineTags.indices.contains(line) else { return }
            toggle(lineTags[line])
        case "window_control":
            guard let text = (event["values"] as? [String: Any])?["name"] as? String else { return }
            let name = String(text.trimmingCharacters(in: .whitespacesAndNewlines).replacingOccurrences(of: "\n", with: " ").prefix(Constants.maxTagLength))
            guard !name.isEmpty else { return }
            // A colour's name or a tag the files have keeps its colour
            add(lineTags.first { $0.name.caseInsensitiveCompare(name) == .orderedSame } ?? Tag(name: name, color: 0))
            send(["cmd": "window_set", "window": Constants.windowID, "id": "name", "text": ""])
        default:
            break
        }
    }

    /// A file's own path; streams and server tracks (http) have nothing in Finder
    private func pick(_ tracks: [[String: Any]]) {
        var seen = Set<String>()
        files = Array(tracks.compactMap { $0["url"] as? String }.filter { $0.hasPrefix("/") && seen.insert($0).inserted }.prefix(Constants.maxFiles))
        status = summary
    }

    /// While the window is shown, a tag changed in Finder redraws it
    private func watch() {
        watchers.forEach { $0.cancel() }
        watchers = []
        guard shown else { return }
        for file in files.prefix(Constants.maxWatched) {
            let descriptor = open(file, O_EVTONLY)
            guard descriptor >= 0 else { continue }
            let watcher = DispatchSource.makeFileSystemObjectSource(fileDescriptor: descriptor, eventMask: [.attrib, .delete, .rename], queue: queue)
            watcher.setEventHandler { [weak self] in self?.scheduleRedraw() }
            watcher.setCancelHandler { close(descriptor) }
            watcher.resume()
            watchers.append(watcher)
        }
    }

    private func scheduleRedraw() {
        guard !redrawPending else { return }
        redrawPending = true
        queue.asyncAfter(deadline: .now() + Constants.redrawDelay) { [weak self] in
            guard let self else { return }
            redrawPending = false
            if shown { draw() }
        }
    }

    private var summary: String {
        switch files.count {
        case 0: "No files selected: streams have no Finder tags."
        case 1: "1 file: " + (files[0] as NSString).lastPathComponent
        default: "\(files.count) files"
        }
    }

    /// "[x]" every file has the tag, "[-]" some do, "[  ]" none
    private func draw() {
        let tags = files.map(TagFile.read)
        let colorTags = self.colorTags
        var others: [Tag] = []
        for tag in tags.joined() where !colorTags.contains(where: { $0.name == tag.name }) && !others.contains(where: { $0.name == tag.name }) {
            others.append(tag)
        }
        lineTags = colorTags + others
        let lines = lineTags.map { tag -> String in
            let count = tags.filter { $0.contains { $0.name == tag.name } }.count
            let mark = files.isEmpty || count == 0 ? "[  ]" : count == files.count ? "[x]" : "[-]"
            return "\(mark) " + (dots[tag.color].map { $0 + " " } ?? "") + tag.name
        }
        send(["cmd": "window_lines", "window": Constants.windowID, "lines": lines])
        send(["cmd": "window_set", "window": Constants.windowID, "id": "status", "text": status])
        watch() // a file Finder replaced is watched again
    }

    /// Off when every file has it, else on for all
    private func toggle(_ tag: Tag) {
        let all = !files.isEmpty && files.allSatisfy { TagFile.read($0).contains { $0.name == tag.name } }
        if all { change { $0.filter { $0.name != tag.name } } } else { add(tag) }
    }

    private func add(_ tag: Tag) {
        change { $0.contains { $0.name == tag.name } ? $0 : $0 + [tag] }
    }

    /// Rewrites each file's tags; other tags stay as they were
    private func change(_ edit: ([Tag]) -> [Tag]) {
        var failed: [(String, Error)] = []
        for file in files {
            let old = TagFile.read(file)
            let new = edit(old)
            guard new != old else { continue }
            do { try TagFile.write(new, to: file) } catch { failed.append((file, error)) }
        }
        if let (file, error) = failed.first {
            let name = (file as NSString).lastPathComponent
            status = failed.count == 1 ? "Could not tag \(name): \(error.localizedDescription)"
                : "Could not tag \(failed.count) files: \(error.localizedDescription)"
        } else {
            status = summary
        }
        draw()
    }
}

/// Tags written to a scratch file and read back, as Finder stores them
func selfTest() {
    func check(_ ok: Bool, _ what: String) {
        guard ok else { FileHandle.standardError.write(Data("selftest failed: \(what)\n".utf8)); exit(1) }
    }
    func checkThrows(_ body: () throws -> Void, _ what: String) {
        do { try body(); check(false, what) } catch {}
    }
    let file = FileManager.default.temporaryDirectory.appendingPathComponent("gen_finder_tags-\(UUID().uuidString)").path
    FileManager.default.createFile(atPath: file, contents: Data())
    defer { try? FileManager.default.removeItem(atPath: file) }
    check(TagFile.read(file).isEmpty, "a new file has no tags")
    check(Tag("Red\n6") == Tag(name: "Red", color: 6) && Tag("Pick") == Tag(name: "Pick", color: 0), "Finder's format parsed")
    try! TagFile.write([Tag(name: "Красный", color: 6), Tag(name: "Pick", color: 0)], to: file)
    check(TagFile.read(file) == [Tag(name: "Красный", color: 6), Tag(name: "Pick", color: 0)], "tags read back with their colours")
    let names = (try? URL(fileURLWithPath: file).resourceValues(forKeys: [.tagNamesKey]).tagNames) ?? []
    check(names == ["Красный", "Pick"], "macOS reads the tags written (\(names))")
    // The window's watch: a tag written, as Finder does, comes as an attribute change
    let changed = DispatchSemaphore(value: 0)
    let descriptor = open(file, O_EVTONLY)
    let watcher = DispatchSource.makeFileSystemObjectSource(fileDescriptor: descriptor, eventMask: .attrib, queue: .global())
    watcher.setEventHandler { changed.signal() }
    watcher.setCancelHandler { close(descriptor) }
    watcher.resume()
    try! TagFile.write([], to: file)
    check(changed.wait(timeout: .now() + 2) == .success, "a tag change wakes the watch")
    watcher.cancel()
    check(TagFile.read(file).isEmpty, "no tags removes the attribute")
    try! TagFile.write([], to: file)
    checkThrows({ try TagFile.write([Tag(name: "A", color: 0)], to: file + ".missing") }, "a missing file is an error")
    print("gen_finder_tags selftest: ok")
}

@main
enum Main {
    static func main() {
        if CommandLine.arguments.contains("--selftest") { selfTest() } else { FinderTagsPlugin().run() }
    }
}
