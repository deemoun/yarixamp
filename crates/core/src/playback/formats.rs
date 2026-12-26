//! Local audio sources. Keep decoding on the feed producer.
use super::Result;
use ausnd::{AuReader, Sample};
use opus_pure::OpusMSDecoder;
use rodio::{ChannelCount, SampleRate, Source, source::SeekError};
use std::{
    fs::File,
    io::{BufReader, Read, Seek, SeekFrom},
    time::Duration,
};
use symphonia::core::{
    formats::{FormatOptions, FormatReader, SeekMode, SeekTo},
    io::MediaSourceStream,
    probe::Hint,
};

pub(super) fn decode(
    file: File,
    ext: &str,
    cancelled: &super::AtomicBool,
) -> Result<Box<dyn Source + Send>> {
    match ext {
        #[cfg(feature = "ape")]
        "ape" => Ok(Box::new(super::ape::Ape::open(file)?)),
        "aiff" | "aif" => Ok(Box::new(super::aiff::decode(file)?)),
        "au" | "snd" => Ok(Box::new(Au::open(file)?)),
        "mid" | "midi" | "kar" | "rmi" => {
            let mut pcm = tempfile::tempfile()?;
            crate::audio::midi::render(file, pcm.try_clone()?, cancelled)?;
            pcm.rewind()?;
            Ok(Box::new(crate::audio::decode(pcm)?))
        }
        #[cfg(all(target_os = "android", feature = "radio"))]
        "aac" | "adts" | "m4a" | "mp4" | "m4b" | "3gp" => {
            if !matches!(ext, "aac" | "adts")
                && let Ok(source) = crate::audio::decode(file.try_clone()?)
            {
                return Ok(Box::new(source));
            }
            Ok(Box::new(super::android_aac::Aac::open(file)?))
        }
        "opus" => Ok(Box::new(Opus::open(file)?)),
        "ogg" | "oga" if is_opus(&file)? => Ok(Box::new(Opus::open(file)?)),
        _ => Ok(Box::new(crate::audio::decode(file)?)),
    }
}

fn is_opus(mut file: &File) -> Result<bool> {
    let mut header = [0; 27];
    file.read_exact(&mut header)?;
    let mut magic = [0; 8];
    file.seek(SeekFrom::Current(header[26] as i64))?;
    file.read_exact(&mut magic)?;
    file.rewind()?;
    Ok(&header[..4] == b"OggS" && &magic == b"OpusHead")
}

struct Au {
    reader: AuReader<BufReader<File>>,
    channels: ChannelCount,
    rate: SampleRate,
    frames: u64,
}
impl Au {
    fn open(file: File) -> Result<Self> {
        let size = file.metadata()?.len();
        let reader =
            AuReader::new(BufReader::new(file)).map_err(|e| format!("AU header: {e:?}"))?;
        let info = reader.info();
        if !(1..=32).contains(&info.channels) || !(1..=768000).contains(&info.sample_rate) {
            return Err("Invalid AU audio format".into());
        }
        if info
            .sample_byte_len
            .is_some_and(|bytes| 24 + info.description_byte_len as u64 + bytes as u64 > size)
        {
            return Err("Truncated AU audio".into());
        }
        let channels = ChannelCount::new(info.channels as u16).unwrap();
        let rate = SampleRate::new(info.sample_rate).unwrap();
        let samples = reader
            .resolved_sample_len()
            .map_err(|e| format!("AU length: {e:?}"))?;
        if samples == 0 || !samples.is_multiple_of(info.channels as u64) {
            return Err("Incomplete AU frames".into());
        }
        Ok(Self {
            frames: samples / info.channels as u64,
            channels,
            rate,
            reader,
        })
    }
}
impl Iterator for Au {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        let value = match self.reader.read_sample().ok()?? {
            Sample::I8(n) => n as f32 / 128.,
            Sample::I16(n) => n as f32 / 32768.,
            Sample::I24(n) => n as f32 / 8388608.,
            Sample::I32(n) => n as f32 / 2147483648.,
            Sample::F32(n) => n,
            Sample::F64(n) => n as f32,
        };
        Some(if value.is_finite() { value } else { 0. })
    }
}
impl Source for Au {
    fn channels(&self) -> ChannelCount {
        self.channels
    }
    fn sample_rate(&self) -> SampleRate {
        self.rate
    }
    fn current_span_len(&self) -> Option<usize> {
        None
    }
    fn total_duration(&self) -> Option<Duration> {
        Some(Duration::from_secs_f64(
            self.frames as f64 / self.rate.get() as f64,
        ))
    }
    fn try_seek(&mut self, pos: Duration) -> std::result::Result<(), SeekError> {
        let frame = (pos.as_secs_f64() * self.rate.get() as f64).round() as u64;
        self.reader
            .seek(frame.min(self.frames) * self.channels.get() as u64)
            .map_err(|e| {
                SeekError::Other(std::sync::Arc::new(std::io::Error::other(format!("{e:?}"))))
            })
    }
}

struct Opus {
    stream: Box<dyn FormatReader>,
    id: u32,
    decoder: OpusMSDecoder,
    channels: ChannelCount,
    gain: f32,
    start: u64,
    end: u64,
    position: u64,
    pcm: Vec<f32>,
    ready: std::ops::Range<usize>,
}

impl Opus {
    fn open(file: File) -> Result<Self> {
        let media = MediaSourceStream::new(Box::new(file), Default::default());
        let options = FormatOptions {
            enable_gapless: true,
            ..Default::default()
        };
        let stream = symphonia::default::get_probe()
            .format(&Hint::new(), media, &options, &Default::default())?
            .format;
        let track = stream.default_track().ok_or("Missing Opus track")?;
        let params = &track.codec_params;
        let header = params.extra_data.as_deref().ok_or("Missing OpusHead")?;
        if header.len() < 19 || !header.starts_with(b"OpusHead") || !(1..=8).contains(&header[9]) {
            return Err("Invalid Ogg Opus header".into());
        }
        let channels = header[9] as usize;
        if header[18] > 1 || (header[18] == 0 && channels > 2) {
            return Err("Unsupported Opus mapping family".into());
        }
        let decoder = OpusMSDecoder::new(48000, channels, header[18])?;
        let layout = decoder.layout();
        if header[18] == 1
            && (header.get(19..21)
                != Some(&[layout.nb_streams as u8, layout.nb_coupled_streams as u8][..])
                || header.get(21..21 + channels) != Some(layout.mapping.as_slice()))
        {
            return Err("Unsupported Opus channel map".into());
        }
        let start = params
            .start_ts
            .checked_add(u16::from_le_bytes(header[10..12].try_into()?) as u64)
            .ok_or("Invalid Opus pre-skip")?;
        let end = params
            .start_ts
            .checked_add(params.n_frames.ok_or("Missing Opus duration")?)
            .filter(|v| *v > start && *v - start < 48000 * super::playlist::MAX_SECONDS as u64)
            .ok_or("Invalid Opus duration")?;
        let gain = 10f32.powf(i16::from_le_bytes(header[16..18].try_into()?) as f32 / 5120.);
        let id = track.id;
        let mut source = Self {
            stream,
            id,
            decoder,
            channels: ChannelCount::new(channels as u16).unwrap(),
            gain,
            start,
            end,
            position: start,
            pcm: vec![0.; 5760 * channels],
            ready: 0..0,
        };
        source.fill()?;
        Ok(source)
    }
    fn fill(&mut self) -> Result<()> {
        while self.ready.is_empty() {
            let packet = self.stream.next_packet()?;
            if packet.track_id() != self.id {
                continue;
            }
            let n = self.decoder.decode(&packet.data, 5760, &mut self.pcm)? as u64;
            let input = self.decoder.layout().nb_channels;
            // Opus mapping family 1 uses Vorbis order. Match the PCM order of WAV and FLAC.
            if input > 2 && input != 4 {
                for frame in self.pcm[..n as usize * input].chunks_exact_mut(input) {
                    frame.swap(1, 2);
                    if input >= 6 {
                        frame[3..].rotate_right(1); // LFE follows the center.
                        frame[4..].rotate_right(input - 6); // Rear channels precede sides.
                    }
                }
            }
            let channels = self.channels.get() as usize;
            let first = self.position.saturating_sub(packet.ts).min(n);
            let last = self.end.saturating_sub(packet.ts).min(n);
            self.ready = first as usize * channels..last as usize * channels;
            self.position = self.position.max(packet.ts.saturating_add(n));
        }
        Ok(())
    }
}
impl Iterator for Opus {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        if self.ready.is_empty() {
            if self.position >= self.end {
                return None;
            }
            self.fill().ok()?;
        }
        Some(self.pcm[self.ready.next()?] * self.gain)
    }
}
impl Source for Opus {
    fn channels(&self) -> ChannelCount {
        self.channels
    }
    fn sample_rate(&self) -> SampleRate {
        SampleRate::new(48000).unwrap()
    }
    fn current_span_len(&self) -> Option<usize> {
        None
    }
    fn total_duration(&self) -> Option<Duration> {
        Some(Duration::from_secs_f64(
            (self.end - self.start) as f64 / 48000.,
        ))
    }
    fn try_seek(&mut self, pos: Duration) -> std::result::Result<(), SeekError> {
        let target = self
            .start
            .saturating_add((pos.as_secs_f64() * 48000.).round() as u64)
            .min(self.end);
        // Decode 80 ms of pre-roll to restore the Opus prediction state.
        self.stream
            .seek(
                SeekMode::Accurate,
                SeekTo::TimeStamp {
                    ts: target.saturating_sub(3840),
                    track_id: self.id,
                },
            )
            .map_err(|e| {
                SeekError::Other(std::sync::Arc::new(std::io::Error::other(format!("{e:?}"))))
            })?;
        self.decoder
            .reset_state()
            .map_err(|e| SeekError::Other(std::sync::Arc::new(e)))?;
        self.ready = 0..0;
        self.position = target;
        Ok(())
    }
}

// Rodio's TakeDuration rounds the time of each sample down to whole nanoseconds.
// Count interleaved frames instead so adjacent CUE tracks meet on a channel boundary.
pub(super) struct Clip<S> {
    source: S,
    offset: Duration,
    length: Duration,
    samples: u64,
    remaining: u64,
}

pub(super) fn clip<S: Source>(source: S, start: Duration, length: Duration) -> Result<Clip<S>> {
    let rate = source.sample_rate().get() as u128;
    let frame = |t: Duration| t.as_nanos() * rate / 1_000_000_000;
    let samples =
        u64::try_from((frame(start + length) - frame(start)) * source.channels().get() as u128)?;
    Ok(Clip {
        source,
        offset: Duration::ZERO,
        length,
        samples,
        remaining: samples,
    })
}

pub(super) fn file_segment(
    mut source: Box<dyn Source + Send>,
    start: Duration,
    end: Option<Duration>,
) -> Result<Box<dyn Source + Send>> {
    let total = source.total_duration();
    let Some(end) = end.or(total) else {
        return Ok(Box::new(source.skip_duration(start)));
    };
    let length = total
        .unwrap_or(end)
        .min(end)
        .checked_sub(start)
        .filter(|d| !d.is_zero())
        .ok_or("Invalid track boundaries")?;
    // Seek directly into long albums instead of decoding every earlier track.
    if !start.is_zero() {
        source.try_seek(start)?;
    }
    let mut range = clip(source, start, length)?;
    range.offset = start;
    Ok(Box::new(range))
}
impl<S: Source> Iterator for Clip<S> {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        self.remaining = self.remaining.checked_sub(1)?;
        self.source.next()
    }
}
impl<S: Source> Source for Clip<S> {
    fn channels(&self) -> ChannelCount {
        self.source.channels()
    }
    fn sample_rate(&self) -> SampleRate {
        self.source.sample_rate()
    }
    fn current_span_len(&self) -> Option<usize> {
        if self.remaining == 0 {
            return None;
        }
        Some(
            self.source
                .current_span_len()
                .unwrap_or(usize::MAX)
                .min(self.remaining as usize),
        )
    }
    fn total_duration(&self) -> Option<Duration> {
        Some(
            self.source
                .total_duration()
                .unwrap_or(self.length)
                .min(self.length),
        )
    }
    fn try_seek(&mut self, pos: Duration) -> std::result::Result<(), SeekError> {
        let pos = pos.min(self.length);
        self.source.try_seek(self.offset + pos)?;
        let frames = pos.as_nanos() * self.sample_rate().get() as u128 / 1_000_000_000;
        self.remaining = self.samples.saturating_sub(
            (frames * self.channels().get() as u128).min(self.samples as u128) as u64,
        );
        Ok(())
    }
}

#[cfg(target_os = "macos")]
pub(super) fn trim(
    track: &super::Track,
    mut source: Box<dyn Source + Send>,
    db: f64,
    cancelled: &super::AtomicBool,
) -> Result<Box<dyn Source + Send>> {
    let rate = source.sample_rate().get() as f64;
    let (head, tail) =
        crate::audio::native::edges(&mut source, db, 10., cancelled).unwrap_or_default();
    super::check_load(cancelled)?;
    if source.try_seek(Duration::ZERO).is_err() {
        source = track.decode_until_cancelled(cancelled)?
    }
    if head + tail == 0 {
        return Ok(source);
    }
    let mut range = track.clone();
    range.start = head as f64 / rate;
    range.end = source
        .total_duration()
        .map(|d| d.as_secs_f64() - tail as f64 / rate);
    range.segment(source)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::playback::Track;
    fn track(name: &str) -> Track {
        Track {
            path: std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../scripts/fixtures")
                .join(name),
            start: 0.,
            end: None,
            title: String::new(),
            artist: String::new(),
        }
    }
    #[test]
    fn system_aac() {
        let dir = tempfile::tempdir().unwrap();
        let mut renamed = track("tone.aac");
        let path = dir.path().join("wrong.mp3");
        std::fs::copy(&renamed.path, &path).unwrap();
        renamed.path = path;
        assert!(renamed.decode().is_err());
        for file in ["test-he.aac", "test-he.m4a", "lyrics-m4a.m4a", "tone.aac"] {
            let decoded = track(file).decode();
            if cfg!(target_os = "macos")
                || std::env::var("YARIXAMP_REQUIRE_LOCAL_AAC").as_deref() == Ok("true")
                || std::env::var_os("YARIXAMP_TEST_SYSTEM_CODECS").is_some() && file == "tone.aac"
                || decoded.is_ok()
            {
                let mut source = decoded.unwrap_or_else(|e| panic!("{file}: {e}"));
                let mut samples = 0;
                let audible = source.by_ref().take(48000).any(|x| {
                    samples += 1;
                    x.abs() > 0.001
                });
                assert!(audible, "{file}: no signal in {samples} samples");
            }
        }
    }
    #[test]
    fn surround_opus() {
        let (file, rate, seconds) = ("surround.opus", 48000, 1.);
        {
            let t = track(file);
            let mut s = super::super::Effects::new(t.decode().unwrap(), Default::default())
                .unwrap()
                .output(2);
            let samples = s.by_ref().collect::<Vec<_>>();
            assert_eq!(s.sample_rate().get(), rate);
            assert_eq!(s.channels().get(), 2);
            assert!((samples.len() as f64 / (rate as f64 * 2.) - seconds).abs() < 0.2);
            for ch in 0..2 {
                assert!(
                    samples.iter().skip(ch).step_by(2).any(|v| v.abs() > 0.001),
                    "{file} channel {ch}"
                );
            }
            s.try_seek(Duration::from_millis(500)).unwrap();
            let rest = s.count();
            assert!(
                ((samples.len() as f64 - rest as f64) / rate as f64 - 1.).abs() < 0.16,
                "{file}: {rest}"
            );
        }
    }
    #[cfg(target_os = "macos")]
    #[test]
    fn trim_edges_and_seek() {
        let dir = tempfile::tempdir().unwrap();
        let mut t = track("test.wav");
        t.path = dir.path().join("sample.wav");
        let mut w = hound::WavWriter::create(
            &t.path,
            hound::WavSpec {
                channels: 2,
                sample_rate: 44100,
                bits_per_sample: 16,
                sample_format: hound::SampleFormat::Int,
            },
        )
        .unwrap();
        for i in 0..154350 {
            w.write_sample(0i16).unwrap();
            w.write_sample(if (44100..132300).contains(&i) {
                10000i16
            } else {
                0
            })
            .unwrap();
        }
        w.finalize().unwrap();
        let mut native = t.decode().unwrap();
        assert_eq!(
            crate::audio::native::edges(
                &mut *native,
                -40.,
                10.,
                &std::sync::atomic::AtomicBool::new(false)
            ),
            Some((44100, 22050))
        );
        let mut s = trim(
            &t,
            t.decode().unwrap(),
            -40.,
            &std::sync::atomic::AtomicBool::new(false),
        )
        .unwrap();
        assert_eq!(s.total_duration(), Some(Duration::from_secs(2)));
        assert_eq!(s.next(), Some(0.));
        assert!(s.next().unwrap() > 0.2);
        s.try_seek(Duration::from_millis(500)).unwrap();
        assert_eq!(s.count(), 132300);
    }
}
