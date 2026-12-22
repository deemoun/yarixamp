import Foundation

// Signal Processing Studio: a DSP/Effect plug-in (`audio.process`) after Winamp's own (dsp_sps). A preset is a small
// program in the expression language Winamp's SPS and AVS used, run here by EEL2 (Cockos, zlib licence, linked in),
// with four sliders and four trigger keys it reads. Winamp's `.sps` preset files load from ~/Music/YarixAmp SPS.
//
// YarixAmp writes every block it plays into a shared ring; this program runs the preset over it frame by frame and
// writes it back. When it falls behind YarixAmp plays the block unchanged, so a slow preset can't stop the sound.
// As in Winamp: `spl0` / `spl1` the samples (-1...1, mono gives both the same), `nch`, `srate`, `slider1`...`slider4`
// (0...1), `trig1`...`trig4` set to 1 by a trigger key (the preset sets them back). YarixAmp's ring passes every frame
// through in place, so `skip` and `repeat` (a preset changing the tempo) do nothing here.

enum Constants {
    static let enabledKey = "enabled"
    static let sliderKeys = ["slider1", "slider2", "slider3", "slider4"]
    static let triggerKeys = ["trig1", "trig2", "trig3", "trig4"]
    static let previousKey = "prev"
    static let nextKey = "next"
    static let presetsKey = "presets"
    /// Keys the window presses: the plug-in acts and lets them up again
    static let momentaryKeys = triggerKeys + [previousKey, nextKey, presetsKey]
    /// The sliders' range, in `.sps` files and in the manifest
    static let sliderMax = 1000
    /// ~/Music/<this>: the folder for `.sps` files. A fixed place, not a setting: Configure opens the window, and the
    /// plug-in only reads there (Open Folder creates it)
    static let presetsFolder = "YarixAmp SPS"
    /// In `hello.cache`: the current preset's id, so it comes back after a restart (Clear cache: the first one)
    static let currentPresetFile = "preset.txt"
    /// Each preset's own memory (`buf[i]`), in values: 16 MB, a few seconds of stereo at any rate
    static let scriptMemory: Int32 = 1 << 21
    /// Skin text controls (skin/build_skin_in_figcraft.py)
    static let presetText = "preset"
    /// Under YarixAmp's limit of 20 command lines a second, with room for lines a reader takes in bunches
    static let linesPerSecond = 16
    static let labelTexts = ["name", "top", "bottom"]
    /// The list of presets: a lines window, a click picks one; Open Folder in its bottom bar
    static let presetsWindow = "presets"
    static let presetsWindowTitle = "SPS Presets"
    /// Twice the studio's height, on Winamp's 29-point grid
    static let presetsWindowHeight = 232
    /// YarixAmp's limit for a lines window
    static let maxLines = 2_000
    static let folderButton = "folder"
    static let folderButtonTitle = "Open Folder"
    static let linesCapability = "window.lines"
    static let controlsCapability = "window.controls"

    /// How often the ring is looked at while playing: well inside YarixAmp's 0.1 s delay
    static let pollMicroseconds: useconds_t = 2_000
    static let processStream = "process"
    static let capability = "audio.process"

    // The ring's layout (plugins/SDK.md, "audio.process")
    static let magic: UInt32 = 0x5244_414D // "MADR"
    static let version: UInt32 = 1
    static let writtenOffset = 64
    static let processedOffset = 128
    static let dataOffset = 4096
}

// EEL2 sorts its function table once under this lock; every compile here runs on one thread, so it has nothing to guard
@_cdecl("NSEEL_HOSTSTUB_EnterMutex") func eelEnterMutex() {}
@_cdecl("NSEEL_HOSTSTUB_LeaveMutex") func eelLeaveMutex() {}

private final class Output {
    private let lock = NSLock()
    /// When the last lines went out, oldest first
    private var sent: [TimeInterval] = []

    /// YarixAmp takes `linesPerSecond` lines a second and drops the rest, and a new preset is up to 18 (its sliders and
    /// labels): past that, this waits for the second to end instead
    func send(_ object: [String: Any]) {
        guard JSONSerialization.isValidJSONObject(object),
              var data = try? JSONSerialization.data(withJSONObject: object, options: [.sortedKeys]) else { return }
        data.append(0x0a)
        lock.withLock {
            var now = ProcessInfo.processInfo.systemUptime
            sent.removeAll { now - $0 >= 1 }
            if sent.count >= Constants.linesPerSecond, let oldest = sent.first {
                usleep(useconds_t((oldest + 1 - now) * 1_000_000))
                now = ProcessInfo.processInfo.systemUptime
                sent.removeAll { now - $0 >= 1 }
            }
            FileHandle.standardOutput.write(data)
            sent.append(now)
        }
    }
}

// MARK: - The shared ring

/// YarixAmp's ring file mapped into this process: `in` and `out` halves of Float32 frames, interleaved, and two counters.
/// YarixAmp moves `written` after it fills `in`; this side moves `processed` after it fills `out` up to there.
final class Ring {
    let channels: Int
    let frames: Int
    let rate: Double
    private let base: UnsafeMutableRawPointer
    private let size: Int
    let input: UnsafeMutablePointer<Float>
    let output: UnsafeMutablePointer<Float>

    init?(path: String) {
        let fd = open(path, O_RDWR)
        guard fd >= 0 else { return nil }
        defer { close(fd) }
        var info = stat()
        guard fstat(fd, &info) == 0, info.st_size > Constants.dataOffset,
              let map = mmap(nil, Int(info.st_size), PROT_READ | PROT_WRITE, MAP_SHARED, fd, 0), map != MAP_FAILED else { return nil }
        base = map
        size = Int(info.st_size)
        let header = map.assumingMemoryBound(to: UInt32.self)
        channels = Int(header[3])
        frames = Int(header[4])
        rate = Double(header[2])
        // Only what the header says and the file holds
        guard header[0] == Constants.magic, header[1] == Constants.version, (1...8).contains(channels), rate > 0,
              frames > 0, frames & (frames - 1) == 0,
              Constants.dataOffset + 2 * frames * channels * MemoryLayout<Float>.size <= size else {
            munmap(map, size)
            return nil
        }
        input = (map + Constants.dataOffset).assumingMemoryBound(to: Float.self)
        output = input + frames * channels
    }

    deinit { munmap(base, size) }

    /// Read after YarixAmp's write of the samples before it
    var written: UInt64 {
        let value = base.load(fromByteOffset: Constants.writtenOffset, as: UInt64.self)
        OSMemoryBarrier()
        return value
    }

    /// Written after the samples it vouches for
    var processed: UInt64 {
        get { base.load(fromByteOffset: Constants.processedOffset, as: UInt64.self) }
        set {
            OSMemoryBarrier()
            base.storeBytes(of: newValue, toByteOffset: Constants.processedOffset, as: UInt64.self)
        }
    }
}

// MARK: - The script

/// A preset compiled into an EEL2 machine of its own. Compiled on the event thread, then run only by the audio thread.
final class Script {
    enum Section: Int { case initial, sample, slider }

    let preset: Preset
    /// "per sample: ..." for each part EEL2 found a fault in
    private(set) var errors: [String] = []
    private let machine: NSEEL_VMCTX
    private var code: [NSEEL_CODEHANDLE?] = []
    private let spl0, spl1, nch, srate: UnsafeMutablePointer<EEL_F>
    private let sliders: [UnsafeMutablePointer<EEL_F>]
    private let triggers: [UnsafeMutablePointer<EEL_F>]

    init?(_ preset: Preset) {
        guard let machine = NSEEL_VM_alloc() else { return nil }
        self.preset = preset
        self.machine = machine
        NSEEL_VM_setramsize(machine, Constants.scriptMemory)
        func variable(_ name: String) -> UnsafeMutablePointer<EEL_F> { NSEEL_VM_regvar(machine, name) }
        (spl0, spl1, nch, srate) = (variable("spl0"), variable("spl1"), variable("nch"), variable("srate"))
        sliders = Constants.sliderKeys.map(variable)
        triggers = Constants.triggerKeys.map(variable)
        for (index, text) in preset.code.enumerated() {
            let handle = text.withCString { NSEEL_code_compile(machine, $0, 0) }
            // EEL2 runs in its EEL1 mode, as Winamp's SPS did: a statement that doesn't parse is left out without a
            // word; what it can name (an unknown function) is reported
            if let error = NSEEL_code_getcodeerror(machine) {
                errors.append("\(Preset.sectionNames[index]): \(String(cString: error))")
            }
            code.append(handle)
        }
    }

    deinit {
        for handle in code { NSEEL_code_free(handle) }
        NSEEL_VM_free(machine)
    }

    func run(_ section: Section) { NSEEL_code_execute(code[section.rawValue]) }

    /// A new format (or a new preset): Init, then Slider change, as Winamp did
    func start(rate: Double, channels: Int, sliders positions: [Int]) {
        nch.pointee = EEL_F(channels)
        srate.pointee = rate
        set(positions)
        run(.initial)
        run(.slider)
    }

    func slidersMoved(_ positions: [Int]) {
        set(positions)
        run(.slider)
    }

    func trigger(_ index: Int) { triggers[index].pointee = 1 }

    private func set(_ positions: [Int]) {
        for (variable, position) in zip(sliders, positions) { variable.pointee = EEL_F(position) / EEL_F(Constants.sliderMax) }
    }

    /// One interleaved frame in place (1 or 2 channels)
    func process(_ frame: UnsafeMutablePointer<Float>, channels: Int) {
        spl0.pointee = EEL_F(frame[0])
        spl1.pointee = channels == 2 ? EEL_F(frame[1]) : spl0.pointee
        run(.sample)
        frame[0] = Self.clean(spl0.pointee)
        if channels == 2 { frame[1] = Self.clean(spl1.pointee) }
    }

    /// Whatever a preset computes, what reaches the speakers stays a sample: no NaN, nothing past full scale
    static func clean(_ value: EEL_F) -> Float { value.isNaN ? 0 : Float(min(1, max(-1, value))) }
}

/// Runs the script over `in` into `out` from `processed` up to `written`; false when there was nothing new.
/// No script (off, or more than two channels): the sound passes unchanged.
func pass(_ ring: Ring, _ script: Script?) -> Bool {
    let written = ring.written
    var from = ring.processed
    guard written > from else { return false }
    // Fell a whole ring behind (the Mac slept): what's gone is gone, YarixAmp played it unchanged
    if written - from > UInt64(ring.frames) { from = written - UInt64(ring.frames / 2) }
    let mask = UInt64(ring.frames - 1)
    for index in from..<written {
        let offset = Int(index & mask) * ring.channels
        let frame = ring.output + offset
        frame.update(from: ring.input + offset, count: ring.channels)
        script?.process(frame, channels: ring.channels)
    }
    ring.processed = written
    return true
}

// MARK: - The plug-in

private final class Plugin {
    private let output = Output()
    private let condition = NSCondition()
    // Guarded by `condition`
    private var ring: Ring?
    private var playing = false
    private var enabled = true
    private var sliders = Array(repeating: Constants.sliderMax / 2, count: Preset.sliderCount)
    private var script: Script?
    private var pendingTriggers = Array(repeating: false, count: Constants.triggerKeys.count)
    // The event thread's own
    private var presets = Preset.builtIn
    private var cache: URL?
    private var started = false
    /// Only what changed goes to the window: it starts with every text empty
    private var shownTexts: [String: String] = [:]
    private var supports: Set<String> = []
    private var shownLines: [String] = []
    /// The sliders the window shows and the triggers it lets press (`skin_set`), all as the skin starts
    private var shownSliders = Array(repeating: true, count: Preset.sliderCount)
    private var shownTriggers = Array(repeating: true, count: Preset.sliderCount)

    func run() {
        NSEEL_init()
        Thread.detachNewThread { [self] in audioLoop() }
        while let line = readLine() {
            guard let data = line.data(using: .utf8),
                  let event = try? JSONSerialization.jsonObject(with: data) as? [String: Any] else { continue }
            if !handle(event) { break }
        }
    }

    private func handle(_ event: [String: Any]) -> Bool {
        switch event["event"] as? String {
        case "hello":
            cache = (event["cache"] as? String).map { URL(fileURLWithPath: $0, isDirectory: true) }
            supports = Set(event["supports"] as? [String] ?? [])
            if supports.contains(Constants.linesCapability) {
                output.send(["cmd": "window", "id": Constants.presetsWindow, "title": Constants.presetsWindowTitle,
                             "height": Constants.presetsWindowHeight])
            }
            if supports.contains(Constants.controlsCapability) {
                output.send(["cmd": "window_controls", "window": Constants.presetsWindow, "controls": [
                    ["id": Constants.folderButton, "type": "button", "text": Constants.folderButtonTitle, "bar": "bottom"]]])
            }
            let values = event["settings"] as? [String: Any] ?? [:]
            // A key left down (the plug-in quit before it let it up) is only let up, not acted on
            for key in Constants.momentaryKeys where values[key] as? Bool == true { send(key, false) }
            update(values.filter { !Constants.momentaryKeys.contains($0.key) })
            started = true
            rescan()
            let saved = cache.flatMap { try? String(contentsOf: $0.appendingPathComponent(Constants.currentPresetFile), encoding: .utf8) }
            // The saved preset keeps the sliders as they were left; a first start (or a lost one) gets its defaults
            if let saved, let preset = presets.first(where: { $0.id == saved }) { load(preset, sliders: false) } else { load(presets[0], sliders: true) }
            if supports.contains(Constants.capability) {
                output.send(["cmd": "audio_subscribe", "stream": Constants.processStream])
            } else {
                output.send(["cmd": "status", "text": "Signal Processing Studio needs YarixAmp 0.19 or newer"])
            }
        case "settings":
            guard started else { break }
            update(event["settings"] as? [String: Any] ?? [:])
        case "state":
            condition.withLock {
                playing = event["state"] as? String == "playing"
                condition.broadcast()
            }
        case "audio_ready":
            guard event["stream"] as? String == Constants.processStream, let path = event["path"] as? String else { break }
            let mapped = Ring(path: path)
            if mapped == nil { output.send(["cmd": "status", "text": "Signal Processing Studio: can't open the sound ring"]) }
            condition.withLock {
                ring = mapped
                condition.broadcast()
            }
        case "window_shown" where event["window"] as? String == Constants.presetsWindow:
            rescan()
        case "window_click" where event["window"] as? String == Constants.presetsWindow:
            guard let line = event["line"] as? Int, presets.indices.contains(line) else { break }
            load(presets[line], sliders: true)
        case "window_control" where event["id"] as? String == Constants.folderButton:
            openFolder()
        case "quit":
            return false
        default:
            break
        }
        return true
    }

    private func update(_ values: [String: Any]) {
        condition.withLock {
            if let on = values[Constants.enabledKey] as? Bool { enabled = on }
            for (index, key) in Constants.sliderKeys.enumerated() {
                if let value = values[key] as? Int { sliders[index] = min(Constants.sliderMax, max(0, value)) }
            }
        }
        for key in Constants.momentaryKeys where values[key] as? Bool == true {
            send(key, false)
            switch key {
            case Constants.previousKey: step(-1)
            case Constants.nextKey: step(1)
            case Constants.presetsKey: output.send(["cmd": "window_show", "window": Constants.presetsWindow])
            default:
                guard let index = Constants.triggerKeys.firstIndex(of: key) else { break }
                condition.withLock { pendingTriggers[index] = true }
            }
        }
    }

    private func send(_ key: String, _ value: Any) { output.send(["cmd": "setting", "key": key, "value": value]) }

    private var folder: URL? {
        FileManager.default.urls(for: .musicDirectory, in: .userDomainMask).first?.appendingPathComponent(Constants.presetsFolder)
    }

    /// Built-ins, then the folder's files as they are now (a file dropped in shows up on the next PREV / NEXT, or when
    /// the list opens); the list window follows
    private func rescan() {
        presets = Array((Preset.builtIn + (folder.map(Preset.files) ?? [])).prefix(Constants.maxLines))
        let lines = presets.map(\.name)
        guard supports.contains(Constants.linesCapability), lines != shownLines else { return }
        shownLines = lines
        output.send(["cmd": "window_lines", "window": Constants.presetsWindow, "lines": lines])
        select(condition.withLock { script?.preset.id })
    }

    /// The preset's line lit in the list
    private func select(_ id: String?) {
        guard supports.contains(Constants.linesCapability), let line = presets.firstIndex(where: { $0.id == id }) else { return }
        output.send(["cmd": "window_select", "window": Constants.presetsWindow, "line": line])
    }

    private func step(_ delta: Int) {
        let current = condition.withLock { script?.preset.id }
        rescan()
        let index = presets.firstIndex { $0.id == current } ?? 0
        load(presets[(index + delta + presets.count) % presets.count], sliders: true)
    }

    /// Compiles the preset here, hands it to the audio thread, shows its name and labels; `sliders`: move the window's
    /// sliders to the preset's own positions
    private func load(_ preset: Preset, sliders moveSliders: Bool) {
        guard let compiled = Script(preset) else { return }
        let before = condition.withLock {
            let before = sliders
            if moveSliders { sliders = preset.sliders }
            script = compiled
            condition.broadcast()
            return before
        }
        if moveSliders {
            for (key, (old, new)) in zip(Constants.sliderKeys, zip(before, preset.sliders)) where old != new { send(key, new) }
        }
        if let cache {
            try? FileManager.default.createDirectory(at: cache, withIntermediateDirectories: true)
            try? preset.id.write(to: cache.appendingPathComponent(Constants.currentPresetFile), atomically: true, encoding: .utf8)
        }
        // The window's whole change in one line, so it shows at once: sliders, labels, triggers (only what changed)
        var controls = preset.used == shownSliders ? [] : Preset.layout(used: preset.used)
        shownSliders = preset.used
        let texts = [(Constants.presetText, compiled.errors.isEmpty ? preset.name : "\(preset.name) (error)")]
            + preset.labels.enumerated().flatMap { slider, labels in zip(Constants.labelTexts.map { "\($0)\(slider + 1)" }, labels) }
        for (id, text) in texts where shownTexts[id, default: ""] != text {
            shownTexts[id] = text
            controls.append(["id": id, "text": text])
        }
        for (index, used) in preset.triggers.enumerated() where used != shownTriggers[index] {
            controls.append(["setting": Constants.triggerKeys[index], "enabled": used])
        }
        shownTriggers = preset.triggers
        if !controls.isEmpty { output.send(["cmd": "skin_set", "controls": controls]) }
        select(preset.id)
        if let error = compiled.errors.first { output.send(["cmd": "status", "text": "\(preset.name): \(error)"]) }
    }

    private func openFolder() {
        guard let folder else { return }
        try? FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        let open = Process()
        open.executableURL = URL(fileURLWithPath: "/usr/bin/open")
        open.arguments = [folder.path]
        try? open.run()
    }

    /// Looks at the ring only while YarixAmp plays; otherwise sleeps on the condition
    private func audioLoop() {
        var started: (ring: Ring, script: Script)?
        var applied: [Int] = []
        while true {
            condition.lock()
            while !(playing && ring != nil && script != nil) { condition.wait() }
            let ring = self.ring!, script = self.script!, enabled = self.enabled, sliders = self.sliders
            let triggers = pendingTriggers
            pendingTriggers = pendingTriggers.map { _ in false }
            condition.unlock()
            if started?.ring !== ring || started?.script !== script {
                script.start(rate: ring.rate, channels: ring.channels, sliders: sliders)
                started = (ring, script)
                applied = sliders
            } else if applied != sliders {
                script.slidersMoved(sliders)
                applied = sliders
            }
            for (index, pressed) in triggers.enumerated() where pressed { script.trigger(index) }
            if !pass(ring, enabled && ring.channels <= 2 ? script : nil) { usleep(Constants.pollMicroseconds) }
        }
    }
}

@main
enum Main {
    static func main() {
        if CommandLine.arguments.contains("--selftest") {
            let ok = selfTest()
            print(ok ? "dsp_sps self-test passed" : "dsp_sps self-test FAILED")
            exit(ok ? 0 : 1)
        }
        Plugin().run()
    }
}

// MARK: - Self-check (build.sh)

/// A preset over a second of a test sound at 44.1 kHz; `triggers`: frame -> trigger key pressed before it
private func render(_ preset: Preset, sliders: [Int]? = nil, channels: Int = 2, triggers: [Int: Int] = [:],
                    _ input: (Int) -> [Float]) -> [[Float]]? {
    guard let script = Script(preset), script.errors.isEmpty else { return nil }
    script.start(rate: 44_100, channels: channels, sliders: sliders ?? preset.sliders)
    return (0..<44_100).map { n in
        if let key = triggers[n] { script.trigger(key) }
        var frame = input(n)
        frame.withUnsafeMutableBufferPointer { script.process($0.baseAddress!, channels: channels) }
        return frame
    }
}

/// A Winamp file as Windows writes it (CRLF, the code's hex with its zero and a checksum byte after it)
private func spsFile(_ code: String) -> Data {
    let hex = (Array(code.utf8) + [0, 0x7F]).map { String(format: "%02X", $0) }.joined()
    let lines = ["[SPS PRESET]", "slider1=201", "slider2=5000", "labels_0_0=Gain", "labels_0_1=Up", "labels_0_2=Down",
                 "code0_size=0", "code0_data=00", "code1_size=\(code.utf8.count + 1)", "code1_data=\(hex)", "code2_size=0", "code2_data=00"]
    return Data(lines.joined(separator: "\r\n").utf8)
}

/// A ring as YarixAmp makes it, the sums checked
private func selfTest() -> Bool {
    NSEEL_init()
    // .sps: the values, the code up to its zero byte, nothing from elsewhere in the file
    let code = "spl0 = spl0 * slider1;"
    guard let file = Preset(sps: spsFile(code), fileName: "Test.sps"), file.id == "file:Test.sps", file.name == "Test",
          file.sliders == [201, 1000, 0, 0], file.labels[0] == ["Gain", "Up", "Down"], file.labels[3] == ["", "", ""],
          file.code == ["", code, ""],
          Preset(sps: Data("[Other]\r\nslider1=1".utf8), fileName: "x.sps") == nil,
          Preset(sps: Data(count: Preset.maxFileBytes + 1), fileName: "x.sps") == nil,
          Preset.code(hex: "414243", size: 2) == "AB" else { return false }
    // Every built-in compiles; a broken one says where
    guard Preset.builtIn.allSatisfy({ Script($0)?.errors.isEmpty == true }),
          Script(Preset(name: "Broken", sliders: [], labels: [], sample: "spl0 = foo(1);"))?.errors == ["per sample: 'foo' undefined"],
          Script.clean(.nan) == 0, Script.clean(1e9) == 1, Script.clean(-.infinity) == -1 else { return false }

    func tone(_ n: Int, _ hz: Double = 1_000, _ amplitude: Double = 0.5) -> Float { Float(amplitude * sin(2 * Double.pi * hz * Double(n) / 44_100)) }
    func peak(_ frames: [[Float]], channel: Int, from: Int = 22_050) -> Float { frames[from...].map { abs($0[channel]) }.max() ?? 0 }
    let preset = Dictionary(uniqueKeysWithValues: Preset.builtIn.map { ($0.name, $0) })
    guard let width = preset["Stereo Width"], let vocal = preset["Vocal Remover"], let echo = preset["Echo"],
          let tremolo = preset["Tremolo & Auto-Pan"], let overdrive = preset["Overdrive"], let lofi = preset["Lo-Fi"],
          let stutter = preset["Stutter"] else { return false }
    // A statement EEL1 mode left out would show here: each preset does what its name says
    func swing(_ frames: [[Float]], channel: Int) -> Float {
        let windows = stride(from: 0, to: frames.count - 441, by: 441).map { start in frames[start..<start + 441].map { abs($0[channel]) }.max() ?? 0 }
        return (windows.max() ?? 0) / max(windows.min() ?? 0, 1e-6)
    }
    guard let trembling = render(tremolo, sliders: [300, 1000, 0], { [tone($0), tone($0)] }), swing(trembling, channel: 0) > 5,
          let panning = render(tremolo, sliders: [300, 1000, 1000], { [tone($0), tone($0)] }), swing(panning, channel: 1) > 5,
          let driven = render(overdrive, sliders: [1000, 1000, 1000, 1000], { [tone($0, 1_000, 0.1), 0] }), peak(driven, channel: 0) > 0.5,
          let dry = render(overdrive, sliders: [1000, 1000, 1000, 0], { [tone($0), 0] }),
          dry.enumerated().allSatisfy({ abs($1[0] - tone($0)) < 1e-6 }),
          let square = render(tremolo, sliders: [300, 1000, 0, 1000], { [tone($0), tone($0)] }), swing(square, channel: 0) > 5,
          square.filter({ abs($0[0]) > 0.45 }).count > trembling.filter({ abs($0[0]) > 0.45 }).count * 3 / 2, // Shape: on longer
          let crushed = render(lofi, sliders: [1000, 0, 1000], { [tone($0), 0] }),
          crushed.allSatisfy({ ($0[0] * 2).rounded() == $0[0] * 2 }) else { return false }

    // Stereo Width as it starts: the sound unchanged, stereo and mono; at the bottom: mono
    guard let same = render(width, { [tone($0), tone($0, 300, 0.2)] }),
          same.enumerated().allSatisfy({ abs($1[0] - tone($0)) < 1e-6 && abs($1[1] - tone($0, 300, 0.2)) < 1e-6 }),
          let mono = render(width, channels: 1, { [tone($0)] }), mono.enumerated().allSatisfy({ abs($1[0] - tone($0)) < 1e-6 }),
          let narrow = render(width, sliders: [0, 500], { _ in [1, 0] }), narrow[100] == [0.5, 0.5],
          width.used == [true, true, false, false], width.triggers == [false, false, false, false],
          echo.triggers == [true, true, false, false], tremolo.triggers == [true, false, false, false],
          stutter.triggers == [true, true, true, true], file.used == [true, false, false, false],
          Preset(name: "Mono", sliders: [], labels: [], sample: "spl0 = spl1;").used == [false, false, false, false],
          Preset(name: "Gain", sliders: [], labels: [], sample: "spl0 *= Slider2;").used == [false, true, false, false]
    else { return false }
    // The window: two sliders side by side in the middle of the well, the others hidden with their labels
    let layout = Preset.layout(used: [true, false, true, false])
    guard layout.count == 16, layout[0]["at"] as? [Int] == [77, 48], layout[0]["visible"] as? Bool == true,
          layout[4]["visible"] as? Bool == false, layout[8]["at"] as? [Int] == [128, 48], layout[11]["at"] as? [Int] == [109, 98],
          Preset.layout(used: Array(repeating: true, count: 4))[12]["at"] as? [Int] == [179, 48] else { return false }
    // ...wide, with Mono bass: the side's lows go, its highs are widened
    guard let lows = render(width, sliders: [1000, 1000], { [tone($0, 50, 0.4), -tone($0, 50, 0.4)] }), peak(lows, channel: 0) < 0.2,
          let highs = render(width, sliders: [1000, 1000], { [tone($0, 5_000, 0.4), -tone($0, 5_000, 0.4)] }),
          peak(highs, channel: 0) > 0.75 else { return false }
    // Vocal Remover: what's in the middle goes, what's only on the sides stays
    guard let middle = render(vocal, sliders: [1000, 0], { [tone($0), tone($0)] }), peak(middle, channel: 0) < 0.05,
          let sides = render(vocal, { [tone($0), -tone($0)] }), abs(peak(sides, channel: 0) - 0.5) < 1e-3 else { return false }
    // Echo: a click comes back 20 ms later at the echo's level, silence in between
    let delay = Int(floor(44_100 * 0.02))
    guard let clicked = render(echo, sliders: [0, 0, 500, 0], { $0 == 0 ? [0.5, 0] : [0, 0] }),
          clicked[1..<delay].allSatisfy({ $0 == [0, 0] }), abs(clicked[delay][0] - 0.25) < 1e-6 else { return false }
    // ...Ping-pong: the first repeat on the left, the next one on the right only
    guard let bounced = render(echo, sliders: [0, 500, 1000, 1000], { $0 == 0 ? [0.5, 0.5] : [0, 0] }),
          bounced[delay][0] > 0.1, bounced[delay][1] == 0, bounced[2 * delay][0] == 0, bounced[2 * delay][1] > 0.1 else { return false }
    // ...Trigger 1 freezes it: the click at 5 doesn't go in, the first comes back undimmed; Trigger 2 clears it
    let click: (Int) -> [Float] = { $0 == 0 || $0 == 5 ? [0.5, 0] : [0, 0] }
    guard let frozen = render(echo, sliders: [0, 0, 1000, 0], triggers: [3: 0], click),
          frozen[delay + 5][0] == 0, frozen[3 * delay][0] == 0.5,
          let cleared = render(echo, sliders: [0, 0, 1000, 0], triggers: [3: 0, 2 * delay + 1: 1], click),
          cleared[2 * delay][0] == 0.5, cleared[3 * delay][0] == 0 else { return false }
    // Tremolo: Trigger 1 starts the wave again at full volume
    guard let restarted = render(tremolo, sliders: [300, 1000, 0, 0], triggers: [10_000: 0], { _ in [0.5, 0.5] }),
          restarted[10_000][0] > 0.499, restarted[10_000 + 2_000][0] < 0.45 else { return false }
    // Stutter: Trigger 1 repeats the last moment, Trigger 2 lets the music through again
    let length = Int(floor(44_100 * (0.03 + 0.3 * 0.97)))
    let saw: (Int) -> [Float] = { n in let x = Float(n % 997) / 997; return [x, -x] }
    guard let looped = render(stutter, triggers: [20_000: 0, 40_000: 1], saw),
          looped[20_000] == saw(20_000 - length), looped[20_000 + length] == looped[20_000],
          looped[30_000] != saw(30_000), looped[40_000] == saw(40_000) else { return false }
    // ...Trigger 3 halves the loop, Trigger 4 plays it backwards
    guard let halved = render(stutter, triggers: [20_000: 0, 20_001: 2], saw), halved[20_000 + length / 2] == halved[20_000],
          let backwards = render(stutter, triggers: [20_000: 0, 20_001: 3], saw), backwards[20_001] == saw(19_998),
          backwards[20_002] == saw(19_997) else { return false }

    // The ring: off passes it unchanged, a preset changes it
    let frames = 1024, channels = 2
    let path = NSTemporaryDirectory() + "dsp_sps-selftest.ring"
    let size = Constants.dataOffset + 2 * frames * channels * 4
    guard FileManager.default.createFile(atPath: path, contents: Data(count: size)),
          let handle = FileHandle(forUpdatingAtPath: path) else { return false }
    var header = Data()
    for value: UInt32 in [Constants.magic, Constants.version, 44_100, UInt32(channels), UInt32(frames), 4410] {
        withUnsafeBytes(of: value.littleEndian) { header.append(contentsOf: $0) }
    }
    handle.write(header)
    handle.seek(toFileOffset: UInt64(Constants.dataOffset))
    var samples = Data()
    for _ in 0..<512 { for value: Float in [1, 0] { withUnsafeBytes(of: value) { samples.append(contentsOf: $0) } } }
    handle.write(samples)
    /// YarixAmp's side: more frames written (the same file, mapped shared, sees it)
    func write(_ count: UInt64) {
        handle.seek(toFileOffset: UInt64(Constants.writtenOffset))
        withUnsafeBytes(of: count) { handle.write(Data($0)) }
    }
    write(256)
    defer { try? handle.close(); unlink(path) }
    guard let ring = Ring(path: path), pass(ring, nil), ring.processed == 256, !pass(ring, nil),
          ring.output[510] == 1, ring.output[511] == 0, let script = Script(width) else { return false }
    script.start(rate: ring.rate, channels: channels, sliders: [0, 500])
    write(512)
    return pass(ring, script) && ring.processed == 512 && ring.output[1022] == 0.5 && ring.output[1023] == 0.5
}
