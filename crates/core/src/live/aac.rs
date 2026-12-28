// Only the radio producer owns this decoder. Never pass a URL or file to a codec.
use rodio::{ChannelCount, SampleRate, Source};
use std::{ffi::c_void, io::Read, time::Duration};

#[cfg(target_os = "macos")]
pub(super) const UNAVAILABLE: &str =
    "AAC unavailable. Apple AudioToolbox could not decode this station. Try an MP3 stream.";
#[cfg(windows)]
pub(super) const UNAVAILABLE: &str = "AAC unavailable. Check Windows Media Foundation and the Media Feature Pack on Windows N, or try MP3.";
#[cfg(target_os = "android")]
pub(super) const UNAVAILABLE: &str =
    "AAC radio is unavailable. Android could not decode this stream.";
#[cfg(not(any(windows, target_os = "macos", target_os = "android")))]
pub(super) const UNAVAILABLE: &str =
    "AAC unavailable. Check GStreamer and its AAC decoder, or try an MP3 stream.";
const INVALID: &str = "Invalid or incomplete AAC stream.";
const RATES: [u32; 13] = [
    96000, 88200, 64000, 48000, 44100, 32000, 24000, 22050, 16000, 12000, 11025, 8000, 7350,
];

unsafe extern "C" {
    fn radio_aac_open(rate: u32, channels: u32, config: u16) -> *mut c_void;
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

fn header(h: &[u8; 7]) -> Result<(u16, usize), &'static str> {
    let rate = (h[2] >> 2) & 15;
    let channels = ((h[2] & 1) << 2) | (h[3] >> 6);
    let size = (usize::from(h[3] & 3) << 11) | (usize::from(h[4]) << 3) | usize::from(h[5] >> 5);
    let header_len = if h[1] & 1 == 0 { 9 } else { 7 };
    if h[0] != 255 || h[1] & 0xf6 != 0xf0 || rate >= 13 || size <= header_len {
        return Err(INVALID);
    }
    if h[2] >> 6 != 1 || h[6] & 3 != 0 || !(1..=2).contains(&channels) {
        return Err("Unsupported AAC profile. Choose a mono or stereo AAC-LC or HE-AAC stream.");
    }
    Ok((
        0x1000 | u16::from(rate) << 7 | u16::from(channels) << 3,
        size,
    ))
}

pub(super) struct Aac<R> {
    input: R,
    decoder: *mut c_void,
    config: u16,
    rate: SampleRate,
    channels: ChannelCount,
    packet: [u8; 8192],
    pcm: Vec<f32>,
    pos: usize,
    end: usize,
    eof: bool,
}

impl<R> Drop for Aac<R> {
    fn drop(&mut self) {
        if !self.decoder.is_null() {
            unsafe { radio_aac_close(self.decoder) }
        }
    }
}
impl<R: Read> Aac<R> {
    pub fn new(input: R) -> Result<Self, &'static str> {
        let mut s = Self {
            input,
            decoder: std::ptr::null_mut(),
            config: 0,
            rate: SampleRate::MIN,
            channels: ChannelCount::MIN,
            packet: [0; 8192],
            pcm: vec![0.; 65536],
            pos: 0,
            end: 0,
            eof: false,
        };
        if !s.fill()? {
            return Err(INVALID);
        }
        Ok(s)
    }
    pub(super) fn bitrate(&self) -> u32 {
        let size = (u32::from(self.packet[3] & 3) << 11)
            | (u32::from(self.packet[4]) << 3)
            | u32::from(self.packet[5] >> 5);
        let hz = RATES[usize::from(self.config >> 7 & 15)];
        (size * hz + 64000) / 128000
    }
    fn fill(&mut self) -> Result<bool, &'static str> {
        // Limit startup and lookahead if an installed decoder stops producing PCM.
        for _ in 0..32 {
            let mut len = 0;
            if !self.eof {
                if self
                    .input
                    .read(&mut self.packet[..1])
                    .map_err(|_| "Radio connection interrupted")?
                    == 0
                {
                    self.eof = true;
                } else {
                    self.input
                        .read_exact(&mut self.packet[1..7])
                        .map_err(|_| INVALID)?;
                    let (config, size) = header(self.packet[..7].try_into().unwrap())?;
                    self.input
                        .read_exact(&mut self.packet[7..size])
                        .map_err(|_| INVALID)?;
                    if self.decoder.is_null() {
                        let hz = RATES[usize::from(config >> 7 & 15)];
                        self.decoder =
                            unsafe { radio_aac_open(hz, u32::from(config >> 3 & 15), config) };
                        if self.decoder.is_null() {
                            return Err(UNAVAILABLE);
                        }
                        self.config = config;
                    } else if config != self.config {
                        return Err("AAC station changed format. Reconnect to resume.");
                    }
                    len = size;
                }
            }
            if self.decoder.is_null() {
                return Ok(false);
            }
            let (mut rate, mut channels) = (0, 0);
            let n = unsafe {
                radio_aac_decode(
                    self.decoder,
                    self.packet.as_ptr(),
                    len as i32,
                    self.pcm.as_mut_ptr(),
                    self.pcm.len() as i32,
                    &mut rate,
                    &mut channels,
                )
            };
            if n == 0 {
                if self.eof {
                    return Ok(false);
                }
                continue;
            }
            if n < 0
                || n as usize > self.pcm.len()
                || !(1..=2).contains(&channels)
                || !(8000..=192000).contains(&rate)
                || !(n as u32).is_multiple_of(channels)
            {
                return Err(UNAVAILABLE);
            }
            self.channels = ChannelCount::new(channels as u16).unwrap();
            self.rate = SampleRate::new(rate).unwrap();
            self.pos = 0;
            self.end = n as usize;
            return Ok(true);
        }
        Err(UNAVAILABLE)
    }
}
impl<R: Read> Iterator for Aac<R> {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        if self.pos == self.end && !self.fill().ok()? {
            return None;
        }
        self.pos += 1;
        Some(self.pcm[self.pos - 1])
    }
}
impl<R: Read> Source for Aac<R> {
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
        None
    }
}

#[cfg(test)]
pub(super) fn optional() -> bool {
    !cfg!(target_os = "macos") && std::env::var_os("YARIXAMP_TEST_SYSTEM_CODECS").is_none()
}

#[test]
fn validate_adts() {
    let mut h = [255, 241, 80, 64, 25, 95, 252];
    assert_eq!(header(&h), Ok((0x1208, 202)));
    h[2] = 0x7c;
    assert!(header(&h).is_err());
    assert!(Aac::new(&[255, 241, 80, 64, 25, 95, 252][..]).is_err());
}
