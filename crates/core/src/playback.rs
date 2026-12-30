use crate::playlist::{self, Entry, Format};
use percent_encoding::percent_decode_str;
use rodio::Source;
use std::{
    error::Error,
    fs::{self, File},
    path::{Path, PathBuf},
    time::Duration,
};
use url::Url;

pub use rodio::MixerDeviceSink;
mod output;
pub use output::{Output, OutputMode};
pub type PcmFormat = (rodio::ChannelCount, rodio::SampleRate);
use rodio::Player as Deck;

/// Publish the queue after append so the mixer sees the first track's channel count immediately.
pub fn start(
    bus: &rodio::mixer::Mixer,
    source: impl Source + Send + 'static,
    rate: f32,
    volume: f32,
) -> Deck {
    let (player, queue) = Deck::new();
    player.set_speed(rate);
    player.set_volume(volume);
    player.append(source);
    bus.add(queue);
    player
}
use rodio::{
    DeviceSinkBuilder,
    cpal::{
        self,
        traits::{DeviceTrait, HostTrait},
    },
};

pub fn outputs() -> Result<Vec<(String, String)>> {
    let mut devices = Vec::new();
    for device in cpal::default_host().output_devices()? {
        if let Ok(id) = device.id() {
            let name = device
                .description()
                .map(|d| d.name().to_owned())
                .unwrap_or_default();
            #[cfg(target_os = "linux")]
            let name = if id.1.starts_with("hw:") {
                format!("ALSA {} · {name}", id.1)
            } else {
                name
            };
            devices.push((id.to_string(), name));
        }
    }
    #[cfg(windows)]
    output::extra_devices(&mut devices);
    Ok(devices)
}

#[cfg(any(target_os = "linux", test))]
const LINUX_PERIOD_FRAMES: u32 = 512;

/// Keep interactive output responsive while retaining the selected device on fallback.
pub fn open_interactive_output(id: Option<&str>) -> Result<MixerDeviceSink> {
    let open = |size| -> Result<MixerDeviceSink> {
        let builder = match id {
            Some(id) => DeviceSinkBuilder::from_device(
                cpal::default_host()
                    .device_by_id(&id.parse()?)
                    .ok_or("output device unavailable")?,
            ),
            None => DeviceSinkBuilder::from_default_device(),
        }?;
        Ok(builder.with_buffer_size(size).open_stream()?)
    };
    // Ask ALSA for a short period and a matching two-period buffer on PipeWire.
    #[cfg(target_os = "linux")]
    if let Ok(output) = open(cpal::BufferSize::Fixed(LINUX_PERIOD_FRAMES)) {
        return Ok(output);
    }
    open(cpal::BufferSize::Default).or_else(|_| open_output(id))
}

pub fn open_output(id: Option<&str>) -> Result<MixerDeviceSink> {
    let Some(id) = id else {
        return Ok(DeviceSinkBuilder::open_default_sink()?);
    };
    let device = cpal::default_host()
        .device_by_id(&id.parse()?)
        .ok_or("output device unavailable")?;
    Ok(DeviceSinkBuilder::from_device(device)?.open_stream()?)
}

type Result<T> = std::result::Result<T, Box<dyn Error>>;

#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct Track {
    pub path: PathBuf,
    pub title: String,
    pub artist: String,
    pub start: f64,
    pub end: Option<f64>,
}

impl Track {
    fn embedded_title(&self) -> Option<(String, String)> {
        let file = File::open(&self.path).ok()?;
        Some(crate::metadata::read(file, false)?.title_artist())
    }

    pub fn display_name(&self) -> String {
        let (title, artist) = if self.title.is_empty() {
            self.embedded_title().unwrap_or_default()
        } else {
            (self.title.clone(), self.artist.clone())
        };
        if title.is_empty() {
            self.path.display().to_string()
        } else if artist.is_empty() {
            title
        } else {
            format!("{artist} - {title}")
        }
    }

    pub fn decode(&self) -> Result<Box<dyn Source + Send>> {
        self.decode_until_cancelled(&AtomicBool::new(false))
    }

    fn decode_until_cancelled(&self, cancelled: &AtomicBool) -> Result<Box<dyn Source + Send>> {
        check_load(cancelled)?;
        let file =
            File::open(&self.path).map_err(|error| format!("{}: {error}", self.path.display()))?;
        check_load(cancelled)?;
        let ext = self
            .path
            .extension()
            .unwrap_or_default()
            .to_string_lossy()
            .to_ascii_lowercase();
        #[cfg(all(movie_codecs, not(target_os = "macos")))]
        if matches!(ext.as_str(), "mp4" | "m4v" | "mov" | "mkv" | "avi" | "webm") {
            return self.movie_source(None);
        }
        let decoded = formats::decode(file, &ext, cancelled);
        if decoded.is_err() && matches!(ext.as_str(), "aac" | "m4a") {
            check_load(cancelled)?;
            #[cfg(target_os = "macos")]
            return self.segment(
                crate::audio::native::Native::open(&self.path)
                    .ok_or("Cannot open AAC with the system decoder")?,
            );
            #[cfg(all(movie_codecs, not(target_os = "macos")))]
            return self.segment(crate::video::reader::Audio::aac(&self.path)?);
            #[cfg(not(any(movie_codecs, target_os = "macos")))]
            return Err("No system AAC decoder is connected on this platform".into());
        }
        check_load(cancelled)?;
        self.segment(decoded?)
    }

    #[cfg(all(movie_codecs, not(target_os = "macos")))]
    pub fn movie_audio(&self, index: u32) -> Result<Box<dyn Source + Send>> {
        isolated::buffer(self.movie_source(Some(index))?, None)
    }

    #[cfg(all(movie_codecs, not(target_os = "macos")))]
    fn movie_source(&self, index: Option<u32>) -> Result<Box<dyn Source + Send>> {
        self.segment(crate::video::reader::Audio::open(&self.path, index)?)
    }

    fn open_audio(
        &self,
        cancelled: &AtomicBool,
        _cutoff: Option<f64>,
    ) -> Result<Box<dyn Source + Send>> {
        let source = self.decode_until_cancelled(cancelled)?;
        check_load(cancelled)?;
        #[cfg(all(movie_codecs, not(target_os = "macos")))]
        if self.path.extension().is_some_and(|ext| {
            ["mp4", "m4v", "mov", "mkv", "avi", "webm", "aac", "m4a"]
                .iter()
                .any(|s| ext.eq_ignore_ascii_case(s))
        }) {
            return isolated::buffer(source, None);
        }
        #[cfg(target_os = "macos")]
        let source = if let Some(db) = _cutoff
            && self.start == 0.
            && self.end.is_none()
        {
            formats::trim(self, source, db, cancelled)?
        } else {
            source
        };
        Ok(source)
    }

    fn segment(&self, decoder: impl Source + Send + 'static) -> Result<Box<dyn Source + Send>> {
        let start = Duration::try_from_secs_f64(self.start)?;
        let source = decoder.skip_duration(start);
        if let Some(end) = self.end {
            let length = Duration::try_from_secs_f64(end)?
                .checked_sub(start)
                .ok_or("invalid range")?;
            return Ok(Box::new(formats::clip(source, start, length)?));
        }
        Ok(Box::new(source))
    }
}

fn check_load(cancelled: &AtomicBool) -> Result<()> {
    if cancelled.load(Ordering::Relaxed) {
        return Err("Track load cancelled".into());
    }
    Ok(())
}

pub fn local_path(name: &str) -> Result<PathBuf> {
    if name.is_empty() {
        return Err("empty file name".into());
    }
    let path = if cfg!(windows) && name.as_bytes().get(1) == Some(&b':') {
        PathBuf::from(name)
    } else if let Ok(url) = Url::parse(name) {
        if url.scheme() != "file" || url.host().is_some() {
            return Err("only local files are supported".into());
        }
        url.to_file_path().map_err(|_| "invalid file URL")?
    } else {
        PathBuf::from(name)
    };
    if path.to_string_lossy().replace('\\', "/").starts_with("//") {
        return Err("network paths are disabled".into());
    }
    Ok(path)
}

pub fn media_range(entry: &Entry) -> Result<(&str, f64, Option<f64>)> {
    let mut name = entry.location.as_str();
    let (mut start, mut end) = (entry.start.unwrap_or(0.), entry.end);
    if let Some((file, range)) = name.rsplit_once("#t=") {
        let (from, to) = range.split_once(',').unwrap_or((range, ""));
        start = from.parse()?;
        end = if to.is_empty() {
            None
        } else {
            Some(to.parse()?)
        };
        name = file;
    }
    if !(0.0..playlist::MAX_SECONDS).contains(&start)
        || end.is_some_and(|v| !(start..playlist::MAX_SECONDS).contains(&v) || v == start)
    {
        return Err("invalid time range".into());
    }
    Ok((name, start, end))
}

fn resolve(base: &Path, entry: Entry, cue: bool) -> Result<Track> {
    let (name, start, end) = media_range(&entry)?;
    let mut path = base.join(local_path(name)?);
    if !path.exists() && name.contains('%') {
        path = base.join(local_path(&percent_decode_str(name).decode_utf8()?)?);
    }
    if cue
        && !path.exists()
        && let Some(file) = ["flac", "wav", "mp3", "ogg"]
            .iter()
            .map(|ext| path.with_extension(ext))
            .find(|p| p.is_file())
    {
        path = file
    }
    Ok(Track {
        path,
        start,
        end,
        title: entry.title,
        artist: entry.artist,
    })
}

pub fn add(tracks: &mut Vec<Track>, name: String) -> Result<()> {
    visit(&name, |track, _| tracks.push(track))
}

pub fn song_number(name: &str) -> Result<Option<std::num::NonZeroU16>> {
    // A literal # in a filesystem path is part of the filename.
    if name.starts_with("file:")
        && let Some((_, fragment)) = name.split_once('#')
        && let Some(n) = fragment.strip_prefix("track=")
    {
        return Ok(Some(n.parse()?));
    }
    Ok(None)
}

pub fn visit(name: &str, mut push: impl FnMut(Track, Option<std::num::NonZeroU16>)) -> Result<()> {
    let path = local_path(name)?;
    if let Some(format) = path
        .extension()
        .and_then(|e| e.to_str())
        .and_then(Format::from_extension)
    {
        let list = playlist::parse(&fs::read(&path)?, format);
        if list.entries.is_empty() {
            return Err(format!("empty or invalid playlist {name}").into());
        }
        for entry in list.entries {
            let song = song_number(&entry.location)?;
            push(
                resolve(
                    path.parent().unwrap_or(Path::new("")),
                    entry,
                    format == Format::Cue,
                )?,
                song,
            );
        }
    } else {
        push(
            Track {
                path,
                title: String::new(),
                artist: String::new(),
                start: 0.,
                end: None,
            },
            song_number(name)?,
        )
    }
    Ok(())
}

use crate::audio::dsp::{Controls, Processor};
use std::sync::{
    Arc,
    atomic::{AtomicBool, AtomicU64, Ordering},
};

/// Adapt interleaved Rodio samples to the same channel state as the macOS render unit.
pub struct Effects {
    direct: bool,
    source: Box<dyn Source + Send>,
    processor: Processor,
    controls: Arc<Controls>,
    offset: usize,
    plugin_delay: usize,
    draining: Option<usize>,
    frames: u64,
    clock: Arc<SourceClock>,
    left: f32,
    peak: f32,
    ending_frames: u32,
    envelope: Option<Envelope>,
    scope: Option<Arc<Scope>>,
    cancelled: Option<Arc<AtomicBool>>,
}

#[derive(Default)]
struct SourceClock {
    buffering: AtomicBool,
    retired: AtomicBool,
    ending: AtomicBool,
    silent: AtomicBool,
    position: AtomicU64,
    tail_frames: AtomicU64,
    external: std::sync::OnceLock<Arc<external::External>>,
}

/// Frame counts keep both channels at identical gain, independent of UI ticks.
struct Envelope {
    start: u64,
    end: u64,
    tail: u64,
    gain: f32,
}

impl Envelope {
    fn advance(&mut self, frame: u64) {
        self.gain = if self.tail > 0 && frame >= self.end - self.tail {
            fade(
                self.end.saturating_sub(frame + 1) as f64 / self.tail as f64,
                0.,
                1.,
            )
        } else if frame < self.start {
            fade(frame as f64 / self.start as f64, 0., 1.)
        } else {
            1.
        };
    }
}

impl Effects {
    fn set_position(&mut self, pos: Duration) {
        let rate = self.sample_rate().get();
        self.frames = (pos.as_secs_f64() * f64::from(rate)).round() as u64;
        self.clock
            .position
            .store(pos.as_secs_f64().to_bits(), Ordering::Relaxed);
    }

    fn set_envelope(&mut self, duration: f64, start: f64, fade_out: f64) {
        let rate = f64::from(self.sample_rate().get());
        let tail = (scheduler::end_fade(duration, fade_out, 0.) * rate).round() as u64;
        self.clock.tail_frames.store(tail, Ordering::Relaxed);
        self.envelope = Some(Envelope {
            start: (start * rate).round() as u64,
            end: (duration * rate).round() as u64,
            tail,
            gain: 1.,
        });
    }

    pub fn new(source: Box<dyn Source + Send>, controls: Arc<Controls>) -> Result<Self> {
        let processor =
            Processor::new(source.sample_rate().get(), source.channels().get() as usize)
                .ok_or("unsupported DSP sample rate or channel count")?;
        Ok(Self {
            source,
            direct: false,
            processor,
            controls,
            offset: 0,
            plugin_delay: 0,
            draining: None,
            frames: 0,
            clock: Default::default(),
            left: 0.,
            peak: 0.,
            ending_frames: 0,
            envelope: None,
            scope: None,
            cancelled: None,
        })
    }
}

impl Iterator for Effects {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        // The mixer admits the next deck on a frame boundary. Finish the right channel first.
        if self.direct
            && self.offset.is_multiple_of(2)
            && self.clock.retired.load(Ordering::Acquire)
        {
            return None;
        }
        if self.offset == 0
            && self
                .cancelled
                .as_ref()
                .is_some_and(|c| c.load(Ordering::Relaxed))
        {
            return None;
        }
        let sample = if self.draining.is_none() {
            self.source.next()
        } else {
            None
        };
        let mut value = match sample {
            Some(_) if self.clock.buffering.load(Ordering::Relaxed) => return Some(0.),
            Some(v) => v,
            _ if self.plugin_delay > 0 => {
                let ext = self.clock.external.get()?;
                let left = self
                    .draining
                    .get_or_insert(ext.ring.get()?.latency * ext.channels);
                if *left == 0 {
                    return None;
                }
                *left -= 1;
                0.
            }
            _ => return None,
        };
        let channels = self.channels().get() as usize;
        if !self.direct {
            if self.offset == 0 {
                self.processor.update(&self.controls);
                if let Some(env) = &mut self.envelope {
                    env.tail = self.clock.tail_frames.load(Ordering::Relaxed).min(env.end);
                }
            }
            self.processor
                .process(self.offset % channels, std::slice::from_mut(&mut value));
            if let Some(env) = &mut self.envelope {
                if self.offset.is_multiple_of(channels) {
                    env.advance(self.frames);
                }
                value *= env.gain;
            }
        }
        // Count source frames before Rodio changes the sample rate for playback speed.
        if self.offset.is_multiple_of(channels) {
            self.frames += 1;
            if self.offset == 0 {
                self.clock.position.store(
                    (self.frames as f64 / self.sample_rate().get() as f64).to_bits(),
                    Ordering::Relaxed,
                );
            }
        }
        if !self.direct
            && let Some(ext) = self.clock.external.get()
        {
            value = ext.process(value, self.offset % channels, &mut self.plugin_delay);
        }
        if self.direct {
            self.peak = self.peak.max(value.abs());
            if self.offset == 255 {
                self.clock.silent.store(self.peak == 0., Ordering::Relaxed);
                self.peak = 0.;
            }
            if self.offset.is_multiple_of(2) {
                self.left = value;
            } else if self.clock.ending.load(Ordering::Acquire) {
                // At a manual clock change, cut after a quiet stereo pair, never between channels.
                self.ending_frames += 1;
                if self.left.abs().max(value.abs()) <= 0.005
                    || self.ending_frames * 1000 >= self.sample_rate().get() * 3
                {
                    self.clock.retired.store(true, Ordering::Release);
                }
            }
        }
        if let Some(scope) = &self.scope {
            if self.offset.is_multiple_of(channels) {
                self.left = value;
            }
            if channels == 1 || self.offset % channels == 1 {
                scope.push(self.left, value);
            }
        }
        self.offset = (self.offset + 1) % (128 * channels);
        Some(value)
    }
}

impl Source for Effects {
    fn current_span_len(&self) -> Option<usize> {
        self.source.current_span_len()
    }
    fn channels(&self) -> rodio::ChannelCount {
        self.source.channels()
    }
    fn sample_rate(&self) -> rodio::SampleRate {
        self.source.sample_rate()
    }
    fn total_duration(&self) -> Option<Duration> {
        self.source.total_duration()
    }
    fn try_seek(&mut self, pos: Duration) -> std::result::Result<(), rodio::source::SeekError> {
        // Rodio preserves the channel on seek. Rewinding a partial frame can underflow at zero.
        let channels = self.channels().get() as usize;
        while !self.offset.is_multiple_of(channels) && self.next().is_some() {}
        self.source.try_seek(pos)?;
        self.set_position(pos);

        self.draining = None;
        self.plugin_delay = 0;
        self.processor.reset();
        self.offset = 0;
        Ok(())
    }
}

#[test]
fn effects_follow_controls_and_seek() {
    let controls = Arc::new(Controls::default());
    let samples = rodio::buffer::SamplesBuffer::new(
        2.try_into().unwrap(),
        48000.try_into().unwrap(),
        vec![0.5; 1024],
    );
    let mut source = Effects::new(Box::new(samples), controls.clone()).unwrap();
    assert!(source.by_ref().take(256).all(|x| x == 0.5));
    controls.set(10, -6.);
    assert!(
        source
            .by_ref()
            .take(2)
            .all(|x| (x - 0.25059).abs() < 0.0001)
    );
    controls.set(11, 1.);
    source.try_seek(Duration::ZERO).unwrap();
    assert_eq!(source.next(), Some(0.5));
}

use crate::{
    audio::mixer::{self, fade},
    player::{Player, Status, seek_target},
    scheduler::{self, CROSSFADE, GAPLESS},
};

/// Rodio adapter for CLI and desktop hosts. Poll on the control thread during
/// playback. Only the sources and atomic DSP controls reach the mixer thread.
#[derive(Default)]
pub struct Session {
    direct: bool,
    player: Player,
    output_channels: u16,
    prepare_gain: Option<external::Prepare>,
    silence_db: Option<f64>,
    current: Option<Deck>,
    outgoing: Option<(Deck, f64)>,
    generation: usize,
    clock: Arc<SourceClock>,
    analyzer: Option<crate::audio::analyzer::Analyzer>,
    fade_in: f64,
    fade_out: f64,
    queued: Option<QueuedTrack>,
    scope: Option<Arc<Scope>>,
    format: Option<(rodio::ChannelCount, rodio::SampleRate)>,
}

pub struct PreparedTrack {
    request: usize,
    source: Effects,
}

impl PreparedTrack {
    pub fn set_gain_db(&self, db: f64) {
        self.source.external().gain_db(db);
    }
}

struct QueuedTrack {
    clock: Arc<SourceClock>,
    cancelled: Arc<AtomicBool>,
    identity: Option<(PathBuf, f64, Option<f64>)>,
    duration: f64,
}

mod aiff;
#[cfg(all(target_os = "android", feature = "radio"))]
mod android_aac;
#[cfg(feature = "ape")]
mod ape;
mod downmix;
pub mod external;
mod flac;
mod formats;
pub mod isolated;
pub mod replaygain;
mod scope;
pub use scope::Scope;

impl Session {
    /// Preserve the host callback when staging a new output sink.
    pub fn replacement(&self) -> Self {
        Self {
            prepare_gain: self.prepare_gain,
            ..Self::default()
        }
    }

    pub fn set_bit_perfect(&mut self, enabled: bool) {
        if enabled != self.direct {
            self.cancel_preload();
        }
        self.direct = enabled;
    }

    /// Set before loading a deck. In-memory sessions default to stereo.
    pub fn set_output_channels(&mut self, channels: rodio::ChannelCount) {
        self.output_channels = channels.get();
    }

    pub fn player(&self) -> &Player {
        &self.player
    }

    #[cfg(target_os = "macos")]
    pub fn set_silence_cutoff(&mut self, db: Option<f64>) {
        let db = db.filter(|v| (-48.0..=0.).contains(v));
        if self.silence_db != db {
            self.cancel_preload();
            self.silence_db = db;
        }
    }

    /// Fade-in is latched at load. End fades also respond to the next control tick.
    pub fn set_fades(&mut self, start: f64, end: f64) {
        self.fade_in = scheduler::start_fade(start, 0., 0.);
        self.fade_out = scheduler::length(end);
    }

    /// Invalidate the appended source after an edit without interrupting the active deck.
    pub fn cancel_preload(&mut self) {
        if let Some(next) = self.queued.take() {
            next.cancelled.store(true, Ordering::Relaxed);
            self.generation = self.player.reschedule();
        }
    }

    /// Append to the playing deck before EOF. Failure leaves the current song intact.
    pub fn prepare_next(&mut self, track: &Track) -> Result<()> {
        if self.direct
            || self.current.is_none()
            || self.queued.is_some()
            || self.silence_db.is_some()
            || self.outgoing.is_some()
            || self.fade_in > 0.
            || self.fade_out > 0.
            || self
                .player
                .schedule(self.generation, self.player.duration(), 0., 0., 1.)
                .action
                != GAPLESS
        {
            return Ok(());
        }
        let source = Effects::new(track.decode()?, self.player.controls.clone())?;
        let _ = self.append_source(source, Some(track));
        Ok(())
    }

    /// Keep incompatible formats prepared for a normal switch on the same output.
    pub fn append_file(&mut self, prepared: PreparedTrack) -> Option<PreparedTrack> {
        let request = prepared.request;
        if !self.player.load_pending(request) {
            return Some(prepared);
        }
        self.append_source(prepared.source, None)
            .map(|source| PreparedTrack { request, source })
    }

    fn append_source(&mut self, mut source: Effects, track: Option<&Track>) -> Option<Effects> {
        let Some(deck) = &self.current else {
            return Some(source);
        };
        if self.direct
            || self.queued.is_some()
            || deck.empty()
            || !Arc::ptr_eq(&source.controls, &self.player.controls)
            || self.format != Some((source.channels(), source.sample_rate()))
        {
            return Some(source);
        }
        source.scope = self.scope.clone();
        let duration = source.total_duration().unwrap_or_default().as_secs_f64();
        source.set_envelope(duration, 0., 0.);
        let cancelled = Arc::new(AtomicBool::new(false));
        source.cancelled = Some(cancelled.clone());
        let clock = source.clock.clone();
        if let (Some(prepare), Some(track)) = (self.prepare_gain, track) {
            source.prepare_gain(&track.path, prepare, None);
        }
        deck.append(source.output(self.output_channels));
        self.queued = Some(QueuedTrack {
            clock,
            cancelled,
            duration,
            identity: track.map(|t| (t.path.clone(), t.start, t.end)),
        });
        None
    }

    pub fn advance_file(&mut self) -> bool {
        self.commit_queued(self.player.begin_load(), None)
    }

    fn commit_queued(&mut self, request: usize, track: Option<&Track>) -> bool {
        if let Some(next) = &self.queued
            && self.current.as_ref().is_some_and(|deck| deck.len() < 2)
            && next.identity.as_ref().map(|(p, s, e)| (p, *s, *e))
                == track.map(|t| (&t.path, t.start, t.end))
            && self.player.commit_load(request, next.duration, false, true)
        {
            self.clock = next.clock.clone();
            self.queued = None;
            return true;
        }
        false
    }

    pub fn load_track(
        &mut self,
        bus: &rodio::mixer::Mixer,
        track: &Track,
        overlap: f64,
    ) -> Result<()> {
        let request = self.player.begin_load();
        if self.commit_queued(request, Some(track)) {
            return Ok(());
        }
        let prepared = self.prepare(track, request)(&AtomicBool::new(false))?;
        self.play_prepared(bus, prepared, overlap)
    }

    /// Reserve the generation on the control thread before dispatching the decoder.
    pub fn prepare_track(
        &self,
        track: Track,
    ) -> impl FnOnce(&AtomicBool) -> Result<PreparedTrack> + Send + use<> {
        let request = self.player.begin_load();
        self.prepare(track, request)
    }

    /// Take ownership of a seekable file from a document picker. The extension
    /// selects a decoder only. Never reopen a display name or a content URI.
    pub fn prepare_file(
        &self,
        file: File,
        extension: &str,
    ) -> impl FnOnce(&AtomicBool) -> Result<PreparedTrack> + Send + use<> {
        self.prepare_file_at(file, Duration::ZERO, extension)
    }

    pub fn prepare_file_at(
        &self,
        file: File,
        position: Duration,
        extension: &str,
    ) -> impl FnOnce(&AtomicBool) -> Result<PreparedTrack> + Send + use<> {
        self.prepare_file_range(file, position, extension, Duration::ZERO, None)
    }

    /// The resume position and subsequent seeks are relative to the selected track.
    pub fn prepare_file_range(
        &self,
        mut file: File,
        mut position: Duration,
        extension: &str,
        start: Duration,
        end: Option<Duration>,
    ) -> impl FnOnce(&AtomicBool) -> Result<PreparedTrack> + Send + use<> {
        use std::io::Seek;
        let request = self.player.begin_load();
        let controls = self.player.controls.clone();
        let ext = extension.trim_start_matches('.').to_ascii_lowercase();
        move |cancelled| {
            check_load(cancelled)?;
            let metadata = file.metadata()?;
            if !metadata.is_file() || metadata.len() == 0 {
                return Err("Playback requires a non-empty regular file".into());
            }
            file.rewind()
                .map_err(|_| "Playback requires a seekable file")?;
            let segment = !start.is_zero() || end.is_some();
            let mut source = if segment && ext == "flac" {
                flac::decode(file)?
            } else {
                formats::decode(file, &ext, cancelled)?
            };
            check_load(cancelled)?;
            if segment {
                source = formats::file_segment(source, start, end)?;
            }
            // Seek before filling the PCM buffer so the first callback has real samples.
            if source.total_duration().is_some_and(|end| position >= end) {
                position = Duration::ZERO;
            }
            if !position.is_zero() {
                source.try_seek(position)?;
            }
            let mut source = Effects::new(source, controls)?;
            let clock = (ext == "flac").then(|| source.clock.clone());
            source.source = isolated::buffer(source.source, clock)?;
            check_load(cancelled)?;
            source.set_position(position);
            Ok(PreparedTrack { request, source })
        }
    }

    fn prepare<T: std::borrow::Borrow<Track>>(
        &self,
        track: T,
        request: usize,
    ) -> impl FnOnce(&AtomicBool) -> Result<PreparedTrack> + use<T> {
        let controls = self.player.controls.clone();
        let gain = if self.direct { None } else { self.prepare_gain };
        let cutoff = if self.direct { None } else { self.silence_db };
        move |cancelled| {
            let track = track.borrow();
            let source = track.open_audio(cancelled, cutoff)?;
            let source = Effects::new(source, controls)?;
            if let Some(prepare) = gain {
                check_load(cancelled)?;
                source.prepare_gain(&track.path, prepare, Some(cancelled));
                check_load(cancelled)?;
            }
            Ok(PreparedTrack { request, source })
        }
    }

    pub fn play_prepared(
        &mut self,
        bus: &rodio::mixer::Mixer,
        prepared: PreparedTrack,
        overlap: f64,
    ) -> Result<()> {
        if !Arc::ptr_eq(&prepared.source.controls, &self.player.controls) {
            return Err("prepared track belongs to another player".into());
        }
        self.install(bus, prepared.source, false, overlap, prepared.request)
    }

    pub fn load(
        &mut self,
        bus: &rodio::mixer::Mixer,
        source: Box<dyn Source + Send>,
        live: bool,
        overlap: f64,
    ) -> Result<()> {
        let request = self.player.begin_load();
        let source = Effects::new(source, self.player.controls.clone())?;
        self.install(bus, source, live, overlap, request)
    }

    fn install(
        &mut self,
        bus: &rodio::mixer::Mixer,
        mut source: Effects,
        live: bool,
        overlap: f64,
        request: usize,
    ) -> Result<()> {
        if self.direct {
            if source.channels().get() != self.output_channels || self.output_channels != 2 {
                return Err("Bit-perfect requires matching stereo channels".into());
            }
            if self.player.volume() != 1. {
                return Err("Bit-perfect needs 100% app volume. Lower DAC volume first.".into());
            }
            source.direct = true;
        }
        let overlap = if self.direct { 0. } else { overlap };
        let duration = source.total_duration().unwrap_or_default().as_secs_f64();
        if !self.player.commit_load(request, duration, live, false) {
            return Err("superseded or invalid track".into());
        }
        if self.scope.is_some() {
            self.enable_scope();
            source.scope = self.scope.clone();
        }
        self.generation = self.player.generation();
        self.queued = None;
        self.format = Some((source.channels(), source.sample_rate()));
        // Rodio polls a dropped deck periodically. Silence it before publishing its successor.
        if self.direct {
            self.clock.retired.store(true, Ordering::Release);
        }
        self.clock = source.clock.clone();
        self.outgoing = self
            .current
            .take()
            .filter(|old| !live && !old.empty() && overlap.is_finite() && overlap > 0.)
            .map(|old| (old, overlap));
        let start_seconds = if self.outgoing.is_some() {
            0.
        } else {
            self.fade_in
        };
        if !live && !self.direct {
            source.set_envelope(duration, start_seconds, self.fade_out);
        }
        self.current = Some(start(
            bus,
            source.output(self.output_channels),
            if self.direct { 1. } else { self.player.rate() },
            if self.outgoing.is_some() {
                0.
            } else {
                self.player.volume()
            },
        ));
        self.player.play();
        Ok(())
    }

    /// Reduce end-of-track polling latency only in the last few buffers.
    pub fn poll_interval(&self, normal: Duration) -> Duration {
        if self.direct
            && self.player.status() == Status::Playing
            && self.player.duration() > 0.
            && (0.0..=0.12).contains(&(self.player.duration() - self.position()))
        {
            normal.min(Duration::from_millis(10))
        } else {
            normal
        }
    }

    /// An explicit skip may shorten the old song. Never touch a natural ending.
    pub fn finish_direct_skip(&self) {
        if !self.direct
            || self.player.status() != Status::Playing
            || self.clock.silent.load(Ordering::Relaxed)
        {
            return;
        }
        let Some(deck) = self.current.as_ref() else {
            return;
        };
        self.clock.ending.store(true, Ordering::Release);
        let deadline = std::time::Instant::now() + Duration::from_millis(25);
        while !deck.empty()
            && !self.clock.retired.load(Ordering::Acquire)
            && std::time::Instant::now() < deadline
        {
            std::thread::sleep(Duration::from_micros(250));
        }
    }

    pub fn position(&self) -> f64 {
        if self.current.is_none() {
            return 0.;
        }
        f64::from_bits(self.clock.position.load(Ordering::Relaxed))
    }

    pub fn seek(&mut self, seconds: f64) -> Result<()> {
        let track = self.player.track();
        let target = seek_target(seconds, track.duration, track.live);
        if target < 0. {
            return Err("invalid seek or live source".into());
        }
        let current = self.current.as_ref().ok_or("no track loaded")?;
        current.try_seek(Duration::from_secs_f64(target / f64::from(current.speed())))?;
        self.generation = self.player.reschedule();
        self.player.progress(self.generation, target);
        self.outgoing = None;
        current.set_volume(self.player.volume());
        Ok(())
    }

    /// Apply transport and gain changes. Return the remaining overlap when
    /// the host should load the next track, or zero on ordinary completion.
    pub fn tick(&mut self, crossfade: f64) -> Option<f64> {
        let crossfade = if self.direct { 0. } else { crossfade };
        if self.direct && self.player.volume() != 1. {
            self.player.stop();
        }
        let status = self.player.status();
        if status != Status::Stopped
            && self.queued.is_some()
            && self.current.as_ref().is_some_and(|deck| deck.len() < 2)
        {
            self.player.finish(self.generation, 0.);
            return Some(0.);
        }
        if status == Status::Stopped || self.current.as_ref().is_none_or(Deck::empty) {
            if status != Status::Stopped && self.current.is_some() {
                self.player.finish(self.generation, 0.);
            }
            self.queued = None;
            self.current = None;
            self.outgoing = None;
            self.player.stop();
            return Some(0.);
        }
        let current = self.current.as_ref()?;
        let rate = if self.direct { 1. } else { self.player.rate() };
        let volume = self.player.volume();
        for deck in std::iter::once(current).chain(self.outgoing.iter().map(|(p, _)| p)) {
            if deck.speed() != rate {
                deck.set_speed(rate);
            }
            if status == Status::Paused {
                if !deck.is_paused() {
                    deck.pause()
                }
            } else if deck.is_paused() {
                deck.play()
            }
        }
        let time = self.position();
        self.player.progress(self.generation, time);
        let track = self.player.track();
        // A changed successor or overlap can replace the end fade during playback.
        if let Some((_, rate)) = self.format {
            let tail = scheduler::end_fade(track.duration, self.fade_out, crossfade);
            self.clock.tail_frames.store(
                (tail * f64::from(rate.get())).round() as u64,
                Ordering::Relaxed,
            );
        }
        if let Some((old, length)) = &self.outgoing {
            if !old.empty() && time < *length {
                let levels = mixer::crossfade(time / length, volume, volume);
                old.set_volume(levels.outgoing);
                current.set_volume(levels.incoming);
                return None;
            }
            self.outgoing = None;
        }
        if current.volume() != volume {
            current.set_volume(volume);
        }
        if crossfade > 0. {
            let due = self
                .player
                .schedule(self.generation, track.duration, 0., crossfade, 0.);
            if due.action == CROSSFADE {
                return Some(due.seconds);
            }
        }
        None
    }
}

#[test]
fn manual_switch_replaces_old_audio_within_one_linux_period() {
    use rodio::{buffer::SamplesBuffer, mixer::mixer};
    let channels = 2.try_into().unwrap();
    let rate = 48000.try_into().unwrap();
    let (bus, mut output) = mixer(channels, rate);
    let mut session = Session::default();
    for sample in [0.25, -0.25, 0.25, -0.25] {
        let source = SamplesBuffer::new(channels, rate, vec![sample; 96000]);
        session.load(&bus, Box::new(source), false, 0.).unwrap();
        // Leave the previous deck playing when the next manual selection arrives.
        let last = LINUX_PERIOD_FRAMES as usize * 2 - 1;
        assert!(output.nth(last).unwrap() * sample > 0.);
        assert!(session.position() > 0.);
    }
}

#[test]
fn session_applies_commands_to_both_decks() {
    use rodio::{buffer::SamplesBuffer, mixer::mixer};
    let channels = 2.try_into().unwrap();
    let rate = 48000.try_into().unwrap();
    let (bus, _output) = mixer(channels, rate);
    let source = || Box::new(SamplesBuffer::new(channels, rate, vec![0.25; 96000]));
    let mut session = Session::default();
    session.load(&bus, source(), false, 0.).unwrap();
    session.load(&bus, source(), false, 0.25).unwrap();
    session.player.pause();
    session.player.set_speed(1.5, 0.);
    assert_eq!(session.tick(0.), None);
    for deck in [
        session.current.as_ref().unwrap(),
        &session.outgoing.as_ref().unwrap().0,
    ] {
        assert!(deck.is_paused());
        assert_eq!(deck.speed(), 1.5);
    }
    session.player.play();
    session.tick(0.);
    assert!(!session.current.as_ref().unwrap().is_paused());
    session.player.stop();
    assert_eq!(session.tick(0.), Some(0.));
    assert!(session.current.is_none() && session.outgoing.is_none());
    session.load(&bus, source(), true, 0.).unwrap();
    assert!(session.seek(1.).is_err());
}

#[test]
fn right_channel_spectrum_and_speed_aware_overlap() {
    use rodio::{buffer::SamplesBuffer, mixer::mixer};
    let rate = 48000.try_into().unwrap();
    let channels = 2.try_into().unwrap();
    let (bus, mut output) = mixer(channels, rate);
    let samples = (0..96000)
        .flat_map(|i| [0., (std::f32::consts::TAU * i as f32 / 32.).sin()])
        .collect::<Vec<_>>();
    let mut s = Session::default();
    s.enable_scope();
    s.load(
        &bus,
        Box::new(SamplesBuffer::new(channels, rate, samples)),
        false,
        0.,
    )
    .unwrap();
    output.by_ref().take(48000).for_each(drop);
    assert!(s.spectrum()[4] > 0.8);
    assert!(s.tick(0.5).is_none());
    s.player().set_speed(1.5, 0.);
    s.tick(0.5);
    for _ in 0..200 {
        output.by_ref().take(960).for_each(drop);
        if let Some(overlap) = s.tick(0.5) {
            assert!((0.45..=0.5).contains(&overlap));
            assert!(s.tick(0.5).is_none());
            return;
        }
    }
    panic!("Missing crossfade");
}

#[test]
fn a_live_end_fade_only_yields_to_a_viable_overlap() {
    use rodio::{buffer::SamplesBuffer, mixer::mixer};
    for (overlap, expected) in [(0., 0.), (0.25, 1.), (0.5, 0.)] {
        let rate = 8000.try_into().unwrap();
        let channels = 1.try_into().unwrap();
        let (bus, mut output) = mixer(channels, rate);
        let mut session = Session::default();
        session
            .load(
                &bus,
                Box::new(SamplesBuffer::new(channels, rate, vec![1.; 8000])),
                false,
                0.,
            )
            .unwrap();
        output.by_ref().take(2000).for_each(drop);
        session.set_fades(0., 0.25);
        session.tick(overlap);
        assert_eq!(output.nth(5999), Some(expected));
    }
}

#[test]
fn podcast_speed_preserves_voice_pitch() {
    use rodio::{buffer::SamplesBuffer, mixer::mixer};
    let rate = 48000.try_into().unwrap();
    let channels = 2.try_into().unwrap();
    for speed in [0.75, 1., 1.25, 1.5, 1.75, 2., 2.25, 2.5, 2.75, 3.] {
        let (bus, output) = mixer(channels, rate);
        let samples = (0..144000)
            .flat_map(|i| [(std::f32::consts::TAU * 440. * i as f32 / 48000.).sin() * 0.5; 2])
            .collect::<Vec<_>>();
        let mut session = Session::default();
        session.player().set_speed(speed, 0.);
        session
            .load(
                &bus,
                Box::new(SamplesBuffer::new(channels, rate, samples)),
                true,
                0.,
            )
            .unwrap();
        session.tick(0.);
        let wave: Vec<_> = output.step_by(2).skip(12000).take(24000).collect();
        let hz = 2 * wave.windows(2).filter(|v| v[0] < 0. && v[1] >= 0.).count();
        assert!(hz.abs_diff(440) <= 6, "{speed}x: {hz} Hz");
        assert!(
            (session.position() - 0.75 * f64::from(speed)).abs() < 0.05,
            "{speed}x: {}",
            session.position()
        );
    }
}
