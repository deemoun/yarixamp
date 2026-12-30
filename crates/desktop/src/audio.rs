mod radio;
pub(crate) use radio::episode_id;
mod sound;
pub use sound::{Sound, Visual};
use std::{
    fs::File,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::{Duration, SystemTime},
};
use winit::event_loop::EventLoopProxy;
use yarixamp_core::{
    audio::presets::{Preset, for_genre},
    metadata,
    playback::{self, OutputMode, PreparedTrack, Session},
    player::{Event, Queue, Status},
};

use crate::{Message, list::Rows};
pub(crate) type PodcastFeeds = std::collections::HashMap<[u8; 32], [u8; 32]>;
pub(crate) type PodcastSpeeds = Vec<([u8; 32], u16)>;

pub enum Command {
    Sleep(u16),
    PodcastFeeds(PodcastFeeds),
    PodcastSpeeds(PodcastSpeeds),
    Configure(Box<crate::profile::Settings>),
    Effects(Sound),
    Output(Option<String>),
    #[cfg(target_os = "macos")]
    Route(u8),
    CycleVisual,
    Tune(url::Url),
    StreamRow(usize),
    PodcastFolder(std::path::PathBuf),
    PodcastPositions(Vec<([u8; 32], f64)>, Vec<[u8; 32]>),
    MarkPlayed([u8; 32], bool),
    AudioTrack(u64, u32),
    Restore(Rows, usize, f64, Vec<usize>),
    Snapshot(mpsc::Sender<(State, Vec<usize>)>),
    List(Rows, bool),
    RemotePlay,
    RemotePause,
    #[cfg(target_os = "macos")]
    PluginStopAfter(bool),
    #[cfg(target_os = "macos")]
    PluginGain(bool),
    #[cfg(target_os = "macos")]
    PluginFade,
    Toggle,
    Mute,
    Play,
    Pause,
    Stop,
    #[cfg(target_os = "macos")]
    ReleaseDisc(mpsc::Sender<()>),
    Step(bool),
    Select(usize, Option<Rows>),
    Seek(f64),
    Scrub(u64, f64),
    Volume(f32),
    Balance(f32),
    Manual,
    Shuffle,
    Repeat,
    CycleRepeat,
    Eq,
    AutoEq,
    Presets(Arc<Vec<Preset>>),
    Gains([f32; 11]),
    Gain(usize, f32),
}

#[derive(Clone)]
pub struct State {
    #[cfg(target_os = "macos")]
    pub scope: Option<Arc<yarixamp_core::playback::Scope>>,
    #[cfg(target_os = "macos")]
    pub clip: Option<Arc<crate::video::Clip>>,
    pub playing_row: Option<(usize, Arc<crate::list::Row>)>,
    #[cfg(target_os = "macos")]
    pub external: Option<Arc<playback::external::External>>,
    #[cfg(target_os = "macos")]
    pub playlist: Rows,
    #[cfg(target_os = "macos")]
    pub presets: Arc<Vec<Preset>>,
    pub current: u64,
    pub station: Option<(Arc<str>, String)>,
    pub streams: Arc<Vec<String>>,
    pub stream_index: usize,
    pub podcast: bool,
    pub sleep: Option<(std::time::Instant, u16)>,
    pub podcast_speeds: Arc<PodcastSpeeds>,
    pub general_speed: Option<u16>,
    pub episode: Option<[u8; 32]>,
    pub listened: Arc<Vec<[u8; 32]>>,
    pub podcasts: Arc<Vec<([u8; 32], f64)>>,
    pub stream_speed: u16,
    pub window_start: f64,
    pub title: String,
    pub error: Option<String>,
    pub status: Status,
    pub position: f64,
    pub duration: f64,
    pub volume: f32,
    pub balance: f32,
    pub manual: bool,
    pub shuffle: bool,
    pub repeat: bool,
    pub repeat_one: bool,
    pub eq: bool,
    pub auto_eq: bool,
    pub gains: [f32; 11],
    pub output: Option<String>,
    pub output_hz: Option<u32>,
    pub sound: Sound,
    pub bars: [f32; 19],
    pub peaks: [f32; 19],
    pub wave: [f32; 76],
    pub rate: u32,
    pub bitrate: u32,
    pub channels: u8,
}
impl Default for State {
    fn default() -> Self {
        Self {
            #[cfg(target_os = "macos")]
            scope: None,
            #[cfg(target_os = "macos")]
            clip: None,
            playing_row: None,
            #[cfg(target_os = "macos")]
            external: None,
            #[cfg(target_os = "macos")]
            playlist: Default::default(),
            #[cfg(target_os = "macos")]
            presets: Default::default(),
            current: 0,
            station: None,
            streams: Default::default(),
            stream_index: 0,
            podcast: false,
            sleep: None,
            podcast_speeds: Default::default(),
            general_speed: None,
            episode: None,
            listened: Default::default(),
            podcasts: Default::default(),
            stream_speed: 100,
            window_start: 0.,
            title: "Drop files or press O".into(),
            status: Status::Stopped,
            error: None,
            position: 0.,
            duration: 0.,
            volume: 0.7,
            balance: 0.,
            manual: false,
            shuffle: false,
            repeat: false,
            repeat_one: false,
            eq: true,
            auto_eq: false,
            gains: [0.; 11],
            output: None,
            output_hz: None,
            sound: Sound::default(),
            bars: [0.; 19],
            peaks: [0.; 19],
            wave: [0.; 76],
            rate: 0,
            bitrate: 0,
            channels: 0,
        }
    }
}

type OpenJob = Box<dyn FnOnce() + Send>;

struct DirectNext {
    row: Arc<crate::list::Row>,
    ready: mpsc::Receiver<PreparedTrack>,
    cancel: Arc<AtomicBool>,
}

impl Drop for DirectNext {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

#[derive(Default)]
struct Audio {
    direct_next: Option<DirectNext>,
    session: Session,
    opening: [Option<mpsc::SyncSender<OpenJob>>; 4],
    isolated: Option<playback::isolated::Decoder>,
    pending_info: Option<mpsc::Receiver<metadata::Metadata>>,
    radio: Option<yarixamp_core::live::Tuner>,
    stream_urls: Vec<url::Url>,
    feed_ids: PodcastFeeds,
    podcast_folder: Option<std::path::PathBuf>,
    seek_paused: bool,
    caught_up: bool,
    output: Option<playback::Output>,
    tracks: Rows,
    queue: Queue,
    ui: State,
    stop_after: bool,
    #[cfg(target_os = "macos")]
    plugin_fade: Option<std::time::Instant>,
    resume: Option<f64>,
    presets: Arc<Vec<Preset>>,
    genre: String,
    before_mute: Option<f32>,
    #[cfg(target_os = "macos")]
    audio_language: String,
    #[cfg(not(target_os = "macos"))]
    movie_audio: Option<u32>,
    #[cfg(target_os = "macos")]
    conversion: Option<crate::video::convert::Job>,
    #[cfg(target_os = "macos")]
    render: Option<crate::plugins::decoder::Job>,
    #[cfg(target_os = "macos")]
    server: Option<crate::remote::stream::Pending>,
    #[cfg(target_os = "macos")]
    buffering: Option<Arc<crate::remote::stream::Buffer>>,
    #[cfg(target_os = "macos")]
    auto_resume: bool,
}

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
fn seed() -> u64 {
    SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos() as u64
}

impl Audio {
    fn follows_rate(&self) -> bool {
        self.ui.sound.output_mode.follows(self.ui.output.as_deref())
    }

    fn ensure_output(&mut self, format: Option<playback::PcmFormat>) -> Result<()> {
        let id = self.ui.output.as_deref();
        if self.follows_rate() {
            let format = format.ok_or("Use system output for this source")?;
            if self.ui.sound.output_mode == OutputMode::BitPerfect && self.ui.volume != 1. {
                return Err("Lower DAC volume, then set player volume to 100%".into());
            }
            playback::Output::switch_rate(
                &self.session,
                &mut self.output,
                id,
                self.ui.sound.output_mode,
                format,
            )?;
        } else if self.output.is_none() {
            self.output = Some(playback::Output::system(playback::open_interactive_output(
                id,
            )?));
        }
        self.session
            .set_output_channels(self.output.as_ref().unwrap().channels());
        Ok(())
    }
    fn start(&mut self, overlap: f64) -> Result<()> {
        self.start_track(overlap, None, None)
    }
    fn start_track(
        &mut self,
        overlap: f64,
        _index: Option<u32>,
        prepared: Option<PreparedTrack>,
    ) -> Result<()> {
        let i = self.queue.current().ok_or("Open a file first")?;
        self.direct_next = None;
        if prepared.is_none() {
            self.pending_info = None;
            self.isolated = None;
        }
        self.close_radio();
        #[cfg(target_os = "macos")]
        {
            let row = &self.tracks[i];
            if self.render.as_ref().is_some_and(|j| j.id != row.id) {
                self.render = None;
            }
            self.server = None;
            self.buffering = None;
            self.auto_resume = false;
            if let Some(media) = row.remote.clone() {
                if !media.connected() {
                    return Err("Disconnected".into());
                }
                self.conversion = None;
                self.session.player().stop();
                self.session.tick(0.);
                self.ui.current = row.id;
                self.ui.clip = None;
                self.ui.title = format!("Buffering - {}", row.label());
                self.ui.rate = 0;
                self.ui.channels = 0;
                self.ui.bitrate = 0;
                self.genre.clear();
                self.server = Some(crate::remote::stream::Pending::start(media, row.duration));
                return Ok(());
            }
            let track = &row.track;
            if self.render.is_none()
                && row.song.is_some()
                && !crate::plugins::decoder::lookup(&track.path).is_some_and(|d| d.multi)
            {
                return Err("Enable a multi-song decoder for this track".into());
            }
            if self.render.is_none()
                && let Some(decoder) = crate::plugins::decoder::lookup(&track.path)
            {
                self.render = Some(crate::plugins::decoder::Job::start(
                    row.id,
                    track.path.clone(),
                    row.song,
                    decoder,
                ));
                self.session.player().stop();
                self.session.tick(0.);
                self.conversion = None;
                self.ui.current = row.id;
                self.ui.clip = None;
                self.ui.title = format!("Decoding - {}", row.label());
                return Ok(());
            }
            if !crate::list::needs_converter(&track.path) {
                self.conversion = None;
            } else {
                let pos = track.start + self.resume.unwrap_or_default();
                if self
                    .conversion
                    .as_ref()
                    .is_none_or(|j| j.source != track.path)
                {
                    self.conversion =
                        Some(crate::video::convert::Job::start(track.path.clone(), pos));
                }
                let job = self.conversion.as_mut().unwrap();
                job.request(pos);
                if !job.ready(pos) {
                    job.initial = true;
                    job.pending = None;
                    self.session.player().stop();
                    self.session.tick(0.);
                    self.ui.current = row.id;
                    self.ui.clip = None;
                    return Ok(());
                }
                job.initial = false;
                job.pending = None;
            }
        }
        let prepared = if self.follows_rate() && prepared.is_none() {
            let track = self.tracks[i].track.clone();
            if crate::list::movie(&track.path) {
                return Err("Use system output for video".into());
            }
            #[cfg(target_os = "macos")]
            if self.render.is_some() {
                return Err("Use system output for converted files".into());
            }
            Some(self.session.prepare_track(track)(&AtomicBool::new(false))?)
        } else {
            prepared
        };
        if let Some(t) = &prepared
            && self.ui.sound.output_mode == OutputMode::BitPerfect
            && t.format().0.get() != 2
        {
            return Err("Bit-perfect requires stereo PCM".into());
        }
        self.ensure_output(prepared.as_ref().map(PreparedTrack::format))?;
        let episode = self.download_id(&self.tracks[i].track.path);
        self.set_episode(episode);
        let track = &self.tracks[i].track;
        let bus = self.output.as_ref().unwrap().mixer();
        #[cfg(target_os = "macos")]
        {
            self.ui.clip = None;
        }
        if let Some(ready) = prepared {
            self.session.play_prepared(bus, ready, overlap)?;
        } else {
            #[cfg(target_os = "macos")]
            {
                if let Some(job) = &mut self.render {
                    let Some(path) = job.poll()? else {
                        return Ok(());
                    };
                    let mut decoded = track.clone();
                    decoded.path = path;
                    self.session.load_track(bus, &decoded, overlap)?;
                } else if crate::list::movie(&track.path) {
                    let window = self.conversion.as_ref().map(|j| j.window.clone());
                    let mut source = crate::video::source::Movie::buffered(
                        track,
                        _index,
                        &self.audio_language,
                        window.clone(),
                        self.resume.unwrap_or_default(),
                    )?;
                    let mut clip = crate::video::Clip::new(
                        track,
                        std::mem::take(&mut source.choices),
                        source.index,
                    );
                    clip.window = window;
                    self.ui.clip = Some(Arc::new(clip));
                    self.session.load(bus, Box::new(source), false, overlap)?;
                } else {
                    self.session.load_track(bus, track, overlap)?;
                }
            }
            #[cfg(not(target_os = "macos"))]
            {
                if let Some(id) = _index {
                    self.session
                        .load(bus, track.movie_audio(id)?, false, overlap)?;
                } else {
                    self.session.load_track(bus, track, overlap)?;
                }
                self.movie_audio = _index;
            }
        }
        if let Some(id) = self.ui.episode {
            self.resume = self.ui.saved_position(id);
        }
        if let Some(position) = self.resume.take()
            && position > 0.
            && position < self.session.player().duration()
            && let Err(err) = self.session.seek(position)
        {
            eprintln!("Could not resume track: {err}");
        }
        self.ui.current = self.tracks[i].id;
        let row = &self.tracks[i];
        self.ui.title = format!("{}. {}", i + 1, row.label());
        let info = if self.isolated.is_some() {
            row.audio_info.as_deref()
        } else {
            row.cached_audio_info()
        };
        if let Some(info) = info {
            self.ui.channels = info.channels;
            self.ui.bitrate = info.bitrate;
            self.ui.rate = info.rate;
            self.genre.clone_from(&info.genre);
        } else if self.isolated.is_some() || self.pending_info.is_some() {
            self.ui.channels = 0;
            self.ui.bitrate = 0;
            self.ui.rate = 0;
            self.genre.clear();
        } else {
            let info = File::open(&track.path)
                .ok()
                .and_then(|f| metadata::read(f, false))
                .unwrap_or_default();
            self.audio_info(info);
        }
        self.apply_auto_eq()
    }

    fn audio_info(&mut self, info: metadata::Metadata) {
        self.ui.channels = info.channels;
        self.ui.bitrate = info.bitrate;
        self.ui.rate = info.sample_rate / 1000;
        self.genre = info.genre().to_owned();
    }

    fn apply_auto_eq(&mut self) -> Result<()> {
        if self.ui.auto_eq
            && let Some(preset) = for_genre(&self.genre, &self.presets)
        {
            self.handle(Command::Gains(preset.gains()))?;
        }
        Ok(())
    }

    fn sync(&mut self, current: usize, reset: bool) {
        let ids: Vec<_> = self
            .tracks
            .iter()
            .map(|r| (r.id as u128).to_le_bytes())
            .collect();
        self.queue
            .sync(&ids, current, self.ui.shuffle, reset, seed());
    }
    fn next_row(&self) -> Option<usize> {
        if self.ui.repeat_one {
            self.queue.current()
        } else {
            self.queue.peek()
        }
    }
    fn next_id(&self) -> Option<u64> {
        self.next_row().map(|i| self.tracks[i].id)
    }
    fn handle(&mut self, command: Command) -> Result<()> {
        self.handle_prepared(command, None)
    }

    fn handle_prepared(&mut self, command: Command, prepared: Option<PreparedTrack>) -> Result<()> {
        #[cfg(target_os = "macos")]
        if matches!(
            &command,
            Command::Stop | Command::Tune(_) | Command::List(_, true) | Command::Restore(..)
        ) {
            self.render = None;
            self.pending_info = None;
            self.isolated = None;
        }
        let next = self.next_id();
        use Command::*;
        #[cfg(target_os = "macos")]
        if let Route(reason) = command {
            return self.route_changed(reason);
        }
        self.ui.error = None;
        let p = self.session.player();
        #[cfg(target_os = "macos")]
        if matches!(
            &command,
            Stop | Play
                | Pause
                | RemotePause
                | Step(_)
                | Select(..)
                | Volume(_)
                | Toggle
                | Tune(_)
                | Restore(..)
                | List(_, true)
        ) && self.plugin_fade.take().is_some()
        {
            p.set_volume(self.ui.volume);
        }
        #[cfg(target_os = "macos")]
        if matches!(&command, Stop | Tune(_) | Snapshot(_)) {
            if self.server.take().is_some()
                && let Some(i) = self.queue.current()
            {
                self.ui.title = self.tracks[i].label();
            }
            self.buffering = None;
            self.auto_resume = false;
        }
        #[cfg(target_os = "macos")]
        if self.auto_resume && matches!(&command, Pause | Toggle | RemotePause) {
            self.auto_resume = false;
            return Ok(());
        }
        #[cfg(target_os = "macos")]
        if let Some(job) = &mut self.conversion
            && job.pending.is_some()
        {
            match &command {
                Pause | Toggle => {
                    job.resume = !job.resume;
                    return Ok(());
                }
                Play | RemotePlay => {
                    job.resume = true;
                    return Ok(());
                }
                RemotePause => {
                    job.resume = false;
                    return Ok(());
                }
                _ => {}
            }
        }
        match command {
            Sleep(minutes) => {
                self.ui.sleep = (minutes != 0).then(|| {
                    (
                        std::time::Instant::now() + Duration::from_secs(u64::from(minutes) * 60),
                        minutes,
                    )
                });
            }
            PodcastFeeds(ids) => {
                self.feed_ids = ids;
                if self.ui.episode.is_some() {
                    self.set_episode(self.ui.episode);
                }
            }
            PodcastSpeeds(speeds) => self.ui.podcast_speeds = Arc::new(speeds),
            PodcastFolder(dir) => self.podcast_folder = Some(dir),
            PodcastPositions(saved, played) => {
                self.ui.podcasts = Arc::new(saved);
                self.ui.listened = Arc::new(played);
            }
            MarkPlayed(id, value) => self.ui.mark_played(id, value),
            StreamRow(index) => {
                if self.radio.is_some()
                    && let Some(url) = self.stream_urls.get(index)
                {
                    return self.handle(Tune(url.clone()));
                }
            }
            Tune(url) => {
                self.direct_next = None;
                self.pending_info = None;
                self.isolated = None;
                #[cfg(target_os = "macos")]
                {
                    self.conversion = None;
                    self.ui.clip = None;
                }
                self.tune(url);
            }
            #[cfg(target_os = "macos")]
            AudioTrack(id, index) => {
                if let Some(clip) = &self.ui.clip
                    && self.ui.current == id
                    && (index as usize) < clip.choices.audio.len()
                    && p.status() != Status::Stopped
                {
                    self.audio_language = clip.choices.audio[index as usize].language.clone();
                    if index == clip.index {
                        return Ok(());
                    }
                    let paused = p.status() == Status::Paused;
                    self.resume = Some(self.session.position());
                    self.start_track(0., Some(index), None)?;
                    if paused {
                        self.session.player().pause();
                    }
                }
            }
            #[cfg(not(target_os = "macos"))]
            AudioTrack(id, index) => {
                if self.ui.current == id
                    && p.status() != Status::Stopped
                    && self.queue.current().is_some_and(|i| {
                        self.tracks[i].id == id && crate::list::movie(&self.tracks[i].track.path)
                    })
                {
                    let paused = p.status() == Status::Paused;
                    self.resume = Some(self.session.position());
                    self.start_track(0., Some(index), None)?;
                    if paused {
                        self.session.player().pause();
                    }
                }
            }
            Snapshot(reply) => {
                self.remember_episode();
                #[cfg(target_os = "macos")]
                {
                    self.conversion = None;
                }
                let order = if self.ui.shuffle {
                    self.queue.order().to_vec()
                } else {
                    vec![]
                };
                let mut state = self.ui.clone();
                if state.station.take().is_some() {
                    state.position = self.resume.unwrap_or(0.);
                }
                let _ = reply.send((state, order));
            }
            Effects(sound) => self.sound(sound),
            CycleVisual => self.ui.sound.visual = self.ui.sound.visual.next(),
            #[cfg(target_os = "macos")]
            Route(_) => unreachable!(),
            Output(id) => {
                if let Err(e) = self.switch_output(id) {
                    self.ui.error = Some(format!("Output unavailable: {e}"));
                }
            }
            Presets(list) => self.presets = list,
            AutoEq => {
                self.ui.auto_eq = !self.ui.auto_eq;
                if p.status() != Status::Stopped {
                    self.apply_auto_eq()?;
                }
            }
            #[cfg(target_os = "macos")]
            PluginGain(active) => self
                .session
                .set_gain_preparation(active.then_some(crate::plugins::gain::request)),
            #[cfg(target_os = "macos")]
            PluginStopAfter(v) => {
                if self.stop_after != v {
                    self.stop_after = v;
                    self.session.cancel_preload();
                }
            }
            #[cfg(target_os = "macos")]
            PluginFade => {
                if p.status() == Status::Playing
                    && self.ui.sound.output_mode != OutputMode::BitPerfect
                {
                    self.plugin_fade = Some(std::time::Instant::now());
                }
            }
            Manual => {
                self.ui.manual ^= true;
                self.session.cancel_preload();
            }
            Configure(s) => {
                #[cfg(target_os = "macos")]
                {
                    self.audio_language = s.languages.audio.clone();
                }
                if self.ui.manual != s.manual {
                    self.handle(Manual)?;
                }
                self.ui.auto_eq = s.auto_eq;
                self.sound(s.sound);
                self.handle(Volume(s.volume))?;
                self.handle(Balance(s.balance))?;
                if self.ui.shuffle != s.shuffle {
                    self.handle(Shuffle)?;
                }
                self.ui.repeat = s.repeat;
                self.ui.repeat_one = s.repeat && s.repeat_one;
                self.queue.repeat = s.repeat;
                if self.ui.eq != s.eq {
                    self.handle(Eq)?;
                }
                self.handle(Gains(s.gains))?;
            }
            Gains(gains) => {
                for (i, gain) in gains.into_iter().enumerate() {
                    self.handle(Gain(i, gain))?;
                }
            }
            Restore(rows, i, position, order) => {
                self.ui.current = rows[i].id;
                self.handle(List(rows, false))?;
                if !order.is_empty() {
                    self.queue.restore_shuffle(order);
                }
                self.resume = Some(position);
            }
            List(rows, replace) => {
                let previous = self.queue.current().unwrap_or(0);
                let current = rows.iter().position(|r| r.id == self.ui.current);
                self.tracks = rows;
                if self.ui.station.is_some() && !replace {
                    if current.is_none() {
                        self.resume = None;
                    }
                    self.sync(current.unwrap_or(0), false);
                    self.ui.current = self.queue.current().map_or(0, |i| self.tracks[i].id);
                    return Ok(());
                }
                if current.is_none() || replace {
                    self.pending_info = None;
                    self.isolated = None;
                    self.close_radio();
                    #[cfg(target_os = "macos")]
                    {
                        self.server = None;
                        self.auto_resume = false;
                        self.buffering = None;
                        self.conversion = None;
                    }
                    self.resume = None;
                    self.session.player().stop();
                    self.session.tick(0.);
                    self.ui.channels = 0;
                    self.ui.rate = 0;
                    self.ui.bitrate = 0;
                }
                let i = current.unwrap_or(previous.min(self.tracks.len().saturating_sub(1)));
                self.sync(
                    if replace && self.ui.shuffle {
                        usize::MAX
                    } else if replace {
                        0
                    } else {
                        i
                    },
                    replace,
                );
                if let Some(i) = self.queue.current() {
                    self.ui.current = self.tracks[i].id;
                    self.ui.title = format!("{}. {}", i + 1, self.tracks[i].label());
                    if replace {
                        self.start(0.)?;
                    }
                } else {
                    self.ui.current = 0;
                    self.ui.title = State::default().title;
                }
            }
            RemotePlay
                if p.status() != Status::Playing
                    && (!self.tracks.is_empty() || self.ui.station.is_some()) =>
            {
                self.handle(Play)?
            }
            RemotePause if p.status() == Status::Playing => {
                p.pause();
            }
            Toggle if !self.tracks.is_empty() || self.ui.station.is_some() => {
                let action = if p.status() == Status::Stopped {
                    Play
                } else {
                    Pause
                };
                self.handle(action)?;
            }
            RemotePlay | RemotePause | Toggle => {}
            Mute => {
                let volume = if self.ui.volume > 0. {
                    self.before_mute = Some(self.ui.volume);
                    0.
                } else {
                    self.before_mute.take().unwrap_or(0.7)
                };
                self.handle(Volume(volume))?;
            }
            Play if p.status() == Status::Paused => {
                p.play();
            }
            Play if self.ui.station.is_some() => {}
            Play => self.start(0.)?,
            Pause if p.status() == Status::Playing => {
                p.pause();
            }
            Pause if p.status() == Status::Paused => {
                p.play();
            }
            Pause => {}
            #[cfg(target_os = "macos")]
            ReleaseDisc(done) => {
                self.handle(Stop)?;
                self.session.tick(0.);
                let _ = done.send(());
            }
            Stop => {
                self.ui.sleep = None;
                self.pending_info = None;
                self.isolated = None;
                #[cfg(target_os = "macos")]
                if self.conversion.take().is_some()
                    && let Some(i) = self.queue.current()
                {
                    self.ui.title = self.tracks[i].label();
                }
                p.stop();
                if self.ui.station.is_none() {
                    self.resume = None;
                }
                self.close_radio();
            }
            Select(i, _) if i < self.tracks.len() => {
                self.resume = None;
                self.queue.select(i);
                self.start_track(0., None, prepared)?;
            }
            Select(..) => {}
            Step(back) if self.radio.is_some() => {
                let count = self.stream_urls.len();
                if count <= 1 {
                    return Ok(());
                }
                let i = (self.ui.stream_index + if back { count - 1 } else { 1 }) % count;
                self.handle(StreamRow(i))?;
            }
            Step(back) => {
                self.resume = None;
                if self.queue.advance(back, 1., seed()).is_some() {
                    self.start(0.)?
                }
            }
            Scrub(track, _) if track != self.ui.current => {}
            Scrub(_, fraction) | Seek(fraction) if self.radio.is_some() => {
                self.seek_stream(fraction)
            }
            Scrub(_, fraction) | Seek(fraction)
                if self.ui.station.is_none()
                    && self.session.player().status() != Status::Stopped =>
            {
                let pos = fraction.clamp(0., 1.) * self.ui.duration;
                #[cfg(target_os = "macos")]
                if let Some(job) = &mut self.conversion {
                    if job.pending.is_none() {
                        job.resume = p.status() == Status::Playing;
                    }
                    job.pending = Some(pos.min((self.ui.duration - 0.001).max(0.)));
                    return Ok(());
                }
                self.session.seek(pos)?;
            }
            Scrub(..) | Seek(_) => {}
            Volume(v) => {
                p.set_volume(v);
                self.ui.volume = p.volume();
                if self.ui.sound.output_mode == OutputMode::BitPerfect
                    && p.volume() != 1.
                    && p.status() != Status::Stopped
                {
                    self.handle(Stop)?;
                    self.ui.error = Some("Bit-perfect stopped after volume change".into());
                }
            }
            Balance(v) => {
                self.ui.balance = v.clamp(-1., 1.);
                p.set_balance(self.ui.balance);
            }
            Shuffle => {
                self.ui.shuffle = !self.ui.shuffle;
                self.sync(self.queue.current().unwrap_or(0), true);
            }
            Repeat | CycleRepeat => {
                self.ui.repeat_one =
                    matches!(command, CycleRepeat) && self.ui.repeat && !self.ui.repeat_one;
                self.ui.repeat = !self.ui.repeat || self.ui.repeat_one;
                self.queue.repeat = self.ui.repeat;
            }
            Eq => {
                self.ui.eq = !self.ui.eq;
                p.enable_eq(self.ui.eq);
            }
            Gain(i, gain) => {
                if let Some(slot) = self.ui.gains.get_mut(i) {
                    *slot = gain.clamp(-12., 12.);
                    if i == 0 {
                        p.set_preamp(*slot)
                    } else {
                        p.set_eq_band(i - 1, *slot)
                    }
                }
            }
        }
        let changed = next != self.next_id();
        if changed || self.ui.manual || self.stop_after {
            self.direct_next = None;
        }
        if changed {
            self.session.cancel_preload();
        }
        Ok(())
    }

    // Prepare only the decoder. Never change the device clock under a playing track.
    fn prepare_direct_next(&mut self) -> Result<()> {
        let Some(index) = self.next_row() else {
            return Ok(());
        };
        let row = self.tracks[index].clone();
        if !row.local() || row.song.is_some() || !crate::list::can_preload(&row.track.path) {
            return Ok(());
        }
        let prepare = self.session.prepare_track(row.track.clone());
        let (tx, ready) = mpsc::channel();
        let cancel = Arc::<AtomicBool>::default();
        let flag = cancel.clone();
        let job = Box::new(move || {
            if let Ok(track) = prepare(&flag) {
                let _ = tx.send(track);
            }
        });
        if self.dispatch_open(job)?.is_none() {
            self.direct_next = Some(DirectNext { row, ready, cancel });
        }
        Ok(())
    }

    fn tick(&mut self) -> Result<()> {
        if self
            .ui
            .sleep
            .is_some_and(|(deadline, _)| std::time::Instant::now() >= deadline)
        {
            self.handle(Command::Stop)?;
        }
        if self.output.as_ref().is_some_and(playback::Output::failed) {
            self.output = None;
            return Err("Audio output lost. Check the device and restart playback.".into());
        }
        if let Some(rx) = self.pending_info.take() {
            match rx.try_recv() {
                Ok(info) => {
                    self.audio_info(info);
                    self.apply_auto_eq()?;
                }
                Err(mpsc::TryRecvError::Empty) => self.pending_info = Some(rx),
                Err(mpsc::TryRecvError::Disconnected) => {}
            }
        }
        #[cfg(target_os = "macos")]
        if let Some(job) = &mut self.render
            && job.waiting()
        {
            if job.poll()?.is_some() {
                self.start(0.)?;
            }
            return Ok(());
        }
        #[cfg(target_os = "macos")]
        if let Some(start) = self.plugin_fade {
            let fraction = start.elapsed().as_secs_f32() / 2.;
            if fraction >= 1. {
                return self.handle(Command::Stop);
            }
            self.session
                .player()
                .set_volume(self.ui.volume * (1. - fraction));
        }
        #[cfg(target_os = "macos")]
        if let Some(job) = &mut self.server {
            use rodio::Source;
            let Some(stream) = job.poll()? else {
                return Ok(());
            };
            self.server = None;
            self.ensure_output(Some((stream.channels(), stream.sample_rate())))?;
            let i = self.queue.current().ok_or("Missing server track")?;
            self.buffering = Some(stream.buffering.clone());
            self.ui.rate = stream.sample_rate().get() / 1000;
            self.ui.channels = stream.channels().get() as u8;
            self.ui.title = format!("{}. {}", i + 1, self.tracks[i].label());
            self.session.load(
                self.output.as_ref().unwrap().mixer(),
                Box::new(stream),
                false,
                0.,
            )?;
            if let Some(pos) = self.resume.take()
                && pos > 0.
                && pos < self.session.player().duration()
            {
                self.session.seek(pos)?
            }
        }
        #[cfg(target_os = "macos")]
        if let Some(buffer) = &self.buffering
            && let Some(i) = self.queue.current()
        {
            let player = self.session.player();
            if buffer.stalled() && player.status() == Status::Playing {
                self.auto_resume = true;
                player.pause();
                self.ui.title = format!("Buffering - {}", self.tracks[i].label());
            } else if !buffer.stalled() && self.auto_resume {
                self.auto_resume = false;
                if player.status() == Status::Paused {
                    player.play();
                }
                self.ui.title = format!("{}. {}", i + 1, self.tracks[i].label());
            }
        }
        #[cfg(target_os = "macos")]
        if let Some(job) = &mut self.conversion {
            job.check()?;
            let i = self.queue.current().ok_or("Missing movie row")?;
            let track = &self.tracks[i].track;
            let duration = job.window.duration();
            if duration > 0. && track.start >= duration {
                return Err("Movie start exceeds duration".into());
            }
            if job.initial
                && duration > 0.
                && self.resume.is_some_and(|p| track.start + p >= duration)
            {
                self.resume = None;
            }
            let position = if job.initial {
                self.resume.unwrap_or_default()
            } else {
                job.pending.unwrap_or_else(|| self.session.position())
            };
            let pos = track.start + position;
            job.request(pos);
            if job.initial {
                if !job.ready(pos) {
                    self.ui.title = format!("Buffering - {}", self.tracks[i].label());
                    return Ok(());
                }
                self.start(0.)?;
            } else if pos < duration && !job.ready(pos) {
                if job.pending.is_none() {
                    job.pending = Some(position);
                    job.resume = self.session.player().status() == Status::Playing;
                }
                self.session.player().pause();
                self.session.tick(0.);
                self.ui.title = format!("Buffering - {}", self.tracks[i].label());
                return Ok(());
            } else if let Some(target) = job.pending.take() {
                self.session.seek(target)?;
                if job.resume {
                    self.session.player().play();
                }
                self.ui.title = format!("{}. {}", i + 1, track.display_name());
            }
        }
        if self.radio.is_some() {
            return self.tick_radio();
        }
        self.session.tick(self.overlap());
        while let Some(e) = self.session.player().poll_event() {
            if let Event::Finished { id, overlap } = e
                && id == self.session.player().track().id
            {
                self.finish_episode();
                if !self.stop_after
                    && !self.ui.manual
                    && let Some(i) = if self.ui.repeat_one {
                        self.queue.current()
                    } else {
                        self.queue.advance(false, 1., seed())
                    }
                {
                    let prepared = self
                        .direct_next
                        .take()
                        .filter(|next| Arc::ptr_eq(&next.row, &self.tracks[i]))
                        .and_then(|next| next.ready.try_recv().ok());
                    if prepared.is_some() {
                        self.pending_info = None;
                        self.isolated = None;
                    }
                    self.start_track(overlap, None, prepared)?;
                } else {
                    self.session.player().stop();
                    self.session.tick(0.);
                }
            }
        }
        if self.session.player().status() == Status::Stopped {
            self.direct_next = None;
            self.isolated = None;
            if self.follows_rate() {
                self.output = None;
            }
        }
        if self.ui.sound.output_mode == OutputMode::BitPerfect
            && self.direct_next.is_none()
            && !self.stop_after
            && !self.ui.manual
            && self.session.player().status() == Status::Playing
            && (0.0..=1.0).contains(&(self.session.player().duration() - self.session.position()))
            && self.session.player().duration() > 0.
        {
            let _ = self.prepare_direct_next();
        }
        if !self.follows_rate()
            && self.isolated.is_none()
            && !self.stop_after
            && !self.ui.manual
            && self.ui.sound.crossfade == 0.
            && let Some(i) = self.next_row()
            && self.session.player().status() == Status::Playing
            && self.tracks[i].local()
            && crate::list::can_preload(&self.tracks[i].track.path)
            && let Err(error) = self.session.prepare_next(&self.tracks[i].track)
        {
            eprintln!("Could not preload next track: {error}");
        }
        Ok(())
    }
}

impl Audio {
    // No decoder queue: a busy worker must never accept a superseded click.
    fn dispatch_open(&mut self, mut job: OpenJob) -> Result<Option<OpenJob>> {
        for slot in &mut self.opening {
            if let Some(worker) = slot {
                match worker.try_send(job) {
                    Ok(()) => return Ok(None),
                    Err(mpsc::TrySendError::Full(unsent)) => {
                        job = unsent;
                        continue;
                    }
                    Err(mpsc::TrySendError::Disconnected(unsent)) => job = unsent,
                }
            }
            let (tx, rx) = mpsc::sync_channel::<OpenJob>(0);
            std::thread::Builder::new().spawn(move || {
                job();
                for open in rx {
                    open();
                }
            })?;
            *slot = Some(tx);
            return Ok(None);
        }
        Ok(Some(job))
    }

    fn select_latest(
        &mut self,
        index: &mut usize,
        mut rows: Option<Rows>,
        rx: &mpsc::Receiver<Command>,
        pending: &mut Option<Command>,
    ) -> Result<()> {
        loop {
            (*index, *pending) = latest_selection(*index, rx, &mut rows);
            if let Some(replacement) = rows.take() {
                // Every library row is new. Avoid inserting into the old shuffle history.
                self.queue = Queue::default();
                self.queue.repeat = self.ui.repeat;
                self.handle(Command::List(replacement, false))?;
            }
            if matches!(pending, Some(Command::Stop)) {
                return self.handle(pending.take().unwrap());
            }
            let Some(row) = self.tracks.get(*index) else {
                return Ok(());
            };
            if !row.local() || row.song.is_some() || !crate::list::can_preload(&row.track.path) {
                return self.handle(Command::Select(*index, None));
            }

            let cancelled = Arc::new(AtomicBool::new(false));
            let flag = cancelled.clone();
            let (tx, ready) = mpsc::channel();
            let reply = tx.clone();
            let prepare = self.session.prepare_track(row.track.clone());
            let mut info = None;
            let lookup = row.audio_info.is_none().then(|| {
                let (tx, rx) = mpsc::channel();
                info = Some(rx);
                (tx, row.track.path.clone())
            });
            let job = Box::new(move || {
                let source = prepare(&flag).map_err(|err| err.to_string());
                let opened = source.is_ok();
                // Library rows lack format details. Hand off the audio before reading tags.
                if reply.send(source).is_ok()
                    && opened
                    && !flag.load(Ordering::Relaxed)
                    && let Some((tx, path)) = lookup
                    && let Some(tags) = File::open(path).ok().and_then(|f| metadata::read(f, false))
                {
                    let _ = tx.send(tags);
                }
            });
            // A saturated pool cannot safely interrupt an OS call. Replace a child instead.
            self.isolated = None;
            let isolated = if self.dispatch_open(job)?.is_some() {
                #[cfg(all(test, target_os = "macos"))]
                let exe = crate::offline::test_app().join("Contents/MacOS/YarixAmp");
                #[cfg(all(test, not(target_os = "macos")))]
                let exe = std::env::current_exe()?
                    .ancestors()
                    .find(|dir| dir.ends_with("deps") || dir.ends_with("build"))
                    .and_then(|dir| dir.parent())
                    .ok_or("Cannot locate Cargo profile directory for the desktop decoder")?
                    .join(format!("yarixamp-desktop{}", std::env::consts::EXE_SUFFIX));
                #[cfg(not(test))]
                let exe = std::env::current_exe()?;
                Some(playback::isolated::start(
                    &self.session,
                    &exe,
                    self.tracks[*index].track.clone(),
                    tx,
                )?)
            } else {
                drop(tx);
                None
            };
            if !self.follows_rate()
                && let Err(error) = self.ensure_output(None)
            {
                cancelled.store(true, Ordering::Relaxed);
                return Err(error);
            }
            loop {
                let result = ready.recv_timeout(Duration::from_millis(1));
                if pending.is_none() {
                    *pending = rx.try_recv().ok();
                }
                if matches!(pending, Some(Command::Select(..) | Command::Stop)) {
                    cancelled.store(true, Ordering::Relaxed);
                }
                match pending {
                    Some(Command::Select(i, replacement)) => {
                        *index = *i;
                        rows = replacement.take();
                        break;
                    }
                    Some(Command::Stop) => return self.handle(pending.take().unwrap()),
                    _ => {}
                }
                match result {
                    Ok(source) => {
                        let source = source?;
                        // Device negotiation may take longer than a click. Check again before
                        // publishing any samples from a selection superseded during that wait.
                        if self.follows_rate()
                            && self.radio.is_none()
                            && pending.is_none()
                            && self
                                .output
                                .as_ref()
                                .is_none_or(|o| o.rate() != source.format().1)
                        {
                            self.ensure_output(Some(source.format()))?;
                            *pending = rx.try_recv().ok();
                            match pending {
                                Some(Command::Select(i, replacement)) => {
                                    *index = *i;
                                    rows = replacement.take();
                                    break;
                                }
                                Some(Command::Stop) => return self.handle(pending.take().unwrap()),
                                _ => {}
                            }
                        }
                        self.isolated = isolated;
                        self.pending_info = info;
                        return self.handle_prepared(Command::Select(*index, None), Some(source));
                    }
                    Err(mpsc::RecvTimeoutError::Disconnected) => {
                        return Err("Decoder stopped".into());
                    }
                    Err(mpsc::RecvTimeoutError::Timeout) => {}
                }
            }
        }
    }
}

// Only adjacent row requests supersede each other. Keep transport and list edits ordered.
fn latest_selection(
    mut index: usize,
    rx: &mpsc::Receiver<Command>,
    rows: &mut Option<Rows>,
) -> (usize, Option<Command>) {
    while let Ok(next) = rx.try_recv() {
        match next {
            Command::Select(i, replacement) => {
                index = i;
                if replacement.is_some() {
                    *rows = replacement;
                }
            }
            other => return (index, Some(other)),
        }
    }
    (index, None)
}

#[test]
#[ignore = "Requires a pinned device and two silent stereo WAVs at different rates"]
fn direct_rate_switches() -> Result<()> {
    let id = std::env::var("YARIXAMP_TEST_OUTPUT")?;
    assert!(!id.is_empty());
    let paths = std::env::var_os("YARIXAMP_SWITCH_AUDIO").unwrap();
    let rows = crate::list::load(std::env::split_paths(&paths).collect())?;
    assert_eq!(rows.len(), 2);
    let mut rates = vec![];
    for row in &rows {
        let mut source = row.track.decode()?;
        rates.push(source.sample_rate());
        assert_eq!(source.channels().get(), 2);
        assert!(source.all(|s| s == 0.));
    }
    assert_ne!(rates[0], rates[1]);
    for output_mode in [OutputMode::Follow, OutputMode::BitPerfect] {
        println!("{output_mode:?}");
        let mut a = Audio::default();
        a.handle(Command::Output(Some(id.clone())))?;
        a.handle(Command::Effects(Sound {
            output_mode,
            ..Sound::default()
        }))?;
        a.handle(Command::Volume(1.))?;
        let same = crate::list::load(vec![rows[0].track.path.clone(); 2])?;
        assert_eq!(same.len(), 2);
        a.handle(Command::List(same.into(), false))?;
        println!("Same rate");
        exercise_switches(&mut a, &[rates[0]; 2])?;
        a.handle(Command::Stop)?;
        a.tick()?;
        a.handle(Command::List(rows.clone().into(), false))?;
        println!("Alternating rates");
        exercise_switches(&mut a, &rates)?;
        if output_mode == OutputMode::BitPerfect {
            // A newer click during clock negotiation must not briefly play the discarded row.
            let (tx, rx) = mpsc::channel();
            let sender = std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(30));
                let _ = tx.send(Command::Select(0, None));
            });
            let mut index = 1;
            a.select_latest(&mut index, None, &rx, &mut None)?;
            sender.join().unwrap();
            if index == 0 {
                assert_eq!(a.ui.current, a.tracks[0].id);
            } else {
                assert!(rx.try_recv().is_ok());
                a.handle(Command::Select(0, None))?;
            }
            let timeout = std::time::Instant::now()
                + Duration::from_secs_f64(a.session.player().duration() + 3.);
            let mut primed = false;
            while a.ui.current == a.tracks[0].id {
                assert!(std::time::Instant::now() < timeout);
                a.tick()?;
                primed |= a.direct_next.is_some();
                std::thread::sleep(a.session.poll_interval(Duration::from_millis(33)));
            }
            assert!(primed);
            assert_eq!(a.ui.current, a.tracks[1].id);
            assert_eq!(a.output.as_ref().unwrap().rate(), rates[1]);
        }
        a.handle(Command::Select(1, None))?;
        a.handle(Command::Pause)?;
        a.tick()?;
        assert_eq!(a.session.player().status(), Status::Paused);
        #[cfg(target_os = "macos")]
        {
            a.handle(Command::Route(2))?;
            assert!(a.ui.error.is_some());
        }
        #[cfg(not(target_os = "macos"))]
        a.handle(Command::Stop)?;
        a.tick()?;
        assert_eq!(a.session.player().status(), Status::Stopped);
        assert!(a.output.is_none());
    }
    Ok(())
}

#[cfg(test)]
fn exercise_switches(a: &mut Audio, rates: &[std::num::NonZeroU32]) -> Result<()> {
    let mut times = vec![];
    for n in 0..31 {
        std::thread::sleep(Duration::from_millis(45 + (n * 17 % 37) as u64));
        let i = n % a.tracks.len();
        let start = std::time::Instant::now();
        let (tx, rx) = mpsc::channel();
        if !rates.is_empty() {
            for j in 1..=7 {
                tx.send(Command::Select((1 - i + j) % a.tracks.len(), None))
                    .unwrap();
            }
        }
        let mut index = if rates.is_empty() { i } else { 1 - i };
        a.select_latest(&mut index, None, &rx, &mut None)?;
        assert_eq!(a.ui.current, a.tracks[i].id);
        if let Some(&expected) = rates.get(i) {
            assert_eq!(a.output.as_ref().unwrap().rate(), expected);
        }
        while a.session.position() == 0. {
            assert!(start.elapsed() < Duration::from_secs(2));
            std::thread::sleep(Duration::from_micros(100));
        }
        let ms = start.elapsed().as_secs_f64() * 1000.;
        if n == 0 {
            println!(
                "Cold start {ms:.2} ms, {:?}",
                a.output.as_ref().unwrap().rate()
            );
        } else {
            times.push(ms);
        }
    }
    times.sort_by(f64::total_cmp);
    println!(
        "30 switches to first mixer progress, ms: median {:.2}, p95 {:.2}, max {:.2}",
        (times[14] + times[15]) / 2.,
        times[28],
        times[29]
    );

    Ok(())
}

#[test]
#[ignore = "Requires an audio output and at least two silent local tracks"]
fn switch_on_device() -> Result<()> {
    let paths = std::env::var_os("YARIXAMP_SWITCH_AUDIO").unwrap();
    let rows = crate::list::load(std::env::split_paths(&paths).collect())?;
    assert!(rows.len() >= 2);
    let mut a = Audio::default();
    a.handle(Command::Volume(0.))?;
    a.handle(Command::List(rows.into(), false))?;
    let rounds = std::env::var("YARIXAMP_SWITCH_ROUNDS").map_or(1, |s| s.parse::<usize>().unwrap());
    assert!(rounds > 0);
    for _ in 0..rounds {
        exercise_switches(&mut a, &[])?;
    }
    // Keep the entire pool blocked through playback, seek, replacement and Stop.
    type Gate = (
        usize,
        mpsc::Sender<Command>,
        mpsc::Receiver<()>,
        mpsc::Sender<bool>,
    );
    static GATES: std::sync::Mutex<Vec<Gate>> = std::sync::Mutex::new(Vec::new());
    a.session.set_gain_preparation(Some(|_, _, cancelled| {
        let gate = GATES.lock().unwrap().pop();
        if let Some((next, tx, wait, ack)) = gate {
            tx.send(Command::Select(next, None)).unwrap();
            wait.recv_timeout(Duration::from_secs(2)).unwrap();
            ack.send(cancelled.unwrap().load(Ordering::Relaxed))
                .unwrap();
        }
    }));
    let (tx, rx) = mpsc::channel();
    let mut releases = Vec::new();
    let (ack, cancelled) = mpsc::channel();
    let last = 4 % a.tracks.len();
    for i in (1..=4).rev() {
        let (release, wait) = mpsc::channel();
        GATES
            .lock()
            .unwrap()
            .push((i % a.tracks.len(), tx.clone(), wait, ack.clone()));
        releases.push(release);
    }
    let mut index = 0;
    let start = std::time::Instant::now();
    a.select_latest(&mut index, None, &rx, &mut None)?;
    assert_eq!(index, last);
    while a.session.position() == 0. {
        assert!(start.elapsed() < Duration::from_secs(2));
        std::thread::sleep(Duration::from_micros(100));
    }
    println!(
        "Fifth selection with four blocked loads: {:?}",
        start.elapsed()
    );
    assert!(a.isolated.is_some());
    a.session.seek(1.)?;
    std::thread::sleep(Duration::from_millis(100));
    assert!(a.session.position() > 1.);
    for i in 1..=3 {
        index = i % a.tracks.len();
        let start = std::time::Instant::now();
        a.select_latest(&mut index, None, &rx, &mut None)?;
        assert!(a.isolated.is_some());
        assert_eq!(a.ui.current, a.tracks[index].id);
        while a.session.position() == 0. {
            assert!(start.elapsed() < Duration::from_secs(2));
            std::thread::sleep(Duration::from_micros(100));
        }
        println!("Isolated replacement: {:?}", start.elapsed());
    }
    a.handle(Command::Stop)?;
    assert!(a.isolated.is_none());
    for release in releases {
        release
            .send(())
            .expect("replacement waited for a blocked decoder");
    }
    for _ in 0..4 {
        assert!(cancelled.recv_timeout(Duration::from_secs(2)).unwrap());
    }
    assert_eq!(a.ui.current, a.tracks[index].id);
    Ok(())
}

#[test]
fn blocked_opens_reuse_the_reserve_without_growing_a_queue() -> Result<()> {
    let mut audio = Audio::default();
    let (tx, started) = mpsc::channel();
    let mut releases = Vec::new();
    for _ in 0..4 {
        let (release, wait) = mpsc::channel();
        let tx = tx.clone();
        let job = Box::new(move || {
            tx.send(std::thread::current().id()).unwrap();
            let _ = wait.recv_timeout(Duration::from_secs(5));
        });
        assert!(audio.dispatch_open(job)?.is_none());
        releases.push(release);
    }
    let mut ids = Vec::new();
    for _ in 0..4 {
        ids.push(started.recv_timeout(Duration::from_secs(2))?);
    }
    for _ in 0..100 {
        let tx = tx.clone();
        let stale = Box::new(move || tx.send(std::thread::current().id()).unwrap());
        assert!(audio.dispatch_open(stale)?.is_some());
    }
    releases.pop().unwrap().send(())?;
    let deadline = std::time::Instant::now() + Duration::from_secs(2);
    let mut latest: OpenJob = Box::new(move || tx.send(std::thread::current().id()).unwrap());
    while let Some(job) = audio.dispatch_open(latest)? {
        assert!(std::time::Instant::now() < deadline);
        latest = job;
        std::thread::yield_now();
    }
    assert!(ids.contains(&started.recv_timeout(Duration::from_secs(2))?));
    Ok(())
}

#[test]
fn rapid_selection_preserves_command_order() {
    let (tx, rx) = mpsc::channel();
    for c in [
        Command::Select(2, None),
        Command::Select(3, None),
        Command::Stop,
        Command::Select(4, None),
    ] {
        tx.send(c).unwrap();
    }
    assert!(matches!(
        latest_selection(1, &rx, &mut None),
        (3, Some(Command::Stop))
    ));
    assert!(matches!(rx.try_recv(), Ok(Command::Select(4, None))));
    assert!(matches!(latest_selection(5, &rx, &mut None), (5, None)));

    let mut audio = Audio::default();
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../scripts/fixtures/tone.flac"
    );
    let first: Rows = crate::list::load(vec![path.into()]).unwrap().into();
    let latest: Rows = crate::list::load(vec![path.into(), path.into()])
        .unwrap()
        .into();
    let mut index = 0;
    let (tags, rx_info) = mpsc::channel();
    audio.pending_info = Some(rx_info);
    tx.send(Command::Select(0, Some(latest.clone()))).unwrap();
    tx.send(Command::Select(1, None)).unwrap();
    tx.send(Command::Stop).unwrap();
    audio
        .select_latest(&mut index, Some(first), &rx, &mut None)
        .unwrap();
    assert!(audio.output.is_none());
    assert!(audio.opening.iter().all(Option::is_none));
    assert_eq!(index, 1);
    assert!(Arc::ptr_eq(&audio.tracks, &latest));
    assert!(tags.send(metadata::Metadata::default()).is_err());
}

pub fn spawn(proxy: EventLoopProxy<Message>) -> mpsc::Sender<Command> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let mut a = Audio::default();
        a.session.enable_scope();
        a.session.player().set_volume(a.ui.volume);
        let mut pending = None;
        loop {
            #[cfg(target_os = "macos")]
            let converting = a.render.as_ref().is_some_and(|j| j.waiting())
                || a.auto_resume
                || a.server.is_some()
                || a.conversion
                    .as_ref()
                    .is_some_and(|j| j.initial || j.pending.is_some());
            #[cfg(not(target_os = "macos"))]
            let converting = false;
            let cmd = if pending.is_some() {
                pending.take()
            } else if converting || a.ui.status == Status::Playing || a.ui.station.is_some() {
                let interval = if a.ui.status == Status::Paused {
                    Duration::from_millis(250)
                } else {
                    a.session.poll_interval(Duration::from_millis(33))
                };
                match rx.recv_timeout(interval) {
                    Ok(c) => Some(c),
                    Err(mpsc::RecvTimeoutError::Timeout) => None,
                    Err(_) => break,
                }
            } else if a.ui.sleep.is_some() || (a.follows_rate() && a.output.is_some()) {
                // Paused exclusive streams still hold the device and can be unplugged.
                let poll_device = a.follows_rate() && a.output.is_some();
                let timeout = a.ui.sleep.map_or(Duration::MAX, |(deadline, _)| {
                    deadline.saturating_duration_since(std::time::Instant::now())
                });
                let interval = if poll_device {
                    timeout.min(Duration::from_millis(250))
                } else {
                    timeout
                };
                match rx.recv_timeout(interval) {
                    Ok(c) => Some(c),
                    Err(mpsc::RecvTimeoutError::Timeout)
                        if interval == timeout
                            || a.output.as_ref().is_some_and(playback::Output::failed) =>
                    {
                        None
                    }
                    Err(mpsc::RecvTimeoutError::Timeout) => continue,
                    Err(_) => break,
                }
            } else {
                match rx.recv() {
                    Ok(c) => Some(c),
                    Err(_) => break,
                }
            };
            #[cfg(feature = "benchmark")]
            let command = match &cmd {
                Some(Command::RemotePause) => "remote-pause",
                Some(Command::Toggle) => "toggle",
                Some(Command::Pause) => "pause",
                Some(_) => "command",
                None => "tick",
            };
            let scrubbed = match &cmd {
                Some(Command::Scrub(_, fraction)) => Some(*fraction),
                _ => None,
            };
            let mut selected = None;
            let result = match cmd {
                Some(Command::Select(mut index, rows)) => {
                    let result = a.select_latest(&mut index, rows, &rx, &mut pending);
                    selected = a.tracks.get(index).map(|row| row.id);
                    result
                }
                Some(c) => a.handle(c),
                None => Ok(()),
            }
            .and_then(|_| a.tick());
            if let Err(err) = result {
                a.direct_next = None;
                a.isolated = None;
                a.close_radio();
                #[cfg(target_os = "macos")]
                {
                    a.server = None;
                    a.buffering = None;
                    a.auto_resume = false;
                    a.render = None;
                    a.conversion = None;
                }
                if a.follows_rate() {
                    a.output = None;
                }
                a.ui.error = Some(err.to_string());
                a.session.player().stop();
                a.session.tick(0.);
            }
            a.ui.playing_row = a
                .queue
                .current()
                .and_then(|i| a.tracks.get(i).map(|row| (i, row.clone())));
            #[cfg(target_os = "macos")]
            {
                a.ui.external = a.session.external();
                a.ui.playlist = a.tracks.clone();
                a.ui.presets = a.presets.clone();
            }
            #[cfg(feature = "benchmark")]
            if a.ui.status != a.session.player().status() {
                eprintln!(
                    "TRANSPORT {:?} {command} {:.3}",
                    a.session.player().status(),
                    a.session.position()
                );
            }
            a.ui.status = a.session.player().status();
            if a.ui.station.is_none() {
                if let (Some(position), Some(i)) = (a.resume, a.queue.current()) {
                    a.ui.duration = a.tracks[i].duration;
                    a.ui.position = position;
                } else {
                    a.ui.duration = a.session.player().duration();
                    a.ui.position = a.session.position();
                }
            }
            #[cfg(target_os = "macos")]
            if let Some(job) = &a.conversion {
                if let Some(pos) = job.pending {
                    a.ui.position = pos;
                }
                if job.initial {
                    a.ui.duration = job.window.duration();
                    a.ui.position = a.resume.unwrap_or_default();
                }
            }
            #[cfg(target_os = "macos")]
            {
                a.ui.scope = a.session.scope();
            }
            a.visualize();
            if a.ui.status == Status::Stopped {
                #[cfg(target_os = "macos")]
                {
                    a.ui.clip = None;
                    if a.conversion.as_ref().is_some_and(|job| !job.initial) {
                        a.conversion = None;
                    }
                }
                a.output = None;
            }
            a.ui.output_hz = a.output.as_ref().map(|o| o.rate().get());
            if proxy
                .send_event(Message::Player(Box::new(a.ui.clone()), scrubbed, selected))
                .is_err()
            {
                break;
            }
        }
    });
    tx
}

#[test]
fn controls_and_queue_without_output() {
    let mut a = Audio::default();
    for cmd in [
        Command::RemotePause,
        Command::RemotePlay,
        Command::Toggle,
        Command::Manual,
        Command::Volume(2.),
        Command::Balance(-2.),
        Command::Gains([3.; 11]),
        Command::Gain(10, 16.),
        Command::Eq,
        Command::Repeat,
        Command::Shuffle,
    ] {
        a.handle(cmd).unwrap();
        a.tick().unwrap();
    }
    assert!(a.output.is_none());
    assert_eq!(a.session.player().volume(), 1.);
    #[cfg(target_os = "macos")]
    {
        a.handle(Command::PluginStopAfter(true)).unwrap();
        a.handle(Command::PluginStopAfter(false)).unwrap();
        assert!(!a.stop_after && a.ui.manual);
        a.handle(Command::PluginFade).unwrap();
        a.plugin_fade = Some(std::time::Instant::now() - Duration::from_secs(3));
        a.tick().unwrap();
        assert!(a.plugin_fade.is_none());
        assert_eq!(a.session.player().volume(), 1.);
        a.handle(Command::Mute).unwrap();
        assert_eq!(a.ui.volume, 0.);
        a.handle(Command::Mute).unwrap();
        assert_eq!(a.ui.volume, 1.);
    }
    assert_eq!(a.ui.balance, -1.);
    assert_eq!(a.ui.gains[..10], [3.; 10]);
    assert_eq!(a.ui.gains[10], 12.);
    assert!(a.ui.manual && a.ui.repeat && a.ui.shuffle && !a.ui.eq);
    assert!(crate::list::load(vec!["https://example.invalid/song.mp3".into()]).is_err());
    assert!(a.output.is_none());
}

#[test]
fn direct_preload_is_discarded_on_reorder() -> Result<()> {
    let mut a = Audio::default();
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/fixtures/tone.flac");
    let mut rows = crate::list::load(vec![path; 3])?;
    a.handle(Command::Effects(Sound {
        output_mode: OutputMode::BitPerfect,
        ..Default::default()
    }))?;
    a.handle(Command::List(rows.clone().into(), false))?;
    a.prepare_direct_next()?;
    let loaded = a.direct_next.as_ref().unwrap();
    let cancelled = loaded.cancel.clone();
    assert_eq!(loaded.row.id, rows[1].id);
    loaded.ready.recv_timeout(Duration::from_secs(3))?;
    assert!(a.output.is_none());
    rows.swap(1, 2);
    a.handle(Command::List(rows.into(), false))?;
    assert!(a.direct_next.is_none() && cancelled.load(Ordering::Relaxed));
    Ok(())
}

#[test]
fn repeat_one_preserves_shuffle_and_preload_target() -> Result<()> {
    let mut a = Audio::default();
    let rows = crate::list::load(vec!["first.wav".into(), "second.wav".into()])?;
    a.handle(Command::List(rows.into(), false))?;
    a.handle(Command::Shuffle)?;
    a.handle(Command::CycleRepeat)?;
    let next = a.next_id();
    assert!(a.ui.repeat && !a.ui.repeat_one);
    assert_ne!(next, Some(a.ui.current));
    a.handle(Command::CycleRepeat)?;
    assert_eq!(a.next_id(), Some(a.ui.current));
    assert!(a.ui.repeat_one);
    a.handle(Command::CycleRepeat)?;
    assert!(!a.ui.repeat && !a.ui.repeat_one);
    assert_eq!(a.next_id(), next);
    Ok(())
}

#[test]
#[ignore = "Requires an audio output and two short silent WAVs"]
fn repeat_one_on_device() -> Result<()> {
    let paths = std::env::var_os("YARIXAMP_SWITCH_AUDIO").unwrap();
    let rows = crate::list::load(std::env::split_paths(&paths).collect())?;
    let mut a = Audio::default();
    a.handle(Command::Volume(0.))?;
    a.handle(Command::List(rows.into(), true))?;
    a.handle(Command::CycleRepeat)?;
    a.handle(Command::CycleRepeat)?;
    for expected in [0, 0, 1] {
        if expected == 1 {
            a.handle(Command::CycleRepeat)?;
        }
        let id = a.session.player().track().id;
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        while a.session.player().track().id == id {
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(10));
            a.tick()?;
        }
        assert_eq!(a.queue.current(), Some(expected));
        assert_eq!(a.session.player().status(), Status::Playing);
    }
    Ok(())
}

#[test]
fn queue_follows_row_identity() {
    let mut a = Audio::default();
    let mut l = crate::list::List::default();
    l.insert(
        crate::list::load(["b.mp3", "a.mp3", "c.mp3"].map(Into::into).into()).unwrap(),
        true,
    );
    a.handle(Command::List(l.rows.clone(), false)).unwrap();
    a.handle(Command::Shuffle).unwrap();
    let current = a.ui.current;
    let next = a.next_id();
    l.sort();
    a.handle(Command::List(l.rows.clone(), false)).unwrap();
    assert_eq!(a.ui.current, current);
    assert_eq!(a.queue.current(), Some(1));
    assert_eq!(a.next_id(), next);
    l.edit(yarixamp_core::queue::Edit::Remove);
    a.handle(Command::List(l.rows, false)).unwrap();
    assert_ne!(a.ui.current, current);
    a.handle(Command::List(Default::default(), false)).unwrap();
    assert_eq!(a.queue.current(), None);
    assert_eq!(a.ui.current, 0);
}

#[test]
fn restore_waits_for_play_and_preserves_shuffle() {
    let mut a = Audio::default();
    let rows: Rows = crate::list::load(["a.wav", "b.wav", "c.wav"].map(Into::into).into())
        .unwrap()
        .into();
    a.handle(Command::Shuffle).unwrap();
    a.handle(Command::Restore(rows.clone(), 1, 12., vec![2, 1, 0]))
        .unwrap();
    a.tick().unwrap();
    assert!(a.output.is_none());
    assert_eq!(a.ui.current, rows[1].id);
    assert_eq!(a.next_id(), Some(rows[0].id));
    assert!(!a.queue.restore_shuffle(vec![0, 0, 1]));
    assert_eq!(a.queue.order(), &[2, 1, 0]);
    assert_eq!(a.resume, Some(12.));
    a.handle(Command::Stop).unwrap();
    assert!(a.resume.is_none());
}

#[test]
#[ignore = "Requires an output device and a local silent recording longer than 45 seconds"]
fn resume_on_device() {
    let file = std::env::var_os("YARIXAMP_SILENT_AUDIO").unwrap();
    let rows = crate::list::load(vec![file.into()]).unwrap();
    assert!(rows[0].duration > 45.);
    let mut a = Audio::default();
    a.handle(Command::Volume(0.)).unwrap();
    a.handle(Command::Restore(rows.into(), 0, 42., vec![]))
        .unwrap();
    a.tick().unwrap();
    assert!(a.output.is_none());
    a.handle(Command::Play).unwrap();
    for _ in 0..50 {
        std::thread::sleep(Duration::from_millis(20));
        a.tick().unwrap();
        if a.session.position() > 42. {
            assert!(a.session.position() < 44.);
            {
                a.handle(Command::RemotePause).unwrap();
                a.handle(Command::RemotePause).unwrap();
                assert_eq!(a.session.player().status(), Status::Paused);
                a.handle(Command::RemotePlay).unwrap();
                a.handle(Command::RemotePlay).unwrap();
                assert_eq!(a.session.player().status(), Status::Playing);
                assert!(a.session.position() > 42.);
                a.ui.duration = a.session.player().duration();
                let id = a.ui.current;
                a.handle(Command::Scrub(id.wrapping_add(1), 0.)).unwrap();
                assert!(a.session.position() > 42.);
                for fraction in [0.25, 0.7, 0.32, 0.1, 0.8] {
                    a.handle(Command::Scrub(id, fraction)).unwrap();
                    a.tick().unwrap();
                    let start = a.session.position();
                    assert!((start - a.ui.duration * fraction).abs() < 0.5);
                    std::thread::sleep(Duration::from_millis(70));
                    assert!(a.session.position() > start);
                }
                a.handle(Command::Toggle).unwrap();
                assert_eq!(a.session.player().status(), Status::Paused);
            }
            return;
        }
    }
    panic!(
        "Expected playback from 42 seconds, got {}",
        a.session.position()
    );
}

#[test]
fn auto_eq_uses_track_tags_and_leaves_unknown_genres_alone() {
    let mut audio = Audio::default();
    let mut info = metadata::Metadata {
        legacy: Some(yarixamp_core::tags::Id3v1 {
            genre_index: 17,
            ..Default::default()
        }),
        ..Default::default()
    };
    assert_eq!(info.genre(), "Rock");
    info.frames.push(("TCON".into(), "(13)".into()));
    assert_eq!(info.genre(), "Pop");
    audio.genre = info.genre().into();
    audio.apply_auto_eq().unwrap();
    assert_eq!(audio.ui.gains, [0.; 11]);
    let preset = Preset {
        name: "Pop".into(),
        preamp_db: 3.,
        bands_db: [-2.; 10],
    };
    let expected = preset.gains();
    audio.handle(Command::Presets(vec![preset].into())).unwrap();
    audio.handle(Command::AutoEq).unwrap();
    audio.apply_auto_eq().unwrap();
    assert_eq!(audio.ui.gains, expected);
    audio.genre.clear();
    audio.apply_auto_eq().unwrap();
    assert_eq!(audio.ui.gains, expected);
    audio.handle(Command::AutoEq).unwrap();
    audio.genre = "Rock".into();
    audio.apply_auto_eq().unwrap();
    assert_eq!(audio.ui.gains, expected);
}

#[cfg(target_os = "macos")]
#[test]
#[ignore = "Requires a local audio device"]
fn server_queue_on_device() -> Result<()> {
    let (_server, row) = crate::remote::tests::playback_fixture();
    let mut a = Audio::default();
    a.handle(Command::Volume(0.))?;
    a.handle(Command::List(vec![row].into(), true))?;
    for _ in 0..300 {
        a.tick()?;
        if a.session.position() > 0.05 {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(a.session.player().status(), Status::Playing);
    assert!(a.session.position() > 0.);
    a.ui.duration = a.session.player().duration();
    a.handle(Command::Seek(0.75))?;
    a.tick()?;
    assert!((8.9..9.5).contains(&a.session.position()));
    a.handle(Command::List(vec![].into(), false))?;
    a.tick()?;
    assert_eq!(a.session.player().status(), Status::Stopped);
    assert!(a.server.is_none() && a.buffering.is_none());
    Ok(())
}
