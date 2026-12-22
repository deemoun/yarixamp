//! Stateful packet decoder for ICY and clear HLS audio, owned by the network producer.
use symphonia::core::{
    audio::{Channels, SampleBuffer},
    codecs::{CODEC_TYPE_AAC, CODEC_TYPE_MP3, CODEC_TYPE_VORBIS, CodecParameters, Decoder},
    formats::Packet,
};

pub struct Stream {
    decoder: Box<dyn Decoder>,
    aac: bool,
    rate: u32,
    channels: usize,
}
#[unsafe(no_mangle)]
pub extern "C" fn yarixamp_stream_new(aac: bool, rate: u32, channels: u32) -> *mut Stream {
    if !(8000..=96000).contains(&rate) || !(1..=2).contains(&channels) {
        return std::ptr::null_mut();
    }
    let mut params = CodecParameters::new();
    params
        .for_codec(if aac { CODEC_TYPE_AAC } else { CODEC_TYPE_MP3 })
        .with_sample_rate(rate)
        .with_channels(if channels == 1 {
            Channels::FRONT_LEFT
        } else {
            Channels::FRONT_LEFT | Channels::FRONT_RIGHT
        });
    make_decoder(params, aac, rate, channels)
}

fn make_decoder(params: CodecParameters, aac: bool, rate: u32, channels: u32) -> *mut Stream {
    let Ok(Ok(decoder)) = std::panic::catch_unwind(|| {
        symphonia::default::get_codecs().make(&params, &Default::default())
    }) else {
        return std::ptr::null_mut();
    };
    Box::into_raw(Box::new(Stream {
        decoder,
        aac,
        rate,
        channels: channels as usize,
    }))
}

// Xiph lacing gives the first two header lengths. Symphonia needs identification and setup only.
fn vorbis_headers(mut cookie: &[u8]) -> Option<Box<[u8]>> {
    if cookie.split_off_first().copied() != Some(2) {
        return None;
    }
    let mut sizes = [0usize; 2];
    for size in &mut sizes {
        loop {
            let byte = *cookie.split_off_first()?;
            *size += byte as usize;
            if byte != 255 {
                break;
            }
        }
    }
    let id = cookie.split_off(..sizes[0])?;
    let comment = cookie.split_off(..sizes[1])?;
    if id.len() != 30
        || !id.starts_with(b"\x01vorbis")
        || !comment.starts_with(b"\x03vorbis")
        || !cookie.starts_with(b"\x05vorbis")
    {
        return None;
    }
    Some([id, cookie].concat().into_boxed_slice())
}

/// # Safety
/// Provide a readable codec cookie for this call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn yarixamp_vorbis_stream(
    data: *const u8,
    len: usize,
    rate: u32,
    channels: u32,
) -> *mut Stream {
    if data.is_null() || len > 1 << 20 || !(1..=2).contains(&channels) {
        return std::ptr::null_mut();
    }
    let Some(headers) = vorbis_headers(unsafe { std::slice::from_raw_parts(data, len) }) else {
        return std::ptr::null_mut();
    };
    if headers[11] as u32 != channels || headers[12..16] != rate.to_le_bytes() {
        return std::ptr::null_mut();
    }
    let mut params = CodecParameters::new();
    params.for_codec(CODEC_TYPE_VORBIS).with_extra_data(headers);
    make_decoder(params, false, rate, channels)
}

impl Stream {
    fn decode(&mut self, mut data: &[u8]) -> Option<SampleBuffer<f32>> {
        // Some packetizers retain the ADTS header. Only strip a complete matching frame.
        if self.aac && data.len() >= 7 && data[0] == 0xff && data[1] & 0xf6 == 0xf0 {
            let size = (usize::from(data[3] & 3) << 11)
                | (usize::from(data[4]) << 3)
                | usize::from(data[5] >> 5);
            if size == data.len() {
                data = data.get(if data[1] & 1 == 0 { 9.. } else { 7.. })?
            }
        }
        let decoded = self
            .decoder
            .decode(&Packet::new_from_slice(0, 0, 0, data))
            .ok()?;
        let spec = *decoded.spec();
        if spec.rate != self.rate
            || spec.channels.count() != self.channels
            || decoded.frames() > 4096
        {
            return None;
        }
        let mut samples = SampleBuffer::new(decoded.frames() as u64, spec);
        samples.copy_planar_ref(decoded);
        Some(samples)
    }
}
/// # Safety
/// Provide one complete packet and exclusive writable planes of capacity frames.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn yarixamp_stream_packet(
    stream: &mut Stream,
    bytes: *const u8,
    len: usize,
    left: *mut f32,
    right: *mut f32,
    capacity: u32,
) -> i32 {
    if bytes.is_null()
        || len == 0
        || len > 65536
        || left.is_null()
        || (stream.channels == 2 && (right.is_null() || left == right))
    {
        return -1;
    }
    let bytes = unsafe { std::slice::from_raw_parts(bytes, len) };
    let Ok(Some(samples)) =
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| stream.decode(bytes)))
    else {
        return -1;
    };
    let frames = samples.len() / stream.channels;
    if frames > capacity as usize {
        return -1;
    }
    for (i, ptr) in [left, right].into_iter().take(stream.channels).enumerate() {
        let dst = unsafe { std::slice::from_raw_parts_mut(ptr, frames) };
        dst.copy_from_slice(&samples.samples()[i * frames..(i + 1) * frames]);
    }
    frames as i32
}
/// # Safety
/// Release once after all packets are processed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn yarixamp_stream_free(stream: *mut Stream) {
    if !stream.is_null() {
        unsafe { drop(Box::from_raw(stream)) }
    }
}

// The main thread publishes stereo frames. The HAL thread only reads or emits silence.
use std::sync::{
    OnceLock,
    atomic::{
        AtomicBool, AtomicU64,
        Ordering::{AcqRel, Acquire, Relaxed, Release},
    },
};
pub struct Radio {
    capacity: usize,
    rate: u32,
    data: OnceLock<Vec<AtomicU64>>,
    head: AtomicU64,
    tail: AtomicU64,
    playing: AtomicBool,
}
impl Radio {
    pub(crate) fn play(&self) {
        self.playing.store(true, Release);
    }
    pub(crate) fn new(rate: u32, capacity: usize) -> Self {
        Self {
            capacity,
            rate,
            data: OnceLock::new(),
            head: 0.into(),
            tail: 0.into(),
            playing: false.into(),
        }
    }
    pub(crate) fn queued(&self) -> u64 {
        self.tail
            .load(Acquire)
            .saturating_sub(self.head.load(Acquire))
    }
    fn storage(&self) -> &[AtomicU64] {
        self.data
            .get_or_init(|| (0..self.capacity).map(|_| AtomicU64::new(0)).collect())
    }
    pub(crate) fn push(&self, left: &[f32], right: &[f32]) -> bool {
        let data = self.storage();
        let tail = self.tail.load(Relaxed);
        if self.queued() + left.len() as u64 > data.len() as u64 {
            return false;
        }
        for (i, (&l, &r)) in left.iter().zip(right).enumerate() {
            let pair = u64::from(l.to_bits()) | (u64::from(r.to_bits()) << 32);
            data[(tail as usize + i) % data.len()].store(pair, Relaxed);
        }
        self.tail.store(tail + left.len() as u64, Release);
        true
    }
    pub(crate) fn pull(&self, left: &mut [f32], right: &mut [f32]) -> bool {
        left.fill(0.);
        right.fill(0.);
        if !self.playing.load(Acquire) {
            return false;
        }
        let Some(data) = self.data.get() else {
            return false;
        };
        let head = self.head.load(Acquire);
        let n = (self.tail.load(Acquire).saturating_sub(head) as usize).min(left.len());
        if n == 0 {
            return false;
        }
        for i in 0..n {
            let pair = data[(head as usize + i) % data.len()].load(Relaxed);
            left[i] = f32::from_bits(pair as u32);
            right[i] = f32::from_bits((pair >> 32) as u32);
        }
        // A station change may have discarded this block while it was being read.
        if self
            .head
            .compare_exchange(head, head + n as u64, AcqRel, Relaxed)
            .is_err()
        {
            left.fill(0.);
            right.fill(0.);
            return false;
        }
        true
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn yarixamp_radio_new(rate: u32) -> *mut Radio {
    if !(8000..=384000).contains(&rate) {
        return std::ptr::null_mut();
    }
    Box::into_raw(Box::new(Radio::new(
        rate,
        (rate as usize * 60).min(8_388_608),
    )))
}
#[unsafe(no_mangle)]
pub extern "C" fn yarixamp_radio_prepare(r: &Radio) {
    r.storage();
}
#[unsafe(no_mangle)]
pub extern "C" fn yarixamp_radio_buffered(r: &Radio) -> f64 {
    r.queued() as f64 / r.rate as f64
}
#[unsafe(no_mangle)]
pub extern "C" fn yarixamp_radio_start(r: &Radio) -> bool {
    if r.queued() * 4 < 3 * u64::from(r.rate) {
        return false;
    }
    r.play();
    true
}
#[unsafe(no_mangle)]
pub extern "C" fn yarixamp_radio_reset(r: &Radio) {
    r.playing.store(false, Release);
    r.head.store(r.tail.load(Acquire), Release);
}
/// # Safety
/// One producer supplies two readable planes with n samples.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn yarixamp_radio_write(
    r: &Radio,
    l: *const f32,
    right: *const f32,
    n: u32,
) -> bool {
    if l.is_null() || right.is_null() || n > 4_194_304 {
        return false;
    }
    unsafe {
        r.push(
            std::slice::from_raw_parts(l, n as usize),
            std::slice::from_raw_parts(right, n as usize),
        )
    }
}
/// # Safety
/// One consumer owns disjoint writable planes with n samples.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn yarixamp_radio_read(
    r: &Radio,
    l: *mut f32,
    right: *mut f32,
    n: u32,
) -> bool {
    if l.is_null() || right.is_null() || l == right {
        return false;
    }
    unsafe {
        r.pull(
            std::slice::from_raw_parts_mut(l, n as usize),
            std::slice::from_raw_parts_mut(right, n as usize),
        )
    }
}
/// # Safety
/// Release once after the last render and write.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn yarixamp_radio_free(ptr: *mut Radio) {
    if !ptr.is_null() {
        unsafe { drop(Box::from_raw(ptr)) }
    }
}

#[test]
fn radio_preroll_and_underrun() {
    let r = unsafe { Box::from_raw(yarixamp_radio_new(8000)) };
    let (mut l, mut right) = ([1.; 4], [1.; 4]);
    assert!(r.push(&[0.25; 5999], &[-0.5; 5999]));
    assert!(!yarixamp_radio_start(&r));
    assert!(!r.pull(&mut l, &mut right));
    assert_eq!(l, [0.; 4]);
    r.push(&[0.25], &[-0.5]);
    assert!(yarixamp_radio_start(&r));
    assert!(r.pull(&mut l, &mut right));
    assert_eq!((l, right), ([0.25; 4], [-0.5; 4]));
    yarixamp_radio_reset(&r);
    assert_eq!(r.queued(), 0);
    assert!(!r.pull(&mut l, &mut right));
    assert_eq!(right, [0.; 4]);
    assert!(r.push(&[0.2; 6000], &[0.4; 6000]));
    assert!(yarixamp_radio_start(&r));
    let mut left = vec![1.; 6001];
    let mut right = vec![1.; 6001];
    assert!(r.pull(&mut left, &mut right));
    assert_eq!(
        (left[5999], right[5999], left[6000], right[6000]),
        (0.2, 0.4, 0., 0.)
    );
}
