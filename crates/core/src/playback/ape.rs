//! Seekable Monkey's Audio. Decode one frame at a time on the PCM producer.
use super::Result;
use oxideav_ape::{ApeDemuxer, FrameworkDecoder, StreamHeader};
use oxideav_core::{Decoder, Demuxer, Frame};
use rodio::{ChannelCount, SampleRate, Source, source::SeekError};
use std::{fs::File, time::Duration};

pub(super) struct Ape {
    input: ApeDemuxer,
    decoder: FrameworkDecoder,
    pcm: Vec<u8>,
    offset: usize,
    skip: usize,
    done: bool,
}

impl Ape {
    pub(super) fn open(file: File) -> Result<Self> {
        let input = ApeDemuxer::open(Box::new(file))?;
        let info = input.info();
        const FLOATING_POINT: u16 = 1 << 12;
        // Bound the decoder's per-channel scratch space on both decks.
        if info.sample_rate > 768000
            || info.format_flags.has(FLOATING_POINT)
            || u64::from(info.blocks_per_frame) * u64::from(info.channels) > 4_194_304
        {
            return Err("Unsupported APE sample format or frame size".into());
        }
        let decoder = FrameworkDecoder::for_frames(StreamHeader::from_info(info));
        Ok(Self {
            input,
            decoder,
            pcm: Vec::new(),
            offset: 0,
            skip: 0,
            done: false,
        })
    }

    fn refill(&mut self) -> Result<()> {
        self.done = true;
        self.decoder.send_packet(&self.input.next_packet()?)?;
        let Frame::Audio(mut frame) = self.decoder.receive_frame()? else {
            return Err("Expected an APE audio frame".into());
        };
        self.pcm = frame.data.pop().ok_or("Missing APE samples")?;
        self.offset = std::mem::take(&mut self.skip);
        self.done = false;
        Ok(())
    }
}

impl Iterator for Ape {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        if self.offset >= self.pcm.len() {
            if self.done {
                return None;
            }
            self.refill().ok()?;
        }
        let n = self.input.info().bytes_per_sample() as usize;
        let bytes = self.pcm.get(self.offset..self.offset + n)?;
        self.offset += n;
        let mut word = [0; 4];
        word[4 - n..].copy_from_slice(bytes);
        if n == 1 {
            word[3] ^= 128;
        }
        Some(i32::from_le_bytes(word) as f32 / 2147483648.)
    }
}

impl Source for Ape {
    fn channels(&self) -> ChannelCount {
        ChannelCount::new(self.input.info().channels).unwrap()
    }
    fn sample_rate(&self) -> SampleRate {
        SampleRate::new(self.input.info().sample_rate).unwrap()
    }
    fn current_span_len(&self) -> Option<usize> {
        None
    }
    fn total_duration(&self) -> Option<Duration> {
        // Round up so clipping the final CUE track retains its last sample.
        let rate = u64::from(self.input.info().sample_rate);
        let samples = self.input.info().total_blocks();
        Some(Duration::new(
            samples / rate,
            ((samples % rate) * 1_000_000_000).div_ceil(rate) as u32,
        ))
    }
    fn try_seek(&mut self, pos: Duration) -> std::result::Result<(), SeekError> {
        let sample = pos.as_nanos() * u128::from(self.sample_rate().get()) / 1_000_000_000;
        self.pcm.clear();
        self.done = sample >= u128::from(self.input.info().total_blocks());
        if !self.done {
            let seek_error = |e| SeekError::Other(std::sync::Arc::new(e));
            self.decoder.reset().map_err(seek_error)?;
            let first = self.input.seek_to(0, sample as i64).map_err(seek_error)?;
            self.skip = (sample as i64 - first) as usize * self.input.info().block_align() as usize;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn compare(path: &Path, expected: &[f32]) {
        let mut ape = Ape::open(File::open(path).unwrap()).unwrap();
        let channels = ape.channels().get() as usize;
        let rate = ape.sample_rate().get() as usize;
        for ms in [0, 7000, 100, 400, 30000, 0] {
            ape.try_seek(Duration::from_millis(ms)).unwrap();
            let start = ms as usize * rate / 1000 * channels;
            let mut count = 0;
            for sample in ape.by_ref() {
                assert_eq!(
                    sample,
                    expected[start + count],
                    "{path:?} at {}",
                    start + count
                );
                count += 1;
            }
            assert_eq!(
                count,
                expected.len().saturating_sub(start),
                "{path:?} at {ms} ms"
            );
        }
    }

    #[test]
    fn lossless_and_seek() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/fixtures");
        let reference = crate::audio::decode(File::open(root.join("tone.flac")).unwrap()).unwrap();
        compare(&root.join("tone.ape"), &reference.collect::<Vec<_>>());
    }

    #[test]
    fn damaged_frame_is_not_played() {
        use std::io::Write;
        let mut data = include_bytes!("../../../../scripts/fixtures/tone.ape").to_vec();
        let offset = oxideav_ape::FileInfo::parse(&data)
            .unwrap()
            .audio_data_offset;
        data[offset] ^= 1;
        let mut file = tempfile::tempfile().unwrap();
        file.write_all(&data).unwrap();
        let mut source = Ape::open(file).unwrap();
        assert_eq!(source.next(), None);
        assert_eq!(source.next(), None);
    }

    #[test]
    fn external_pcm() {
        let Some(dir) = std::env::var_os("YARIXAMP_APE_TEST_DIR") else {
            return;
        };
        let path = Path::new(&dir).join("sh3.ape");
        let raw = std::fs::read(path.with_extension("ape.raw")).unwrap();
        let samples: Vec<_> = raw
            .as_chunks::<4>()
            .0
            .iter()
            .map(|b| f32::from_le_bytes(*b))
            .collect();
        assert!(!samples.is_empty());
        compare(&path, &samples);
        for name in [
            "sine-24bit-mono-mac1326-c5000.ape",
            "sine-24bit-mac1326-c5000.ape",
        ] {
            let ape = Ape::open(File::open(Path::new(&dir).join(name)).unwrap()).unwrap();
            let info = ape.input.info();
            let len = info.total_blocks() as usize * info.channels as usize;
            // OxideAV checks the stored PCM CRC before delivering each frame.
            assert_eq!(ape.count(), len);
        }
    }
}
