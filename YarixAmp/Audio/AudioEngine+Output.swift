import YarixAmpCore
import YarixAmpObjC
import Foundation
import AVFoundation
import AudioToolbox

extension AudioEngine {
    // MARK: - Output Device Selection & Routing
    @discardableResult
    public func setOutputDevice(deviceID: AudioDeviceID?) -> Bool {
        stalledRecoveryAttempts = 0
        let savedTime = currentTime
        guard let changed = applyOutputDevice(deviceID) else { return false }
        if changed { restoreAfterOutputChange(at: savedTime) }
        return true
    }

    /// Returns whether the HAL route changed, or nil if the requested route could not be applied.
    func applyOutputDevice(_ deviceID: AudioDeviceID?, force: Bool = false) -> Bool? {
        guard deviceID != 0 else { return nil }
        if let previous = hardware {
            let id = deviceID ?? yarixamp_default_output()
            guard id != 0 else { return nil }
            let changed = previous.device != id
            if changed || force {
                guard let next = YarixAmpOutput(engine: engine, device: id, muted: Self.isTestRun) else { return nil }
                previous.stop()
                if engine.isRunning && !next.start() {
                    _ = previous.start()
                    return nil
                }
                hardware = next
            }
            currentOutputDeviceID = deviceID
            return changed
        }
        guard let audioUnit = engine.outputNode.audioUnit else { return nil }
        var changed = false
        let status = yarixamp_route(UnsafeMutableRawPointer(audioUnit), deviceID ?? 0, force, &changed)
        guard status == noErr else {
            print("AudioEngine: output routing failed, status \(status)")
            return nil
        }
        currentOutputDeviceID = deviceID
        silenceIfTestRun()
        return changed
    }
}

extension AudioEngine {
    /// Output ▸ Configure ▸ Status, as DirectSound output v2.2.6 shows it: "Not active." when stopped, else the device,
    /// the formats and the position; always the time played since launch
    public var outputStatusText: String {
        func clock(_ seconds: TimeInterval) -> String {
            let ms = Int((max(0, seconds) * 1000).rounded())
            return String(format: "%d:%02d.%03d", ms / 60_000, ms / 1000 % 60, ms % 1000)
        }
        func describe(_ format: AVAudioFormat?) -> String {
            guard let format, format.sampleRate > 0 else { return "-" }
            return "\(Int(format.sampleRate)) Hz, \(format.channelCount) channel\(format.channelCount == 1 ? "" : "s")"
        }
        var lines: [String]
        if status == .stopped {
            lines = ["Not active."]
        } else {
            let source = isStreaming ? streamFormat : audioFile?.processingFormat
            lines = ["Device: \(AudioDeviceManager.shared.activeDevice?.name ?? "-")",
                     "Output format: \(describe(engine.outputNode.outputFormat(forBus: AudioNodeBus.main)))",
                     "Source format: \(describe(source))",
                     "State: \(status == .paused ? "paused" : "playing")",
                     "Position: \(clock(currentTime))"]
        }
        lines += ["", "Total time played: \(clock(totalTimePlayed))"]
        return lines.joined(separator: "\n")
    }
}
