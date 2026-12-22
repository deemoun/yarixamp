import Foundation
import AVFoundation
import YarixAmpCore

extension AudioEngine {
    public func reinstallMixerTap() {
        stopMonitor()
        updateAnalysisTap()
    }

    func stopMonitor() {
        monitorTimer?.invalidate()
        monitorTimer = nil
        yarixamp_monitor(mix, false)
    }

    func updateAnalysisTap() {
        guard isAnalysisEnabled && status == .playing else {
            guard isAnalysisTapInstalled else { return }
            stopMonitor()
            visualizerFrame.clear()
            onVisualizerFrame?(visualizerFrame)
            return
        }
        let window = fftAnalyzer.windowSize
        guard !isAnalysisTapInstalled, graphRate > 0,
              let format = AVAudioFormat(standardFormatWithSampleRate: graphRate, channels: 2),
              let buffer = AVAudioPCMBuffer(pcmFormat: format, frameCapacity: AVAudioFrameCount(window)),
              let channels = buffer.floatChannelData else { return }
        buffer.frameLength = buffer.frameCapacity
        yarixamp_monitor(mix, true)
        var silentWindows = 0
        let timer = Timer(timeInterval: 1.0 / 60, repeats: true) { [weak self] _ in
            guard let self else { return }
            var received = false
            // Keep PCM history intact, but only draw the latest complete window.
            for _ in 0..<16 {
                guard yarixamp_monitor_read(self.mix, channels[0], channels[1], window) else { break }
                VisualizerPCMFeed.add(buffer)
                received = true
            }
            guard received else { return }
            let frame = self.visualizerFrame
            var hasSignal = false
            let slot = frame.write { spectrum, waveform in
                hasSignal = self.fftAnalyzer.analyze(channels: channels, channelCount: 2,
                    startFrame: 0, frameCount: window, spectrum: &spectrum, waveform: &waveform)
            }
            silentWindows = hasSignal ? 0 : silentWindows + 1
            guard silentWindows <= AppConstants.Audio.silentVisualizerWindowLimit else { return }
            frame.publish(slot: slot)
            self.onVisualizerFrame?(frame)
        }
        monitorTimer = timer
        RunLoop.main.add(timer, forMode: .common)
    }

    public var isAnalysisTapInstalled: Bool { monitorTimer != nil }
}
