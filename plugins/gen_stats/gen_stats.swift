import AppKit

// Listening Stats: what you play, counted on this Mac. Every play goes into a SQLite file (gen_stats+Store.swift) with
// how long it was heard; the skinned window shows the Top 10 songs, artists or stations of the last 3 days, week or
// month, a chart of listening time, each song's cover (kept as a small JPEG in the same file) and a key to play it
// again. Nothing leaves the Mac.

enum Constants {
    static let skinWindow = "@skin"
    static let viewKey = "view"
    static let periodKey = "period"
    /// Configure ▸ Reset statistics... (a `button` setting, its warning accepted)
    static let resetKey = "reset"
    /// ~/Library/Application Support/<this>/stats.sqlite; `YARIXAMP_STATS_DB` points elsewhere (`:memory:` for the check)
    static let dataFolder = "YarixAmp/Plugins/com.yarixamp.plugin.stats"
    static let databaseFile = "stats.sqlite"
    static let databaseEnvironment = "YARIXAMP_STATS_DB"
    /// A play shorter than this (skipped at once) isn't kept
    static let minSeconds = 1.0
    /// Changes in a burst (skipping through tracks) draw the window once
    static let drawDelay: TimeInterval = 0.2
    static let rows = 10
    static let day: Double = 86_400
}

/// The chart's places, as skin/build_skin_in_figcraft.py draws them (1x points): each period has its own columns
enum Layout {
    /// A row's name (and the first's detail line) runs from here to `lineEnd`, cut where its value begins
    static let nameX: CGFloat = 28, detailX: CGFloat = 48, lineEnd: CGFloat = 244, valueGap: CGFloat = 6
    static let nameSize: CGFloat = 7, detailSize: CGFloat = 6.5, valueSize: CGFloat = 6.5
    static let wellX = 6
    static let wellWidth = 263
    static let tickY = 100
    static let tickWidth = 34
    static let ticks = 7

    /// The skin's ids of a period's columns (`week0`...) and their width and spacing
    static func columns(_ period: Period) -> (id: String, width: Int, pitch: Int) {
        switch period {
        case .threeDays: ("days", 14, 20)
        case .week: ("week", 26, 36)
        case .month: ("month", 6, 8)
        }
    }

    static func columnX(_ index: Int, _ period: Period) -> Int {
        let (_, width, pitch) = columns(period)
        return wellX + (wellWidth - ((period.slots - 1) * pitch + width)) / 2 + index * pitch
    }

    /// The labels under the chart, by the columns each one names: every day of a week; the three days, each over its
    /// four columns; a month's weeks
    static func ticks(_ period: Period) -> [ClosedRange<Int>] {
        switch period {
        case .threeDays: [0...3, 4...7, 8...11]
        case .week: (0..<7).map { $0...$0 }
        case .month: [0...0, 7...7, 14...14, 21...21, 29...29]
        }
    }

    /// A label's left edge: centred under its columns, kept inside the well
    static func tickX(_ columns: ClosedRange<Int>, _ period: Period) -> Int {
        let middle = (columnX(columns.lowerBound, period) + columnX(columns.upperBound, period) + Self.columns(period).width) / 2
        return min(max(middle - tickWidth / 2, wellX), wellX + wellWidth - tickWidth)
    }
}

final class Output: @unchecked Sendable {
    private let lock = NSLock()
    /// The self-test reads the lines here instead of stdout
    var sink: (([String: Any]) -> Void)?

    func send(_ object: [String: Any]) {
        if let sink { return sink(object) }
        guard JSONSerialization.isValidJSONObject(object),
              var data = try? JSONSerialization.data(withJSONObject: object, options: [.sortedKeys]) else { return }
        data.append(0x0a)
        lock.lock()
        FileHandle.standardOutput.write(data)
        lock.unlock()
    }
}

func log(_ text: String) {
    FileHandle.standardError.write(Data("gen_stats: \(text)\n".utf8))
}

/// Text measured in the font YarixAmp draws skin text in, to cut a name right before the value beside it
enum Fit {
    static func width(_ text: String, size: CGFloat, bold: Bool = true) -> CGFloat {
        NSAttributedString(string: text, attributes: [.font: NSFont.systemFont(ofSize: size, weight: bold ? .bold : .regular)]).size().width
    }

    /// `text` whole when it fits `room`, else its longest start that fits with "…"
    static func cut(_ text: String, room: CGFloat, size: CGFloat, bold: Bool = true) -> String {
        guard width(text, size: size, bold: bold) > room else { return text }
        let letters = Array(text)
        func shortened(_ count: Int) -> String { String(letters[..<count]).trimmingCharacters(in: .whitespaces) + "…" }
        var low = 0, high = letters.count - 1
        while low < high {
            let middle = (low + high + 1) / 2
            if width(shortened(middle), size: size, bold: bold) <= room { low = middle } else { high = middle - 1 }
        }
        return shortened(low)
    }

    /// The room a line's text has left of its value
    static func room(from x: CGFloat, value: String) -> CGFloat {
        Layout.lineEnd - x - (value.isEmpty ? 0 : width(value, size: Layout.valueSize) + Layout.valueGap)
    }
}

enum Format {
    static func time(_ seconds: Double) -> String {
        let minutes = Int(seconds / 60)
        if minutes < 1 { return seconds > 0 ? "< 1 MIN" : "0 MIN" }
        if minutes < 60 { return "\(minutes) MIN" }
        return minutes % 60 == 0 ? "\(minutes / 60) H" : "\(minutes / 60) H \(minutes % 60) MIN"
    }

    static func plays(_ count: Int) -> String { count == 1 ? "1 PLAY" : "\(count) PLAYS" }
}

final class StatsPlugin: @unchecked Sendable {
    let output: Output
    let queue = DispatchQueue(label: "YarixAmpListeningStats")
    private var store: Store?
    /// Monotonic seconds for how long something played, the wall clock for when
    private let clock: () -> TimeInterval
    private let wall: () -> Double

    var view = View.tracks
    var period = Period.week
    private var shown = false
    private var drawPending = false

    // What plays now
    private var current: Track?
    private var duration = 0.0
    private var trackID: Int64?
    private var listenID: Int64?
    private var heard = 0.0
    private var playingSince: TimeInterval?
    private var playing = false

    // The playlist: where each file or station is, the stations' names
    private var playlistIndex: [String: Int] = [:]
    private var stationNames: [String: String] = [:]
    private var pendingPlay: String?

    // What the window shows now, so each skin_set sends only changes
    private var sentTexts: [String: String] = [:]
    private var sentLevels: [String: Double] = [:]
    private var sentTips: [String: String] = [:]
    private var sentArt: [String: Int64] = [:]
    private var sentVisible: [String: Bool] = [:]
    private var sentEnabled: [String: Bool] = [:]
    private var sentTickPeriod: Period?
    private(set) var rowURLs: [(url: String, stream: Bool)] = []

    init(store: Store?, output: Output = Output(), clock: @escaping () -> TimeInterval = { ProcessInfo.processInfo.systemUptime },
         wall: @escaping () -> Double = { Date().timeIntervalSince1970 }) {
        self.store = store
        self.output = output
        self.clock = clock
        self.wall = wall
    }

    static func databasePath() -> String? {
        if let path = ProcessInfo.processInfo.environment[Constants.databaseEnvironment], !path.isEmpty { return path }
        guard let support = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask).first else { return nil }
        let folder = support.appendingPathComponent(Constants.dataFolder)
        try? FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        return folder.appendingPathComponent(Constants.databaseFile).path
    }

    func run() {
        while let line = readLine() {
            guard let data = line.data(using: .utf8),
                  let event = try? JSONSerialization.jsonObject(with: data) as? [String: Any],
                  let name = event["event"] as? String else { continue }
            queue.sync { handle(name, event) }
            if name == "quit" { break }
        }
        queue.sync { finish() }
        exit(0)
    }

    func handle(_ name: String, _ event: [String: Any]) {
        switch name {
        case "hello", "settings":
            let settings = event["settings"] as? [String: Any] ?? [:]
            view = (settings[Constants.viewKey] as? String).flatMap(View.init) ?? view
            period = (settings[Constants.periodKey] as? String).flatMap(Period.init) ?? period
            scheduleDraw()
        case "track":
            track(event)
        case "state":
            state(event["state"] as? String ?? "")
        case "playlist":
            readPlaylist(event["tracks"] as? [[String: Any]] ?? [])
        case "window_shown" where event["window"] as? String == Constants.skinWindow:
            shown = true
            forget()
            scheduleDraw()
        case "window_hidden" where event["window"] as? String == Constants.skinWindow:
            shown = false
        case "button" where event["key"] as? String == Constants.resetKey:
            reset()
        case "skin_click":
            if let id = event["id"] as? String, id.hasPrefix("play"), let row = Int(id.dropFirst(4)) { play(row) }
        case "quit":
            finish()
        default:
            break
        }
    }

    // MARK: Counting

    private func track(_ event: [String: Any]) {
        guard let url = event["url"] as? String else { return }
        let stream = event["stream"] as? Bool ?? false
        let title = event["title"] as? String ?? "", artist = event["artist"] as? String ?? ""
        // A station's first `track` is its name from the playlist; later ones are the songs it names
        if stream, artist.isEmpty, stationNames[url] == nil { stationNames[url] = title }
        let next = Track(title: title, artist: artist, album: event["album"] as? String ?? "", url: url, stream: stream,
                         station: stream ? stationNames[url] ?? URL(string: url)?.host ?? url : "")
        guard next.key != current?.key || next.url != current?.url else { return } // YarixAmp repeats an unchanged track
        finish()
        current = next
        duration = (event["duration"] as? NSNumber)?.doubleValue ?? 0
        if playing { playingSince = clock() }
    }

    private func state(_ state: String) {
        let now = state == "playing"
        guard now != playing else { return }
        if now {
            playing = true
            playingSince = clock()
        } else {
            checkpoint()
            playing = false
            playingSince = nil
            scheduleDraw()
        }
    }

    /// The time heard so far into the database (a row made once something is heard)
    private func checkpoint() {
        guard let current, let store else { return }
        if let since = playingSince {
            let now = clock()
            heard += max(0, now - since)
            playingSince = now
        }
        guard heard >= Constants.minSeconds else { return }
        if listenID == nil, let id = store.track(current) {
            trackID = id
            listenID = store.startListen(track: id, at: wall() - heard)
            if !current.stream, !store.hasArt(track: id) { fetchArt(for: id, path: current.url) }
        }
        // A station heard without song titles adds time, not plays
        let song = !(current.stream && current.artist.isEmpty)
        if let listenID { store.updateListen(listenID, seconds: heard, counted: song && Track.counts(seconds: heard, duration: duration)) }
    }

    /// Reset statistics: the history goes, what plays now counts from here
    func reset() {
        store?.reset()
        trackID = nil
        listenID = nil
        heard = 0
        if playing { playingSince = clock() }
        forget() // new rows reuse the old ids, covers' too
        scheduleDraw()
    }

    /// The play ends: kept when it was heard, the next one starts from zero
    func finish() {
        checkpoint()
        if current != nil { scheduleDraw() }
        current = nil
        trackID = nil
        listenID = nil
        heard = 0
        playingSince = nil
    }

    private func fetchArt(for track: Int64, path: String) {
        Task.detached { [self] in
            guard let art = await Art.thumbnail(forFile: path) else { return }
            queue.async { [self] in
                store?.setArt(track: track, jpeg: art.jpeg, hash: art.hash)
                scheduleDraw()
            }
        }
    }

    // MARK: Playing a row

    private func readPlaylist(_ tracks: [[String: Any]]) {
        playlistIndex = [:]
        for track in tracks {
            guard let url = track["url"] as? String, let index = (track["index"] as? NSNumber)?.intValue else { continue }
            if playlistIndex[url] == nil { playlistIndex[url] = index }
            if track["stream"] as? Bool == true, let title = track["title"] as? String, !title.isEmpty { stationNames[url] = title }
        }
        if let wanted = pendingPlay, let index = playlistIndex[wanted] {
            pendingPlay = nil
            output.send(["cmd": "play", "index": index])
        }
    }

    /// The row's song or station: played where it is in the playlist, else added to its end and played from there
    func play(_ row: Int) {
        guard rowURLs.indices.contains(row) else { return }
        let (url, stream) = rowURLs[row]
        guard !url.isEmpty, stream || FileManager.default.fileExists(atPath: url) else { return }
        if let index = playlistIndex[url] {
            output.send(["cmd": "play", "index": index])
        } else {
            pendingPlay = url
            output.send(["cmd": "enqueue", "url": stream ? url : URL(fileURLWithPath: url).absoluteString])
        }
    }

    // MARK: The window

    private func scheduleDraw() {
        guard shown, !drawPending else { return }
        drawPending = true
        queue.asyncAfter(deadline: .now() + Constants.drawDelay) { [self] in
            drawPending = false
            draw()
        }
    }

    /// After the window opens: everything is sent again
    private func forget() {
        sentTexts = [:]
        sentLevels = [:]
        sentTips = [:]
        sentArt = [:]
        sentVisible = [:]
        sentEnabled = [:]
        sentTickPeriod = nil
    }

    func draw() {
        guard let store else { return }
        checkpoint()
        let now = wall()
        let since = now - Double(period.days) * Constants.day
        let rows = store.top(view, since: since, limit: Constants.rows)
        var controls: [[String: Any]] = []
        func text(_ id: String, _ value: String) {
            guard sentTexts[id] != value else { return }
            sentTexts[id] = value
            controls.append(["id": id, "text": value])
        }
        func level(_ id: String, _ value: Double) {
            let value = (min(1, max(0, value)) * 1000).rounded() / 1000
            guard sentLevels[id] != value else { return }
            sentLevels[id] = value
            controls.append(["id": id, "value": value])
        }
        func tip(_ id: String, _ value: String) {
            guard sentTips[id] != value else { return }
            sentTips[id] = value
            controls.append(["id": id, "tip": value])
        }
        func visible(_ id: String, _ value: Bool) {
            guard sentVisible[id] != value else { return }
            sentVisible[id] = value
            controls.append(["id": id, "visible": value])
        }
        func enabled(_ id: String, _ value: Bool) {
            guard sentEnabled[id] != value else { return }
            sentEnabled[id] = value
            controls.append(["id": id, "enabled": value])
        }
        func art(_ id: String, _ value: Int64?) {
            let key = value ?? 0
            guard sentArt[id] != key else { return }
            sentArt[id] = key
            controls.append(["id": id, "image": value.flatMap(store.art)?.base64EncodedString() ?? ""])
        }

        // The Top 10: the first with its cover big, the bars against it
        let byTime = view == .stations || rows.allSatisfy { $0.plays == 0 }
        let top = rows.first.map { byTime ? $0.seconds : Double($0.plays) } ?? 0
        rowURLs = []
        for index in 0..<Constants.rows {
            let row = rows.indices.contains(index) ? rows[index] : nil
            let available = row.map { !$0.url.isEmpty && ($0.stream || FileManager.default.fileExists(atPath: $0.url)) } ?? false
            rowURLs.append((row?.url ?? "", row?.stream ?? false))
            let amount = row.map { byTime ? $0.seconds : Double($0.plays) } ?? 0
            visible("bar\(index)", row != nil)
            level("bar\(index)", top > 0 ? amount / top : 0)
            var value = ""
            if let row {
                if !available && !row.url.isEmpty {
                    value = "MISSING"
                } else if byTime {
                    value = Format.time(row.seconds)
                } else {
                    value = index == 0 ? "\(Format.plays(row.plays)) · \(Format.time(row.seconds))" : Format.plays(row.plays)
                }
            }
            text("value\(index)", value)
            // The first's value is on its detail line, the others' on the name's; the order says the rank
            let name = index == 0 && row == nil ? "Nothing played yet" : row?.name ?? ""
            if index == 0 {
                text("name0", name)
                let detail = row?.detail ?? "Play something: it's counted here, on this Mac"
                text("detail0", Fit.cut(detail, room: Fit.room(from: Layout.detailX, value: value), size: Layout.detailSize, bold: false))
            } else {
                text("name\(index)", Fit.cut(name, room: Fit.room(from: Layout.nameX, value: value), size: Layout.nameSize))
            }
            art("art\(index)", view == .stations ? nil : row?.art)
            enabled("play\(index)", available)
        }

        // The chart: listening time per 6 hours or per day, the last column now; the other periods' columns hidden
        let count = period.slots, slot = Double(period.slotHours) * 3600
        let end = Self.chartEnd(now: now, slotHours: period.slotHours)
        let start = end - Double(count) * slot
        let values = store.chart(view, start: start, slotSeconds: slot, count: count)
        let peak = values.map(\.seconds).max() ?? 0
        for other in Period.allCases {
            let prefix = Layout.columns(other).id
            for index in 0..<other.slots {
                visible("\(prefix)\(index)", other == period)
                guard other == period else { continue }
                level("\(prefix)\(index)", peak > 0 ? values[index].seconds / peak : 0)
                tip("\(prefix)\(index)", Self.columnTip(start: start + Double(index) * slot, slotHours: period.slotHours,
                                                         plays: values[index].plays, seconds: values[index].seconds, radio: view == .stations))
            }
        }
        let ticks = Layout.ticks(period)
        let formatter = DateFormatter()
        formatter.locale = Self.english
        formatter.dateFormat = period == .month ? "d MMM" : "EEE"
        for index in 0..<Layout.ticks {
            let id = "tick\(index)"
            guard ticks.indices.contains(index) else {
                visible(id, false)
                continue
            }
            let columns = ticks[index]
            if sentTickPeriod != period { controls.append(["id": id, "at": [Layout.tickX(columns, period), Layout.tickY]]) }
            visible(id, true)
            let day = Date(timeIntervalSince1970: start + Double(columns.lowerBound) * slot)
            text(id, index == ticks.count - 1 ? "TODAY" : formatter.string(from: day).uppercased())
        }
        sentTickPeriod = period

        let total = store.total(view, since: since)
        let heard = view == .stations ? "\(Format.time(total.seconds)) ON THE RADIO" : "\(Format.time(total.seconds)) · \(Format.plays(total.plays))"
        text("total", "\(period.rawValue.uppercased()) · \(heard)")

        if !controls.isEmpty { output.send(["cmd": "skin_set", "controls": controls]) }
    }

    /// English like the rest of the window (TODAY, PLAYS)
    static let english = Locale(identifier: "en_US_POSIX")
    private static let dayFormat: DateFormatter = { let f = DateFormatter(); f.locale = english; f.dateFormat = "EEE d MMM"; return f }()
    private static let hourFormat: DateFormatter = { let f = DateFormatter(); f.locale = english; f.dateFormat = "HH:mm"; return f }()

    /// A column's tooltip: its day (and hours, for a 6-hour column) and what played then
    static func columnTip(start: Double, slotHours: Int, plays: Int, seconds: Double, radio: Bool) -> String {
        let begin = Date(timeIntervalSince1970: start)
        var when = dayFormat.string(from: begin)
        if slotHours < 24 {
            when += ", \(hourFormat.string(from: begin))–\(hourFormat.string(from: begin.addingTimeInterval(Double(slotHours) * 3600)))"
        }
        guard seconds > 0 else { return "\(when): nothing played" }
        let time = Format.time(seconds).lowercased()
        if radio { return "\(when): \(time) on the radio" }
        return plays > 0 ? "\(when): \(Format.plays(plays).lowercased()), \(time)" : "\(when): \(time)"
    }

    /// The end of the chart's last column: the next 6-hour mark or midnight, local time
    static func chartEnd(now: Double, slotHours: Int, calendar: Calendar = .current) -> Double {
        let date = Date(timeIntervalSince1970: now)
        let midnight = calendar.startOfDay(for: date)
        let hour = calendar.component(.hour, from: date)
        let next = calendar.date(byAdding: .hour, value: (hour / slotHours + 1) * slotHours, to: midnight) ?? date
        return next.timeIntervalSince1970
    }
}

@main
enum Main {
    static func main() {
        if CommandLine.arguments.contains("--selftest") {
            exit(selfTest() ? 0 : 1)
        }
        let path = StatsPlugin.databasePath()
        let store = path.flatMap(Store.init)
        if store == nil { log("can't open the history at \(path ?? "Application Support")") }
        StatsPlugin(store: store).run()
    }
}
