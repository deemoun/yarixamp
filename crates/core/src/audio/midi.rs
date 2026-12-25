//! Offline General MIDI synthesis on a cancellable producer thread.
#[cfg(all(target_os = "macos", feature = "local-playback"))]
use objc2::{AnyThread, msg_send, rc::autoreleasepool};
#[cfg(all(target_os = "macos", feature = "local-playback"))]
use objc2_audio_toolbox::AudioComponentDescription;
#[cfg(all(target_os = "macos", feature = "local-playback"))]
use objc2_avf_audio::*;
#[cfg(all(target_os = "macos", feature = "local-playback"))]
use objc2_foundation::{NSData, NSError};
#[cfg(feature = "local-playback")]
use std::{
    fs::File,
    io::{BufWriter, Read},
};

pub(crate) const TAIL: f64 = 1.5;
pub(crate) const RATE: u32 = 44100;

#[cfg(feature = "local-playback")]
pub(crate) fn render(
    input: File,
    output: File,
    cancelled: &std::sync::atomic::AtomicBool,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut bytes = Vec::new();
    input.take((16 << 20) + 1).read_to_end(&mut bytes)?;
    if bytes.len() > 16 << 20 {
        return Err("MIDI exceeds 16 MiB".into());
    }
    let music = crate::metadata::midi(&bytes).ok_or("Invalid MIDI")?;
    let data = crate::metadata::midi_data(&bytes).ok_or("Invalid RMID")?;
    let mut remaining = ((music.duration + TAIL) * RATE as f64).round() as u64;
    if remaining > (u32::MAX as u64 - 128) / 8 {
        return Err("MIDI exceeds WAV capacity".into());
    }
    let mut wav = hound::WavWriter::new(
        BufWriter::new(output),
        hound::WavSpec {
            channels: 2,
            sample_rate: RATE,
            bits_per_sample: 32,
            sample_format: hound::SampleFormat::Float,
        },
    )?;
    #[cfg(not(target_os = "macos"))]
    {
        let sequence = rumpl::midi::parse(data)?;
        let mut sequencer = rumpl::sequencer::Sequencer::new(&sequence, RATE, TAIL as f32);
        let mut synth = rumpl::synth::Synth::new(RATE as f32);
        let mut pcm = [0.; 4096 * 2];
        while remaining > 0 {
            if cancelled.load(std::sync::atomic::Ordering::Relaxed) {
                return Err("MIDI render cancelled".into());
            }
            let frames = remaining.min(4096);
            let block = &mut pcm[..frames as usize * 2];
            sequencer.render_block(&mut synth, block);
            for &sample in block.iter() {
                wav.write_sample(sample)?;
            }
            remaining -= frames;
        }
        wav.finalize()?;
        Ok(())
    }
    #[cfg(target_os = "macos")]
    // The engine, sequencer and planar buffer stay on this thread for the entire render.
    autoreleasepool(|_| unsafe {
        let engine = AVAudioEngine::new();
        let synth = AVAudioUnitMIDIInstrument::initWithAudioComponentDescription(
            AVAudioUnitMIDIInstrument::alloc(),
            AudioComponentDescription {
                componentType: u32::from_be_bytes(*b"aumu"),
                componentSubType: u32::from_be_bytes(*b"dls "),
                componentManufacturer: u32::from_be_bytes(*b"appl"),
                componentFlags: 0,
                componentFlagsMask: 0,
            },
        );
        engine.attachNode(&synth);
        engine.connect_to_format(&synth, &engine.mainMixerNode(), None);
        let format = AVAudioFormat::initStandardFormatWithSampleRate_channels(
            AVAudioFormat::alloc(),
            RATE as f64,
            2,
        )
        .ok_or("Invalid MIDI format")?;
        engine
            .enableManualRenderingMode_format_maximumFrameCount_error(
                AVAudioEngineManualRenderingMode::Offline,
                &format,
                4096,
            )
            .map_err(|e| e.to_string())?;
        let seq = AVAudioSequencer::initWithAudioEngine(AVAudioSequencer::alloc(), &engine);
        seq.loadFromData_options_error(
            &NSData::with_bytes(data),
            AVMusicSequenceLoadOptions::empty(),
        )
        .map_err(|e| e.to_string())?;
        for track in seq.tracks().iter() {
            track.setDestinationAudioUnit(Some(&synth));
        }
        let buf = AVAudioPCMBuffer::initWithPCMFormat_frameCapacity(
            AVAudioPCMBuffer::alloc(),
            &format,
            4096,
        )
        .ok_or("Invalid MIDI buffer")?;
        engine.startAndReturnError().map_err(|e| e.to_string())?;
        seq.prepareToPlay();
        seq.startAndReturnError().map_err(|e| e.to_string())?;
        while remaining > 0 && !cancelled.load(std::sync::atomic::Ordering::Relaxed) {
            let count = remaining.min(4096) as u32;
            let status: isize = msg_send![&*engine, renderOffline: count, toBuffer: &*buf, error: std::ptr::null_mut::<*mut NSError>()];
            let n = buf.frameLength();
            let channels = buf.floatChannelData();
            if status != 0 || n == 0 || n > count || channels.is_null() {
                return Err("MIDI rendering failed".into());
            }
            for i in 0..n as usize {
                for channel in std::slice::from_raw_parts(channels, 2) {
                    wav.write_sample(*channel.as_ptr().add(i))?;
                }
            }
            remaining -= n as u64;
        }
        seq.stop();
        engine.stop();
        if remaining > 0 {
            return Err("MIDI render cancelled".into());
        }
        wav.finalize()?;
        Ok(())
    })
}
