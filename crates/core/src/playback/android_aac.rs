use super::*;
use std::{ffi::c_void, os::fd::AsRawFd};

unsafe extern "C" {
    fn android_aac_open(fd: i32, length: i64, duration: &mut i64) -> *mut c_void;
    fn android_aac_seek(decoder: *mut c_void, us: i64) -> bool;
    fn radio_aac_decode(
        decoder: *mut c_void,
        packet: *const u8,
        len: i32,
        pcm: *mut f32,
        capacity: i32,
        rate: &mut u32,
        channels: &mut u32,
    ) -> i32;
    fn radio_aac_close(decoder: *mut c_void);
}

pub(super) struct Aac {
    decoder: *mut c_void,
    duration: Option<Duration>,
    rate: u32,
    channels: u32,
    samples: Vec<f32>,
    pos: usize,
    end: usize,
}

// The extractor and synchronous codec move together to one PCM producer.
unsafe impl Send for Aac {}
impl Drop for Aac {
    fn drop(&mut self) {
        unsafe { radio_aac_close(self.decoder) }
    }
}

impl Aac {
    pub fn open(file: File) -> Result<Self> {
        let mut us = 0;
        let decoder = unsafe {
            android_aac_open(
                file.as_raw_fd(),
                file.metadata()?.len().try_into()?,
                &mut us,
            )
        };
        if decoder.is_null() {
            return Err("Android AAC decoder unavailable or unsupported file".into());
        }
        let mut s = Self {
            decoder,
            duration: (us > 0).then(|| Duration::from_micros(us as u64)),
            rate: 0,
            channels: 0,
            samples: vec![0.; 16384],
            pos: 0,
            end: 0,
        };
        if !s.fill() {
            return Err("Android AAC decoder produced no audio".into());
        }
        Ok(s)
    }
    fn fill(&mut self) -> bool {
        let (mut rate, mut channels) = (0, 0);
        let n = unsafe {
            radio_aac_decode(
                self.decoder,
                std::ptr::null(),
                0,
                self.samples.as_mut_ptr(),
                self.samples.len() as i32,
                &mut rate,
                &mut channels,
            )
        };
        if n <= 0 || (self.rate != 0 && (self.rate, self.channels) != (rate, channels)) {
            return false;
        }
        self.rate = rate;
        self.channels = channels;
        self.pos = 0;
        self.end = n as usize;
        true
    }
}
impl Iterator for Aac {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        if self.pos == self.end && !self.fill() {
            return None;
        }
        self.pos += 1;
        Some(self.samples[self.pos - 1])
    }
}
impl Source for Aac {
    fn current_span_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> rodio::ChannelCount {
        rodio::ChannelCount::new(self.channels as u16).unwrap()
    }
    fn sample_rate(&self) -> rodio::SampleRate {
        rodio::SampleRate::new(self.rate).unwrap()
    }
    fn total_duration(&self) -> Option<Duration> {
        self.duration
    }
    fn try_seek(&mut self, pos: Duration) -> std::result::Result<(), rodio::source::SeekError> {
        if !unsafe { android_aac_seek(self.decoder, pos.as_micros() as i64) } {
            return Err(rodio::source::SeekError::NotSupported {
                underlying_source: "Android AAC",
            });
        }
        self.pos = self.end;
        Ok(())
    }
}
