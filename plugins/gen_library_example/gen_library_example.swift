import Foundation

// Library Example: a plug-in's own section in YarixAmp's Library (`library.source`) whose tracks play through
// `track.resolve`. The catalog here is a fixed list; a music server's plug-in (Plex, Jellyfin...) asks its server
// for the same folders and tracks and builds each stream URL with its token in `resolve`.
//
// Try it: put one.mp3, two.mp3, three.mp3 and cover.jpg in a folder and run `python3 -m http.server 8000` there
// (or set another address in Configure ▸ Music URL). Library ▸ Library Example then browses, searches and plays them.
//
// Blocks in readLine() when idle (~0% CPU). Every event and command is echoed to stderr for Show Log.

let pluginID = "com.example.yarixamp.library"
/// Small on purpose, so the example shows paging (`more`, `offset`); a server's page is a few hundred
let pageSize = 2

struct Track {
    let id, title, artist, album: String
    let duration: Double
}

let tracks: [String: Track] = Dictionary(uniqueKeysWithValues: [
    Track(id: "one", title: "One", artist: "Example Artist", album: "First Album", duration: 0),
    Track(id: "two", title: "Two", artist: "Example Artist", album: "First Album", duration: 0),
    Track(id: "three", title: "Three", artist: "Example Artist", album: "Second Album", duration: 0),
].map { ($0.id, $0) })

/// Folder id → its title, subfolders and tracks, in the order shown; "" is the top of the section
let folders: [String: (title: String, folders: [String], tracks: [String])] = [
    "": ("", ["artists", "playlist/road-trip"], []),
    "artists": ("Artists", ["artist/example"], []),
    "artist/example": ("Example Artist", ["album/first", "album/second"], []),
    "album/first": ("First Album", [], ["one", "two"]),
    "album/second": ("Second Album", [], ["three"]),
    "playlist/road-trip": ("Road trip", [], ["three", "one", "two"]),
]

var musicURL = URL(string: "http://127.0.0.1:8000/")!

func log(_ message: String) {
    fputs("[gen_library_example] \(message)\n", stderr)
    fflush(stderr)
}

func send(_ command: [String: Any]) {
    guard let data = try? JSONSerialization.data(withJSONObject: command),
          let line = String(data: data, encoding: .utf8) else { return }
    fputs(line + "\n", stdout)
    fflush(stdout)
    log("sent: \(line)")
}

func applySettings(_ raw: Any?) {
    guard let text = (raw as? [String: Any])?["music_url"] as? String,
          let url = URL(string: text.hasSuffix("/") ? text : text + "/"), ["http", "https"].contains(url.scheme?.lowercased()) else { return }
    musicURL = url
}

func entry(_ track: Track) -> [String: Any] {
    ["url": "plugin://\(pluginID)/track/\(track.id)", "title": track.title, "artist": track.artist, "album": track.album,
     "duration": track.duration]
}

/// One page of a folder's or a search's items: YarixAmp asks again with `offset` while `more` is true
func answer(_ request: Int, _ all: [[String: Any]], offset: Int) {
    let start = min(max(offset, 0), all.count)
    let end = min(start + pageSize, all.count)
    send(["cmd": "items", "request": request, "items": Array(all[start..<end]), "more": end < all.count])
}

while let line = readLine() {
    log("event: \(line.prefix(300))")
    guard let data = line.data(using: .utf8),
          let obj = try? JSONSerialization.jsonObject(with: data) as? [String: Any],
          let event = obj["event"] as? String else { continue }
    let request = obj["request"] as? Int ?? 0
    let offset = obj["offset"] as? Int ?? 0

    switch event {
    case "hello", "settings":
        applySettings(obj["settings"])

    case "browse":
        // Folder ids come back from YarixAmp as given, but treat them as untrusted all the same
        guard let folder = folders[obj["folder"] as? String ?? ""] else {
            send(["cmd": "items", "request": request, "error": "No such folder"])
            continue
        }
        let items = folder.folders.compactMap { id in folders[id].map { ["folder": id, "title": $0.title] as [String: Any] } }
            + folder.tracks.compactMap { tracks[$0] }.map(entry)
        answer(request, items, offset: offset)

    case "search":
        let query = (obj["query"] as? String ?? "").lowercased()
        let found = tracks.values.filter { "\($0.title) \($0.artist) \($0.album)".lowercased().contains(query) }
        answer(request, found.sorted { $0.title < $1.title }.map(entry), offset: offset)

    case "resolve":
        // The stream is made right before the track plays: a server's plug-in puts its token here, never in the playlist
        guard let url = obj["url"] as? String else { continue }
        let prefix = "plugin://\(pluginID)/track/"
        guard url.hasPrefix(prefix), let track = tracks[String(url.dropFirst(prefix.count))] else {
            send(["cmd": "resolved", "url": url, "error": "This track is no longer in the library"])
            continue
        }
        send(["cmd": "resolved", "url": url, "stream": musicURL.appendingPathComponent("\(track.id).mp3").absoluteString,
              "art": musicURL.appendingPathComponent("cover.jpg").absoluteString])

    case "error":
        log("host error [\(obj["code"] as? String ?? "unknown")] cmd=\(obj["cmd"] as? String ?? "-"): \(obj["message"] as? String ?? "")")

    case "quit":
        exit(0)

    default:
        continue
    }
}
