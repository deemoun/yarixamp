//! Offline macOS encoders. Callers own a private staging directory and publication.
use objc2::{AnyThread, rc::autoreleasepool, runtime::AnyObject};
use objc2_avf_audio::*;
use objc2_foundation::{NSDictionary, NSNumber, NSURL};
use std::{
    ffi::{CStr, c_char},
    path::Path,
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const BLOCK: u32 = 16384;

fn write(
    path: &Path,
    codec: &str,
    kbps: u32,
    format: &AVAudioFormat,
    mut fill: impl FnMut(&AVAudioPCMBuffer) -> Result<u32>,
) -> Result<u64> {
    if !matches!(kbps, 128 | 160 | 192 | 256 | 320) {
        return Err("Invalid encoder bitrate".into());
    }
    if path.symlink_metadata().is_ok() {
        return Err("Output already exists".into());
    }
    let url = NSURL::from_file_path(path).ok_or("Invalid output path")?;
    // Standard processing format is planar Float32. The file encoder handles quantization.
    autoreleasepool(|_| unsafe {
        let rate = format.sampleRate();
        let channels = format.channelCount();
        if !(1..=8).contains(&channels) || !(8000.0..=384000.0).contains(&rate) {
            return Err("Unsupported sample rate or channel count".into());
        }
        let id = match codec {
            "wav" | "aiff" => *b"lpcm",
            "flac" => *b"flac",
            "alac" => *b"alac",
            "aac" => *b"aac ",
            _ => return Err("Unsupported audio encoder".into()),
        };
        let mut entries = vec![
            (AVFormatIDKey, NSNumber::new_u32(u32::from_be_bytes(id))),
            (AVSampleRateKey, NSNumber::new_f64(rate)),
            (AVNumberOfChannelsKey, NSNumber::new_u32(channels)),
        ];
        match codec {
            "wav" | "aiff" => entries.extend([
                (AVLinearPCMBitDepthKey, NSNumber::new_u32(16)),
                (AVLinearPCMIsFloatKey, NSNumber::new_bool(false)),
                (
                    AVLinearPCMIsBigEndianKey,
                    NSNumber::new_bool(codec == "aiff"),
                ),
            ]),
            "aac" => entries.push((AVEncoderBitRateKey, NSNumber::new_u32(kbps * 1000))),
            _ => entries.push((AVEncoderBitDepthHintKey, NSNumber::new_u32(16))),
        }
        let keys = entries
            .iter()
            .map(|(k, _)| k.ok_or("Missing encoder setting"))
            .collect::<std::result::Result<Vec<_>, _>>()?;
        let values: Vec<&AnyObject> = entries.iter().map(|(_, v)| &**v as &AnyObject).collect();
        let settings = NSDictionary::from_slices(&keys, &values);
        let file =
            AVAudioFile::initForWriting_settings_error(AVAudioFile::alloc(), &url, &settings)
                .map_err(|e| e.to_string())?;
        let buffer = AVAudioPCMBuffer::initWithPCMFormat_frameCapacity(
            AVAudioPCMBuffer::alloc(),
            format,
            BLOCK,
        )
        .ok_or("Cannot allocate output buffer")?;
        let mut total = 0;
        loop {
            let frames = fill(&buffer)?;
            if frames == 0 {
                break;
            }
            buffer.setFrameLength(frames);
            file.writeFromBuffer_error(&buffer)
                .map_err(|e| e.to_string())?;
            total += frames as u64;
        }
        if total == 0 {
            return Err("No playable audio in the requested range".into());
        }
        Ok(total)
    })
}

#[cfg(feature = "local-playback")]
pub fn encode(
    mut source: impl rodio::Source,
    path: &Path,
    codec: &str,
    kbps: u32,
    cancel: &std::sync::atomic::AtomicBool,
) -> Result<u64> {
    let channels = source.channels().get() as u32;
    let rate = source.sample_rate().get() as f64;
    let format = unsafe {
        AVAudioFormat::initStandardFormatWithSampleRate_channels(
            AVAudioFormat::alloc(),
            rate,
            channels,
        )
    }
    .ok_or("Invalid audio format")?;
    write(path, codec, kbps, &format, |buffer| {
        if cancel.load(std::sync::atomic::Ordering::Relaxed) {
            return Err("Canceled".into());
        }
        // AVAudioPCMBuffer owns one plane of BLOCK floats per channel.
        let planes = unsafe { buffer.floatChannelData() };
        if planes.is_null() {
            return Err("Invalid PCM buffer".into());
        }
        for frame in 0..BLOCK {
            for c in 0..channels {
                let Some(sample) = source.next() else {
                    if c != 0 {
                        return Err("Incomplete audio frame".into());
                    }
                    return Ok(frame);
                };
                if !sample.is_finite() {
                    return Err("Non-finite audio sample".into());
                }
                unsafe {
                    *(*planes.add(c as usize)).as_ptr().add(frame as usize) = sample;
                }
            }
        }
        Ok(BLOCK)
    })
}

// The CD host also supplies Core Audio file types outside the desktop decoder list.
#[unsafe(no_mangle)]
unsafe extern "C" fn yarixamp_convert_audio(
    input: *const c_char,
    output: *const c_char,
    codec: *const c_char,
    kbps: u32,
    start: f64,
    end: f64,
    cancel: extern "C" fn() -> bool,
) -> bool {
    if input.is_null()
        || output.is_null()
        || codec.is_null()
        || !start.is_finite()
        || start < 0.
        || !end.is_finite()
        || (end != -1. && end <= start)
    {
        return false;
    }
    std::panic::catch_unwind(|| {
        autoreleasepool(|_| unsafe {
            let input = NSURL::from_file_path(CStr::from_ptr(input).to_str().ok()?)?;
            let source = AVAudioFile::initForReading_error(AVAudioFile::alloc(), &input).ok()?;
            let format = source.processingFormat();
            let rate = format.sampleRate();
            let first = (start * rate) as i64;
            let last = if end < 0. {
                source.length()
            } else {
                source.length().min((end * rate) as i64)
            };
            if first >= last {
                return None;
            }
            source.setFramePosition(first);
            write(
                Path::new(CStr::from_ptr(output).to_str().ok()?),
                CStr::from_ptr(codec).to_str().ok()?,
                kbps,
                &format,
                |buffer| {
                    if cancel() {
                        return Err("Canceled".into());
                    }
                    let n = (last - source.framePosition()).clamp(0, BLOCK as i64) as u32;
                    if n == 0 {
                        return Ok(0);
                    }
                    source
                        .readIntoBuffer_frameCount_error(buffer, n)
                        .map_err(|e| e.to_string())?;
                    Ok(buffer.frameLength())
                },
            )
            .ok()
        })
    })
    .ok()
    .flatten()
    .is_some()
}
