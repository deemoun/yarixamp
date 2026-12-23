//! File-only macOS decoding and bounded measurements, off the device callback.
use objc2::{
    AnyThread,
    rc::{Retained, autoreleasepool},
};
use objc2_avf_audio::{AVAudioFile, AVAudioPCMBuffer};
use objc2_foundation::NSURL;
use rodio::{ChannelCount, SampleRate, Source, source::SeekError};
use std::{
    ffi::{CStr, c_char},
    path::Path,
    time::Duration,
};

const BLOCK: u32 = 4096;
pub(crate) struct Native {
    file: Retained<AVAudioFile>,
    buffer: Retained<AVAudioPCMBuffer>,
    channels: ChannelCount,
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
            *(*self.buffer.floatChannelData().add(i % channels))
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

pub(crate) fn edges(source: &mut dyn Source, db: f64, seconds: f64) -> Option<(u64, u64)> {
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
        for _ in 0..count {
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

#[unsafe(no_mangle)]
unsafe extern "C" fn yarixamp_silent_edges(
    path: *const c_char,
    db: f64,
    seconds: f64,
    trail: *mut i64,
) -> i64 {
    if path.is_null() || trail.is_null() {
        return 0;
    }
    let path = Path::new(
        <std::ffi::OsStr as std::os::unix::ffi::OsStrExt>::from_bytes(
            unsafe { CStr::from_ptr(path) }.to_bytes(),
        ),
    );
    let (a, b) = Native::open(path)
        .and_then(|mut f| edges(&mut f, db, seconds))
        .unwrap_or_default();
    unsafe { *trail = b as i64 };
    a as i64
}
