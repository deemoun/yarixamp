import Foundation

// Enhancer: a DSP/Effect plug-in (`audio.process`) in the spirit of DFX / Winamp's Enhancer. YarixAmp writes every block
// it plays into a shared ring; this program reads it, changes it and writes it back, and YarixAmp plays the result
// a tenth of a second later. When it falls behind YarixAmp plays the block unchanged, so it can never stop the sound.
// While YarixAmp is paused or stopped it doesn't look at the ring at all.
//
//   Hyperbass      a low shelf at 150 Hz, up to +12 dB
//   Fidelity       the highs above 3 kHz again, through a soft curve that adds overtones (an exciter)
//   Ambience       a small room (Schroeder: four combs and two allpasses per channel) mixed in
//   3D Surround    stereo width through mid / side, 100...200 %
//   Headphones     crossfeed: some of the other channel, low-passed, as a speaker would reach both ears
//   Dynamic Boost  up to +9 dB with a compressor following the peaks
// Peaks above the limit are rounded off softly instead of clipping. Power off: the sound passes unchanged.

private enum Constants {
    static let powerKey = "power"
    static let fidelityKey = "fidelity"
    static let ambienceKey = "ambience"
    static let surroundKey = "surround"
    static let boostKey = "boost"
    static let hyperbassKey = "hyperbass"
    static let outputKey = "output"
    static let headphones = "Headphones"
    /// The sliders' range in the manifest
    static let knobMax = 100.0

    static let bassFrequency = 150.0
    static let bassMaxDB = 12.0
    static let fidelityFrequency = 3_000.0
    static let combMilliseconds = [25.3, 26.9, 28.9, 30.7]
    static let allpassMilliseconds = [5.1, 1.7]
    /// The right channel's delays a little longer, so the room is wide, not in the middle
    static let roomSpreadMilliseconds = 0.53
    static let roomFeedback = 0.7
    static let roomDamping = 0.35
    static let allpassGain = 0.5
    static let ambienceWet = 0.35
    static let crossfeedFrequency = 700.0
    static let crossfeedLevel = 0.4
    static let boostMaxDB = 9.0
    static let boostThreshold = 0.6
    static let boostAttack = 0.005
    static let boostRelease = 0.2
    /// Below this the sound passes untouched; above it the soft limiter bends peaks towards full scale
    static let limiterThreshold = 0.8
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

private final class Output {
    private let lock = NSLock()

    func send(_ object: [String: Any]) {
        guard JSONSerialization.isValidJSONObject(object),
              var data = try? JSONSerialization.data(withJSONObject: object, options: [.sortedKeys]) else { return }
        data.append(0x0a)
        lock.withLock { FileHandle.standardOutput.write(data) }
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

// MARK: - Sound

/// RBJ cookbook biquad, transposed direct form II
struct Biquad {
    var b0 = 1.0, b1 = 0.0, b2 = 0.0, a1 = 0.0, a2 = 0.0
    var z1 = 0.0, z2 = 0.0

    static func lowShelf(frequency: Double, gainDB: Double, rate: Double) -> Biquad {
        let a = pow(10, gainDB / 40)
        let w = 2 * Double.pi * frequency / rate
        let alpha = sin(w) / 2 * sqrt(2) // shelf slope 1
        let cosw = cos(w), root = 2 * sqrt(a) * alpha
        let a0 = (a + 1) + (a - 1) * cosw + root
        return Biquad(b0: a * ((a + 1) - (a - 1) * cosw + root) / a0, b1: 2 * a * ((a - 1) - (a + 1) * cosw) / a0,
                      b2: a * ((a + 1) - (a - 1) * cosw - root) / a0, a1: -2 * ((a - 1) + (a + 1) * cosw) / a0,
                      a2: ((a + 1) + (a - 1) * cosw - root) / a0)
    }

    static func highPass(frequency: Double, rate: Double) -> Biquad {
        let w = 2 * Double.pi * frequency / rate
        let alpha = sin(w) / sqrt(2) // Q 0.707
        let cosw = cos(w), a0 = 1 + alpha
        return Biquad(b0: (1 + cosw) / 2 / a0, b1: -(1 + cosw) / a0, b2: (1 + cosw) / 2 / a0,
                      a1: -2 * cosw / a0, a2: (1 - alpha) / a0)
    }

    /// New coefficients, the same memory: a setting moved without a click
    mutating func retune(_ other: Biquad) { (b0, b1, b2, a1, a2) = (other.b0, other.b1, other.b2, other.a1, other.a2) }

    mutating func process(_ x: Double) -> Double {
        let y = b0 * x + z1
        z1 = b1 * x - a1 * y + z2
        z2 = b2 * x - a2 * y
        return y
    }
}

/// A small room: four damped combs in parallel, then two allpasses (Schroeder), one per channel with its own delays
struct Room {
    private var combs: [[Double]]
    private var combStore: [Double]
    private var allpasses: [[Double]]
    private var combIndex: [Int]
    private var allpassIndex: [Int]

    init(rate: Double, spread: Double) {
        combs = Constants.combMilliseconds.map { [Double](repeating: 0, count: max(1, Int(($0 + spread) * rate / 1000))) }
        allpasses = Constants.allpassMilliseconds.map { [Double](repeating: 0, count: max(1, Int(($0 + spread) * rate / 1000))) }
        combStore = [Double](repeating: 0, count: combs.count)
        combIndex = [Int](repeating: 0, count: combs.count)
        allpassIndex = [Int](repeating: 0, count: allpasses.count)
    }

    mutating func process(_ x: Double) -> Double {
        var sum = 0.0
        for c in combs.indices {
            let out = combs[c][combIndex[c]]
            combStore[c] = out * (1 - Constants.roomDamping) + combStore[c] * Constants.roomDamping
            combs[c][combIndex[c]] = x + combStore[c] * Constants.roomFeedback
            combIndex[c] = (combIndex[c] + 1) % combs[c].count
            sum += out
        }
        var y = sum / Double(combs.count)
        for a in allpasses.indices {
            let delayed = allpasses[a][allpassIndex[a]]
            allpasses[a][allpassIndex[a]] = y + delayed * Constants.allpassGain
            y = delayed - y
            allpassIndex[a] = (allpassIndex[a] + 1) % allpasses[a].count
        }
        return y
    }

    mutating func reset() {
        for c in combs.indices { combs[c] = [Double](repeating: 0, count: combs[c].count); combStore[c] = 0 }
        for a in allpasses.indices { allpasses[a] = [Double](repeating: 0, count: allpasses[a].count) }
    }
}

/// The knobs, each 0...1 (the window's sliders are 0...100)
struct Settings: Equatable {
    var power = true
    var fidelity = 0.0
    var ambience = 0.0
    var surround = 0.0
    var boost = 0.0
    var hyperbass = 0.0
    var headphones = false
}

/// The effect itself, frame by frame; its filters remember the last samples
struct Enhancer {
    let rate: Double
    let channels: Int
    var settings: Settings { didSet { configure() } }
    private var shelves: [Biquad] = []
    private var highs: [Biquad] = []
    private var rooms: [Room]
    private var crossLow = [0.0, 0.0]
    private let crossCoefficient: Double
    private let attack: Double
    private let release: Double
    private var envelope = 0.0
    private var boostGain = 1.0

    init(rate: Double, channels: Int, settings: Settings) {
        self.rate = rate
        self.channels = channels
        self.settings = settings
        rooms = (0..<channels).map { Room(rate: rate, spread: Double($0) * Constants.roomSpreadMilliseconds) }
        crossCoefficient = exp(-2 * Double.pi * Constants.crossfeedFrequency / rate)
        attack = exp(-1 / (Constants.boostAttack * rate))
        release = exp(-1 / (Constants.boostRelease * rate))
        shelves = Array(repeating: Biquad(), count: channels)
        highs = Array(repeating: Biquad(), count: channels)
        configure()
    }

    private mutating func configure() {
        let shelf = Biquad.lowShelf(frequency: Constants.bassFrequency, gainDB: settings.hyperbass * Constants.bassMaxDB, rate: rate)
        let high = Biquad.highPass(frequency: Constants.fidelityFrequency, rate: rate)
        for c in 0..<channels {
            shelves[c].retune(shelf)
            highs[c].retune(high)
        }
        boostGain = pow(10, settings.boost * Constants.boostMaxDB / 20)
    }

    mutating func reset() {
        for c in 0..<channels {
            (shelves[c].z1, shelves[c].z2) = (0, 0)
            (highs[c].z1, highs[c].z2) = (0, 0)
            rooms[c].reset()
        }
        crossLow = [0, 0]
        envelope = 0
    }

    /// One interleaved frame in place; Power off leaves it exactly as it was
    mutating func process(_ frame: UnsafeMutablePointer<Float>) {
        guard settings.power else { return }
        for c in 0..<channels {
            var x = shelves[c].process(Double(frame[c]))
            // Fidelity: what's above 3 kHz again, bent a little so it adds overtones, not only level
            if settings.fidelity > 0 { x += settings.fidelity * 0.5 * tanh(2 * highs[c].process(x)) }
            if settings.ambience > 0 { x += settings.ambience * Constants.ambienceWet * rooms[c].process(x) }
            frame[c] = Float(x)
        }
        if channels == 2 {
            var left = Double(frame[0]), right = Double(frame[1])
            if settings.headphones {
                // A one-pole low-pass of the other side; its phase lag stands in for the way round the head
                crossLow[0] = right + crossCoefficient * (crossLow[0] - right)
                crossLow[1] = left + crossCoefficient * (crossLow[1] - left)
                let k = Constants.crossfeedLevel
                (left, right) = ((left + k * crossLow[0]) / (1 + k), (right + k * crossLow[1]) / (1 + k))
            }
            if settings.surround > 0 {
                let mid = (left + right) / 2, side = (left - right) / 2 * (1 + settings.surround)
                (left, right) = (mid + side, mid - side)
            }
            frame[0] = Float(left)
            frame[1] = Float(right)
        }
        if settings.boost > 0 {
            // Dynamic Boost: louder, and a compressor follows the peaks so the loud parts don't grow with it
            var peak = 0.0
            for c in 0..<channels { peak = max(peak, abs(Double(frame[c])) * boostGain) }
            let coefficient = peak > envelope ? attack : release
            envelope = coefficient * envelope + (1 - coefficient) * peak
            let gain = boostGain * (envelope > Constants.boostThreshold ? Constants.boostThreshold / envelope : 1)
            for c in 0..<channels { frame[c] = Float(Double(frame[c]) * gain) }
        }
        for c in 0..<channels { frame[c] = Float(Self.limit(Double(frame[c]))) }
    }

    /// Soft knee: untouched up to the threshold, then a tanh curve that never reaches full scale
    static func limit(_ x: Double) -> Double {
        let t = Constants.limiterThreshold, m = abs(x)
        guard m > t else { return x }
        return (t + (1 - t) * tanh((m - t) / (1 - t))) * (x < 0 ? -1 : 1)
    }
}

/// Processes `in` into `out` from `processed` up to `written`; false when there was nothing new
func pass(_ ring: Ring, _ enhancer: inout Enhancer) -> Bool {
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
        enhancer.process(frame)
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
    private var settings = Settings()
    private var flushed = false

    func run() {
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
            update(event["settings"])
            let supports = event["supports"] as? [String] ?? []
            if supports.contains(Constants.capability) {
                output.send(["cmd": "audio_subscribe", "stream": Constants.processStream])
            } else {
                output.send(["cmd": "status", "text": "Enhancer needs YarixAmp 0.16 or newer"])
            }
        case "settings":
            update(event["settings"])
        case "state":
            condition.withLock {
                playing = event["state"] as? String == "playing"
                condition.broadcast()
            }
        case "audio_ready":
            guard event["stream"] as? String == Constants.processStream, let path = event["path"] as? String else { break }
            let mapped = Ring(path: path)
            if mapped == nil { output.send(["cmd": "status", "text": "Enhancer: can't open the sound ring"]) }
            condition.withLock {
                ring = mapped
                condition.broadcast()
            }
        case "audio_flush":
            condition.withLock { flushed = true }
        case "quit":
            return false
        default:
            break
        }
        return true
    }

    private func update(_ raw: Any?) {
        guard let values = raw as? [String: Any] else { return }
        condition.withLock {
            func knob(_ key: String) -> Double? { (values[key] as? Int).map { min(1, max(0, Double($0) / Constants.knobMax)) } }
            if let power = values[Constants.powerKey] as? Bool { settings.power = power }
            if let value = knob(Constants.fidelityKey) { settings.fidelity = value }
            if let value = knob(Constants.ambienceKey) { settings.ambience = value }
            if let value = knob(Constants.surroundKey) { settings.surround = value }
            if let value = knob(Constants.boostKey) { settings.boost = value }
            if let value = knob(Constants.hyperbassKey) { settings.hyperbass = value }
            if let output = values[Constants.outputKey] as? String { settings.headphones = output == Constants.headphones }
        }
    }

    /// Looks at the ring only while YarixAmp plays; otherwise sleeps on the condition
    private func audioLoop() {
        var current: Ring?
        var enhancer: Enhancer?
        while true {
            condition.lock()
            while !(playing && ring != nil) { condition.wait() }
            let ring = self.ring!
            let settings = self.settings
            let flush = flushed
            flushed = false
            condition.unlock()
            if current !== ring || enhancer == nil {
                current = ring
                enhancer = Enhancer(rate: ring.rate, channels: ring.channels, settings: settings)
            }
            if enhancer!.settings != settings { enhancer!.settings = settings }
            if flush { enhancer!.reset() }
            if !pass(ring, &enhancer!) { usleep(Constants.pollMicroseconds) }
        }
    }
}

// MARK: - Self-check (build.sh)

/// A ring as YarixAmp makes it, one pass, and the sums checked
private func selfTest() -> Bool {
    let frames = 1024, channels = 2
    let path = NSTemporaryDirectory() + "dsp_enhancer-selftest.ring"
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
    for _ in 0..<256 { for value: Float in [1, 0] { withUnsafeBytes(of: value) { samples.append(contentsOf: $0) } } }
    handle.write(samples)
    handle.seek(toFileOffset: UInt64(Constants.writtenOffset))
    withUnsafeBytes(of: UInt64(256)) { handle.write(Data($0)) }
    try? handle.close()
    defer { unlink(path) }
    guard let ring = Ring(path: path) else { return false }
    // Power off: every sample exactly as it was
    var off = Enhancer(rate: ring.rate, channels: channels, settings: Settings(power: false, fidelity: 1, hyperbass: 1))
    guard pass(ring, &off), ring.processed == 256, !pass(ring, &off), ring.output[510] == 1, ring.output[511] == 0 else { return false }

    /// The loudest sample of each channel over the second half of a second of a tone (`channel` -1: both)
    func peaks(_ settings: Settings, hz: Double, amplitude: Double, channel: Int = -1) -> [Double] {
        var enhancer = Enhancer(rate: 44_100, channels: 2, settings: settings)
        var top = [0.0, 0.0]
        var frame: [Float] = [0, 0]
        for n in 0..<44_100 {
            let x = Float(amplitude * sin(2 * Double.pi * hz * Double(n) / 44_100))
            frame = [channel == 1 ? 0 : x, channel == 0 ? 0 : x]
            frame.withUnsafeMutableBufferPointer { enhancer.process($0.baseAddress!) }
            if n > 22_050 { top = [max(top[0], Double(abs(frame[0]))), max(top[1], Double(abs(frame[1])))] }
        }
        return top
    }
    /// The loudest sample a while after a short burst ended
    func tail(_ settings: Settings) -> Double {
        var enhancer = Enhancer(rate: 44_100, channels: 2, settings: settings)
        var top = 0.0
        for n in 0..<22_050 {
            let x = n < 1_000 ? Float(0.3 * sin(2 * Double.pi * 1_000 * Double(n) / 44_100)) : 0
            var frame: [Float] = [x, x]
            frame.withUnsafeMutableBufferPointer { enhancer.process($0.baseAddress!) }
            if n > 4_000 { top = max(top, Double(abs(frame[0]))) }
        }
        return top
    }
    let flat = Settings()
    let bass = Settings(hyperbass: 1)
    let fidelity = Settings(fidelity: 1)
    let boost = Settings(boost: 1)
    return abs(peaks(flat, hz: 1_000, amplitude: 0.5)[0] - 0.5) < 1e-3         // all knobs at 0: as it was
        && peaks(bass, hz: 50, amplitude: 0.1)[0] > 0.3                       // Hyperbass: the lows up
        && abs(peaks(bass, hz: 2_000, amplitude: 0.1)[0] - 0.1) < 0.01        // ...the rest as it was
        && peaks(bass, hz: 50, amplitude: 1)[0] <= 1                          // ...and never past full scale
        && peaks(fidelity, hz: 8_000, amplitude: 0.1)[0] > 0.15               // Fidelity: the highs up
        && abs(peaks(fidelity, hz: 100, amplitude: 0.1)[0] - 0.1) < 0.01      // ...the lows as they were
        && peaks(Settings(headphones: true), hz: 300, amplitude: 0.3, channel: 0)[1] > 0.05 // a left-only sound reaches the right ear
        && tail(Settings(ambience: 1)) > 0.01 && tail(flat) == 0               // Ambience: the room rings on after the sound
        && peaks(boost, hz: 1_000, amplitude: 0.05)[0] > 0.1                  // Dynamic Boost: quiet gets louder
        && peaks(boost, hz: 1_000, amplitude: 0.9)[0] <= 1                    // ...loud stays under full scale
}

if CommandLine.arguments.contains("--selftest") {
    let ok = selfTest()
    print(ok ? "dsp_enhancer self-test passed" : "dsp_enhancer self-test FAILED")
    exit(ok ? 0 : 1)
}
Plugin().run()
