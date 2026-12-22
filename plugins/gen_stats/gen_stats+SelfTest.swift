import Foundation
import ImageIO
import UniformTypeIdentifiers

// build.sh runs this: plays counted as YarixAmp's events tell them, the Top 10, the chart, the window's lines, the play
// keys and the covers, on a database in memory

func selfTest() -> Bool {
    var failed = false
    func check(_ condition: Bool, _ what: String) {
        if !condition {
            log("selftest FAILED: \(what)")
            failed = true
        }
    }

    check(Track.counts(seconds: 100, duration: 200) && !Track.counts(seconds: 99, duration: 200), "half a track counts")
    check(Track.counts(seconds: 240, duration: 1_000) && !Track.counts(seconds: 239, duration: 1_000), "...or 4 minutes of a long one")
    check(!Track.counts(seconds: 20, duration: 20), "a track under 30 s never counts")
    check(Track.counts(seconds: 30, duration: 0) && !Track.counts(seconds: 29, duration: 0), "a radio song counts after 30 s")
    check(Track(title: "Song", artist: "Band ", album: "", url: "/a.mp3", stream: false, station: "").key
          == Track(title: "song", artist: "band", album: "", url: "/b.mp3", stream: false, station: "").key, "one song in two files is one")
    check(Track(title: "Intro", artist: "", album: "", url: "/a.mp3", stream: false, station: "").key == "/a.mp3", "a file without an artist by its path")
    check(Format.time(0) == "0 MIN" && Format.time(30) == "< 1 MIN" && Format.time(48 * 60) == "48 MIN"
          && Format.time(112 * 60) == "1 H 52 MIN" && Format.time(7_200) == "2 H", "times as the window writes them")
    check(Format.plays(1) == "1 PLAY" && Format.plays(24) == "24 PLAYS", "plays as the window writes them")
    for period in Period.allCases {
        let (_, width, _) = Layout.columns(period)
        let left = Layout.columnX(0, period) - Layout.wellX
        let right = Layout.wellX + Layout.wellWidth - Layout.columnX(period.slots - 1, period) - width
        check(left > 0 && abs(left - right) <= 1, "\(period.rawValue): the columns sit in the middle of the well")
        check(Layout.ticks(period).count <= Layout.ticks && Layout.ticks(period).last?.upperBound == period.slots - 1,
              "\(period.rawValue): the last label is under the last column")
    }
    check(Layout.columnX(0, .week) == 16 && Layout.columnX(0, .month) == 18 && Layout.columnX(0, .threeDays) == 20
          && Layout.tickX(0...3, .threeDays) == 20 + (3 * 20 + 14) / 2 - 17, "the columns where the skin draws them")
    var utc = Calendar(identifier: .gregorian)
    utc.timeZone = TimeZone(identifier: "UTC")!
    let afternoon = 1_766_064_600.0 // 2025-12-18 13:30 UTC
    check(StatsPlugin.chartEnd(now: afternoon, slotHours: 6, calendar: utc) == 1_766_080_800
          && StatsPlugin.chartEnd(now: afternoon, slotHours: 24, calendar: utc) == 1_766_102_400,
          "the last column ends at the next 6-hour mark or midnight")

    // A session as YarixAmp tells it
    guard let store = Store(path: ":memory:") else { log("selftest FAILED: no database in memory"); return false }
    let folder = FileManager.default.temporaryDirectory.appendingPathComponent("gen_stats-selftest-\(UUID().uuidString)")
    try? FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
    defer { try? FileManager.default.removeItem(at: folder) }
    let fileA = folder.appendingPathComponent("a.mp3").path, fileB = folder.appendingPathComponent("b.mp3").path
    FileManager.default.createFile(atPath: fileA, contents: Data())
    FileManager.default.createFile(atPath: fileB, contents: Data())
    var now = 0.0
    var sent: [[String: Any]] = []
    let output = Output()
    output.sink = { sent.append($0) }
    // Six hours before tonight's midnight: the session falls on the chart's last day whenever the test runs
    let base = StatsPlugin.chartEnd(now: Date().timeIntervalSince1970, slotHours: 24) - 6 * 3_600
    let plugin = StatsPlugin(store: store, output: output, clock: { now }, wall: { base + now })
    let a: [String: Any] = ["event": "track", "url": fileA, "file": fileA, "title": "One More Time", "artist": "Daft Punk",
                            "album": "Discovery", "duration": 200, "stream": false]
    let b: [String: Any] = ["event": "track", "url": fileB, "file": fileB, "title": "Intro", "artist": "Band", "duration": 300, "stream": false]
    let radio = "http://radio.example/live"
    plugin.handle("hello", ["settings": ["view": "Tracks", "period": "Week"]])
    plugin.handle("track", a)
    plugin.handle("state", ["state": "playing"])
    now += 60
    plugin.handle("track", a) // repeated unchanged: the same play
    now += 60
    plugin.handle("track", b)
    now += 10
    plugin.handle("state", ["state": "paused"])
    now += 500 // paused: not heard
    plugin.handle("track", ["event": "track", "url": radio, "title": "Radio Paradise", "artist": "", "duration": 0, "stream": true])
    plugin.handle("state", ["state": "playing"])
    now += 40
    plugin.handle("track", ["event": "track", "url": radio, "title": "Teardrop", "artist": "Massive Attack", "duration": 0, "stream": true])
    now += 50
    plugin.handle("state", ["state": "stopped"])
    plugin.finish()

    let tracks = store.top(.tracks, since: 0)
    check(tracks.map(\.name) == ["One More Time", "Teardrop", "Intro"], "songs by plays, then time; the station itself isn't a song (\(tracks.map(\.name)))")
    check(tracks.first?.plays == 1 && tracks.first?.seconds == 120 && tracks.first?.detail == "Daft Punk · Discovery",
          "a play heard 2 minutes of 3:20 counts once")
    check(tracks.count == 3 && tracks[2].plays == 0 && tracks[2].seconds == 10, "10 s of a long track: kept, not a play; paused time isn't heard")
    check(tracks.count == 3 && tracks[1].detail == "Massive Attack · on Radio Paradise" && tracks[1].stream && tracks[1].url == radio,
          "a song heard on the radio names its station")
    let stations = store.top(.stations, since: 0)
    check(stations == [Row(name: "Radio Paradise", detail: "1 song heard", plays: 0, seconds: 90, url: radio, stream: true, art: nil)],
          "the station by its time, its name from its first track (\(stations))")
    check(store.top(.artists, since: 0).map(\.name) == ["Daft Punk", "Massive Attack", "Band"], "artists by plays")
    check(store.total(.tracks, since: 0) == (2, 220) && store.total(.stations, since: 0) == (1, 90), "totals, the radio's alone")
    check(store.top(.tracks, since: base + 10_000).isEmpty, "nothing before the period")
    let slots = store.chart(.tracks, start: base - 3_600, slotSeconds: 3_600, count: 3)
    check(slots.map(\.seconds) == [0, 220, 0] && slots.map(\.plays) == [0, 2, 0], "the chart puts each play in its hour (\(slots))")
    let sixPM = Calendar.current.date(from: DateComponents(year: 2026, month: 12, day: 11, hour: 18))!.timeIntervalSince1970
    let tip = StatsPlugin.columnTip(start: sixPM, slotHours: 6, plays: 3, seconds: 720, radio: false)
    check(tip.hasSuffix(", 18:00–00:00: 3 plays, 12 min")
          && StatsPlugin.columnTip(start: sixPM, slotHours: 24, plays: 0, seconds: 0, radio: false).hasSuffix("11 Dec: nothing played")
          && StatsPlugin.columnTip(start: sixPM, slotHours: 24, plays: 0, seconds: 90, radio: true).hasSuffix(": 1 min on the radio"),
          "a column's tooltip: its day, hours, plays and time (\(tip))")

    // The window: one line with all of it, then only what changed
    plugin.draw()
    let first = sent.last?["controls"] as? [[String: Any]] ?? []
    func item(_ id: String, _ key: String) -> Any? { first.first { $0["id"] as? String == id && $0[key] != nil }?[key] }
    check(sent.count == 1 && sent.last?["cmd"] as? String == "skin_set", "one skin_set")
    check(item("name0", "text") as? String == "One More Time" && item("detail0", "text") as? String == "Daft Punk · Discovery"
          && item("value0", "text") as? String == "1 PLAY · 2 MIN", "the first song, big")
    check(item("name1", "text") as? String == "Teardrop" && item("value1", "text") as? String == "1 PLAY"
          && item("bar1", "value") as? Double == 1 && item("bar2", "value") as? Double == 0, "the rest numbered, bars against the first")
    check(item("bar3", "visible") as? Bool == false && item("play3", "enabled") as? Bool == false && item("name3", "text") as? String == "",
          "empty rows: no bar, the key off")
    check(item("play0", "enabled") as? Bool == true && item("art0", "image") as? String == "", "a file there: its key on; no cover yet")
    check(item("week6", "visible") as? Bool == true && item("month0", "visible") as? Bool == false && item("days11", "visible") as? Bool == false,
          "a week: its seven columns, the others hidden")
    check((item("week6", "tip") as? String)?.hasSuffix(": 2 plays, 3 min") == true && item("days0", "tip") == nil,
          "each shown column has its tooltip, the hidden ones none (\(item("week6", "tip") ?? "none"))")
    check(item("week6", "value") as? Double == 1 && item("week0", "value") as? Double == 0 && item("total", "text") as? String == "WEEK · 3 MIN · 2 PLAYS",
          "today's column full, the total")
    check(item("tick6", "text") as? String == "TODAY" && (item("tick0", "at") as? [Int]) == [Layout.tickX(0...0, .week), Layout.tickY],
          "a label under each day, today last")
    plugin.draw()
    check(sent.count == 1, "drawn again unchanged: nothing sent")

    // Play keys: in the playlist it plays there; else it's added, then played once the playlist shows it
    plugin.handle("playlist", ["tracks": [["url": fileB, "index": 3, "stream": false]]])
    plugin.play(2)
    check(sent.last?["cmd"] as? String == "play" && sent.last?["index"] as? Int == 3, "a file in the playlist plays at its place")
    plugin.play(0)
    check(sent.last?["cmd"] as? String == "enqueue" && sent.last?["url"] as? String == URL(fileURLWithPath: fileA).absoluteString,
          "a file not in it is added")
    plugin.handle("playlist", ["tracks": [["url": fileB, "index": 3, "stream": false], ["url": fileA, "index": 4, "stream": false]]])
    check(sent.last?["cmd"] as? String == "play" && sent.last?["index"] as? Int == 4, "...and played when it's there")
    try? FileManager.default.removeItem(atPath: fileA)
    plugin.draw()
    let missing = sent.last?["controls"] as? [[String: Any]] ?? []
    check(missing.contains { $0["id"] as? String == "value0" && $0["text"] as? String == "MISSING" }
          && missing.contains { $0["id"] as? String == "play0" && $0["enabled"] as? Bool == false }, "a file gone: MISSING, its key off")
    let count = sent.count
    plugin.play(0)
    check(sent.count == count, "...and pressing it does nothing")

    // Covers: a small JPEG, kept once for two tracks
    let ctx = CGContext(data: nil, width: 300, height: 200, bitsPerComponent: 8, bytesPerRow: 0, space: CGColorSpaceCreateDeviceRGB(),
                        bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
    ctx.setFillColor(CGColor(red: 1, green: 0.5, blue: 0, alpha: 1))
    ctx.fill(CGRect(x: 0, y: 0, width: 300, height: 200))
    let png = NSMutableData()
    let destination = CGImageDestinationCreateWithData(png, UTType.png.identifier as CFString, 1, nil)!
    CGImageDestinationAddImage(destination, ctx.makeImage()!, nil)
    _ = CGImageDestinationFinalize(destination)
    let thumb = Art.thumbnail(png as Data)
    let decoded = thumb.flatMap { CGImageSourceCreateWithData($0.jpeg as CFData, nil) }.flatMap { CGImageSourceCreateImageAtIndex($0, 0, nil) }
    check(decoded?.width == Art.side && decoded?.height == 64 && (thumb?.jpeg.count ?? .max) < 8_000, "a cover shrinks to 96 px, a few KB")
    if let thumb, let one = store.track(Track(title: "X", artist: "Y", album: "", url: "/x", stream: false, station: "")),
       let two = store.track(Track(title: "Z", artist: "Y", album: "", url: "/z", stream: false, station: "")) {
        store.setArt(track: one, jpeg: thumb.jpeg, hash: thumb.hash)
        store.setArt(track: two, jpeg: thumb.jpeg, hash: thumb.hash)
        check(store.hasArt(track: two) && store.art(1) == thumb.jpeg && store.art(2) == nil, "one cover row for both")
    }
    let long = "Unfinished Sympathy (Paul Oakenfold Mix) - Massive Attack"
    let room = Fit.room(from: Layout.nameX, value: "< 1 MIN")
    let cut = Fit.cut(long, room: room, size: Layout.nameSize)
    check(Fit.cut("Teardrop", room: room, size: Layout.nameSize) == "Teardrop" && cut.hasSuffix("…") && cut.count > 20
          && Fit.width(cut, size: Layout.nameSize) <= room && room - Fit.width(cut, size: Layout.nameSize) < Fit.width("WW", size: Layout.nameSize),
          "a name cut right where its value begins (\(cut))")

    plugin.handle("button", ["event": "button", "key": "reset"])
    check(store.top(.tracks, since: 0).isEmpty && store.total(.tracks, since: 0) == (0, 0) && !store.hasArt(track: 1),
          "Reset statistics: no plays, tracks or covers left")
    if !failed { log("selftest passed") }
    return !failed
}
