import Foundation

private enum Constants {
    static let timerKey = "timer"
    static let actionKey = "action"
    static let off = "Off"
    static let endOfTrack = "At end of current track"
    static let fadeout = "Stop with fadeout"
    static let stop = "Stop"
    static let pause = "Pause"
    static let secondsPerMinuteEnvironment = "GEN_SLEEP_SECONDS_PER_MINUTE"
    static let defaultSecondsPerMinute = 60.0
    static let statusOff = "Sleep timer: off"
    static let skinCapability = "window.skin"
}

private final class Output {
    private let lock = NSLock()

    func send(_ object: [String: Any]) {
        guard JSONSerialization.isValidJSONObject(object),
              var data = try? JSONSerialization.data(withJSONObject: object, options: [.sortedKeys]) else { return }
        data.append(0x0a)
        lock.lock()
        FileHandle.standardOutput.write(data)
        lock.unlock()
    }
}

private final class SleepTimer {
    private let queue = DispatchQueue(label: "YarixAmpSleepTimer")
    private let output = Output()
    private var timer = Constants.off
    private var action = Constants.fadeout
    private var ticker: DispatchSourceTimer?
    private let secondsPerMinute: Double
    /// YarixAmp draws our skinned window (0.16+): its display shows the time left
    private var hasSkin = false

    init(environment: [String: String] = ProcessInfo.processInfo.environment) {
        // shortcut: this environment override makes the build self-check finish in one second; YarixAmp never sets it.
        secondsPerMinute = environment[Constants.secondsPerMinuteEnvironment].flatMap(Double.init)
            .flatMap { $0 > 0 ? $0 : nil } ?? Constants.defaultSecondsPerMinute
    }

    func run() {
        while let line = readLine() {
            guard let data = line.data(using: .utf8),
                  let event = try? JSONSerialization.jsonObject(with: data) as? [String: Any] else { continue }
            let keepRunning = queue.sync { handle(event) }
            if !keepRunning { return }
        }
        queue.sync { cancel() }
    }

    private func handle(_ event: [String: Any]) -> Bool {
        switch event["event"] as? String {
        case "hello":
            hasSkin = (event["supports"] as? [String])?.contains(Constants.skinCapability) == true
            guard let settings = event["settings"] as? [String: Any] else { return true }
            action = settings[Constants.actionKey] as? String ?? Constants.fadeout
            let restored = settings[Constants.timerKey] as? String ?? Constants.off
            timer = Constants.off
            if restored != Constants.off {
                output.send(["cmd": "setting", "key": Constants.timerKey, "value": Constants.off])
            }
        case "settings":
            if let settings = event["settings"] as? [String: Any] { apply(settings) }
        case "state":
            if event["state"] as? String == "stopped", timer == Constants.endOfTrack {
                timer = Constants.off
                // A manual Stop leaves YarixAmp's Stop after current flag on; the timer that set it clears it
                output.send(["cmd": "stop_after_current", "on": false])
                output.send(["cmd": "setting", "key": Constants.timerKey, "value": Constants.off])
                output.send(["cmd": "status", "text": Constants.statusOff])
                display("OFF")
            }
        case "quit":
            cancel()
            return false
        default:
            break
        }
        return true
    }

    private func apply(_ settings: [String: Any]) {
        let nextAction = settings[Constants.actionKey] as? String ?? action
        let nextTimer = settings[Constants.timerKey] as? String ?? timer
        action = [Constants.fadeout, Constants.stop, Constants.pause].contains(nextAction) ? nextAction : Constants.fadeout
        guard nextTimer != timer else { return }

        let previous = timer
        cancel()
        timer = nextTimer
        if previous == Constants.endOfTrack, nextTimer != Constants.endOfTrack {
            output.send(["cmd": "stop_after_current", "on": false])
        }
        if nextTimer == Constants.off {
            output.send(["cmd": "status", "text": Constants.statusOff])
            display("OFF")
        } else if nextTimer == Constants.endOfTrack {
            output.send(["cmd": "stop_after_current", "on": true])
            output.send(["cmd": "status", "text": "Sleep timer: end of current track"])
            display("END", "OF TRACK")
        } else if let minutes = minutes(from: nextTimer) {
            output.send(["cmd": "status", "text": "Sleep timer: \(minutes) min"])
            schedule(minutes: minutes, setting: nextTimer)
        } else {
            timer = Constants.off
            output.send(["cmd": "setting", "key": Constants.timerKey, "value": Constants.off])
            display("OFF")
        }
    }

    private func minutes(from value: String) -> Int? {
        guard let first = value.split(separator: " ").first, let minutes = Int(first), minutes > 0 else { return nil }
        return minutes
    }

    /// Counts down a minute at a time, so the window shows the minutes left
    private func schedule(minutes: Int, setting: String) {
        var left = minutes
        display("\(left)", "MIN LEFT")
        let ticker = DispatchSource.makeTimerSource(queue: queue)
        ticker.schedule(wallDeadline: .now() + secondsPerMinute, repeating: secondsPerMinute)
        ticker.setEventHandler { [weak self] in
            left -= 1
            if left > 0 { self?.display("\(left)", "MIN LEFT") } else { self?.fire(setting: setting) }
        }
        self.ticker = ticker
        ticker.resume()
    }

    /// The skinned window's display: big text and the caption under it
    private func display(_ left: String, _ unit: String = "") {
        guard hasSkin else { return }
        output.send(["cmd": "skin_text", "id": "left", "text": left])
        output.send(["cmd": "skin_text", "id": "unit", "text": unit])
    }

    private func fire(setting: String) {
        guard timer == setting else { return }
        let command = action == Constants.stop ? "stop" : action == Constants.pause ? "pause" : "fadeout"
        output.send(["cmd": command])
        timer = Constants.off
        cancel()
        output.send(["cmd": "setting", "key": Constants.timerKey, "value": Constants.off])
        output.send(["cmd": "status", "text": Constants.statusOff])
        display("OFF")
    }

    private func cancel() {
        ticker?.cancel()
        ticker = nil
    }
}

SleepTimer().run()
