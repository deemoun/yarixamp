//! File-only macOS decoding and bounded measurements, off the device callback.
use objc2::{
    AnyThread,
    rc::{Retained, autoreleasepool},
};
use objc2_avf_audio::{AVAudioFile, AVAudioPCMBuffer};
use objc2_foundation::NSURL;
use rodio::{ChannelCount, SampleRate, Source, source::SeekError};
use std::{path::Path, time::Duration};

const BLOCK: u32 = 4096;
pub(crate) struct Native {
    file: Retained<AVAudioFile>,
    buffer: Retained<AVAudioPCMBuffer>,
    channels: ChannelCount,
    planes: [usize; 8],
    rate: SampleRate,
    frames: u64,
    index: usize,
    ready: usize,
}
// Both objects are private to this source. Reads and seeks require exclusive access.
unsafe impl Send for Native {}

impl Native {
    pub(crate) fn open(path: &Path) -> Option<Self> {
        let url = NSURL::from_file_path(path)?;
        autoreleasepool(|_| unsafe {
            let file = AVAudioFile::initForReading_error(AVAudioFile::alloc(), &url).ok()?;
            let id = file.fileFormat().streamDescription().as_ref().mFormatID;
            if !matches!(&id.to_be_bytes(), b"aac " | b"aach" | b"aacp") {
                return None;
            }
            let format = file.processingFormat();
            let n = format.channelCount();
            let hz = format.sampleRate();
            let frames = u64::try_from(file.length()).ok()?;
            if !(1..=8).contains(&n)
                || !(8000.0..=384000.).contains(&hz)
                || frames == 0
                || frames as f64 / hz > crate::playlist::MAX_SECONDS
            {
                return None;
            }
            // Core Audio AAC layouts put the center first. Use the actual processing layout.
            use objc2_core_audio_types as ca;
            let tag = format
                .channelLayout()
                .map(|layout| layout.layoutTag())
                .unwrap_or_default();
            let planes = match tag {
                ca::kAudioChannelLayoutTag_AAC_3_0 | ca::kAudioChannelLayoutTag_AAC_5_0 => {
                    [1, 2, 0, 3, 4, 5, 6, 7]
                }
                ca::kAudioChannelLayoutTag_AAC_5_1 => [1, 2, 0, 5, 3, 4, 6, 7],
                ca::kAudioChannelLayoutTag_AAC_6_1 => [1, 2, 0, 6, 5, 3, 4, 7],
                ca::kAudioChannelLayoutTag_AAC_7_1 => [3, 4, 0, 7, 1, 2, 5, 6],
                ca::kAudioChannelLayoutTag_AAC_7_1_B => [1, 2, 0, 7, 5, 6, 3, 4],
                ca::kAudioChannelLayoutTag_AAC_7_1_C => [1, 2, 0, 5, 3, 4, 6, 7],
                _ => [0, 1, 2, 3, 4, 5, 6, 7],
            };
            if planes[..n as usize].iter().any(|&i| i >= n as usize) {
                return None;
            }
            let buffer = AVAudioPCMBuffer::initWithPCMFormat_frameCapacity(
                AVAudioPCMBuffer::alloc(),
                &format,
                BLOCK,
            )?;
            if buffer.floatChannelData().is_null() {
                return None;
            }
            Some(Self {
                file,
                planes,
                buffer,
                channels: ChannelCount::new(n as u16)?,
                rate: SampleRate::new(hz as u32)?,
                frames,
                index: 0,
                ready: 0,
            })
        })
    }
}
impl Iterator for Native {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        let channels = self.channels.get() as usize;
        if self.index >= self.ready {
            self.ready = autoreleasepool(|_| unsafe {
                self.file
                    .readIntoBuffer_frameCount_error(&self.buffer, BLOCK)
                    .ok()?;
                Some(self.buffer.frameLength() as usize * channels)
            })?;
            self.index = 0;
            if self.ready == 0 {
                return None;
            }
        }
        let i = self.index;
        self.index += 1;
        // AVAudioFile's default processing format is planar Float32.
        Some(unsafe {
            *(*self
                .buffer
                .floatChannelData()
                .add(self.planes[i % channels]))
            .as_ptr()
            .add(i / channels)
        })
    }
}
impl Source for Native {
    fn current_span_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> ChannelCount {
        self.channels
    }
    fn sample_rate(&self) -> SampleRate {
        self.rate
    }
    fn total_duration(&self) -> Option<Duration> {
        Some(Duration::from_secs_f64(
            self.frames as f64 / self.rate.get() as f64,
        ))
    }
    fn try_seek(&mut self, pos: Duration) -> Result<(), SeekError> {
        let frame = (pos.as_secs_f64() * self.rate.get() as f64).round() as u64;
        unsafe { self.file.setFramePosition(frame.min(self.frames) as i64) }
        self.ready = 0;
        Ok(())
    }
}

pub(crate) fn edges(
    source: &mut dyn Source,
    db: f64,
    seconds: f64,
    cancelled: &std::sync::atomic::AtomicBool,
) -> Option<(u64, u64)> {
    if !(-48.0..=0.).contains(&db) || !(0.0..=10.).contains(&seconds) {
        return None;
    }
    let hz = source.sample_rate().get() as f64;
    let frames = (source.total_duration()?.as_secs_f64() * hz).round() as u64;
    let count = (frames / 2).min((seconds * hz) as u64);
    let channels = source.channels().get();
    let cutoff = 10f32.powf(db as f32 / 20.);
    let mut scan = |start: u64, head: bool| {
        if start != 0 {
            source
                .try_seek(Duration::from_secs_f64(start as f64 / hz))
                .ok()?;
        }
        let mut quiet = 0;
        for frame in 0..count {
            if frame % 1024 == 0 && cancelled.load(std::sync::atomic::Ordering::Relaxed) {
                return None;
            }
            let mut silent = true;
            for _ in 0..channels {
                silent &= source.next()?.abs() <= cutoff;
            }
            if silent {
                quiet += 1;
            } else if head {
                break;
            } else {
                quiet = 0;
            }
        }
        Some(quiet)
    };
    let lead = scan(0, true)?;
    let tail = scan(frames - count, false)?;
    if lead == count && tail == count && frames <= count * 2 + 1 {
        return None;
    }
    Some((lead, tail))
}
