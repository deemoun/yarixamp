//! File decoding runs on the producer thread, independently of the device callback.
use rodio::{Decoder, Source};
use std::{fs::File, io::BufReader, time::Duration};

pub type FileDecoder = Decoder<BufReader<File>>;

pub fn decode(file: File) -> Result<FileDecoder, rodio::decoder::DecoderError> {
    Decoder::try_from(file)
}

pub struct Deck {
    decoder: FileDecoder,
    remaining: u64,
}

impl Deck {
    pub fn open(file: File, start: u64, frames: u64) -> Option<Self> {
        let mut decoder = decode(file).ok()?;
        if decoder.channels().get() > 2 || frames == 0 {
            return None;
        }
        let rate = u64::from(decoder.sample_rate().get());
        if start != 0 {
            let position = Duration::new(
                start / rate,
                ((start % rate) * 1_000_000_000).div_ceil(rate) as u32,
            );
            decoder.try_seek(position).ok()?;
        }
        Some(Self {
            decoder,
            remaining: frames,
        })
    }

    pub fn rate(&self) -> u32 {
        self.decoder.sample_rate().get()
    }
    pub fn channels(&self) -> u16 {
        self.decoder.channels().get()
    }

    pub fn render(&mut self, left: &mut [f32], mut right: Option<&mut [f32]>) -> usize {
        if (self.channels() == 2) != right.is_some() {
            return 0;
        }
        let limit = left
            .len()
            .min(right.as_ref().map_or(usize::MAX, |v| v.len()))
            .min(self.remaining as usize);
        let mut n = 0;
        while n < limit {
            let Some(l) = self.decoder.next() else { break };
            if let Some(r) = right.as_mut() {
                let Some(sample) = self.decoder.next() else {
                    break;
                };
                r[n] = if sample.is_finite() { sample } else { 0.0 };
            }
            left[n] = if l.is_finite() { l } else { 0.0 };
            n += 1;
        }
        self.remaining -= n as u64;
        n
    }
}

#[cfg(unix)]
#[unsafe(no_mangle)]
/// # Safety
/// The caller must keep the file descriptor open during this call.
pub unsafe extern "C" fn yarixamp_deck_open(
    fd: i32,
    start: u64,
    frames: u64,
    rate: u32,
    channels: u32,
) -> *mut Deck {
    use std::os::fd::BorrowedFd;
    if fd < 0 {
        return std::ptr::null_mut();
    }
    std::panic::catch_unwind(|| {
        let file = unsafe { BorrowedFd::borrow_raw(fd) }
            .try_clone_to_owned()
            .ok()?;
        let deck = Deck::open(file.into(), start, frames)?;
        if deck.rate() != rate || u32::from(deck.channels()) != channels {
            return None;
        }
        Some(Box::into_raw(Box::new(deck)))
    })
    .ok()
    .flatten()
    .unwrap_or_default()
}

/// # Safety
/// The deck is exclusively owned by the worker. Output planes are disjoint and writable for count frames.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn yarixamp_deck_read(
    deck: *mut Deck,
    left: *mut f32,
    right: *mut f32,
    count: u32,
) -> u32 {
    if deck.is_null() || left.is_null() || left == right || count > 65536 {
        return 0;
    }
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| unsafe {
        let left = std::slice::from_raw_parts_mut(left, count as usize);
        let right =
            (!right.is_null()).then(|| std::slice::from_raw_parts_mut(right, count as usize));
        (*deck).render(left, right) as u32
    }))
    .unwrap_or(0)
}

/// # Safety
/// Close once after all reads have finished.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn yarixamp_deck_close(deck: *mut Deck) {
    if !deck.is_null() {
        unsafe { drop(Box::from_raw(deck)) }
    }
}

pub mod analyzer;
#[cfg(target_os = "macos")]
mod device;
pub mod dsp;
pub mod graph;
pub mod mixer;
#[cfg(target_os = "macos")]
pub(crate) mod native;
mod pitch;
pub mod presets;
pub mod resample;
pub mod stream;

#[cfg(target_os = "macos")]
pub(crate) mod midi;

#[cfg(all(target_os = "macos", feature = "local-playback"))]
pub mod disk;
