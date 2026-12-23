//! Offline General MIDI synthesis with the system instrument bank.
use objc2::{AnyThread, msg_send, rc::autoreleasepool};
use objc2_audio_toolbox::AudioComponentDescription;
use objc2_avf_audio::*;
use objc2_foundation::{NSData, NSError};
use std::{
    fs::File,
    io::{BufWriter, Read},
    os::fd::BorrowedFd,
};

pub(crate) const TAIL: f64 = 1.5;
pub(crate) const RATE: u32 = 44100;

pub(crate) fn render(input: File, output: File) -> Result<(), Box<dyn std::error::Error>> {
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
        while remaining > 0 {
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
        wav.finalize()?;
        Ok(())
    })
}

// The host owns both fresh descriptors and publishes the output only on success.
#[unsafe(no_mangle)]
unsafe extern "C" fn yarixamp_render_midi(input: i32, output: i32) -> bool {
    if input < 0 || output < 0 || input == output {
        return false;
    }
    std::panic::catch_unwind(|| {
        let file = |fd| {
            unsafe { BorrowedFd::borrow_raw(fd) }
                .try_clone_to_owned()
                .map(File::from)
        };
        render(file(input).ok()?, file(output).ok()?).ok()
    })
    .ok()
    .flatten()
    .is_some()
}
