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
pub mod analyzer;
pub mod dsp;
pub mod mixer;
#[cfg(all(target_os = "macos", feature = "local-playback"))]
pub(crate) mod native;
mod pitch;
pub mod presets;
#[cfg(any(
    test,
    all(
        feature = "radio",
        any(movie_codecs, target_os = "macos", target_os = "android")
    )
))]
pub(crate) mod stream;

#[cfg(all(target_os = "macos", feature = "local-playback"))]
pub mod disk;
pub(crate) mod midi;
