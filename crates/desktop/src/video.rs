//! Main-thread presentation follows the Rust session's source clock.
use super::*;
use std::{
    ffi::{CString, c_char},
    time::{Duration, Instant},
};
use yarixamp_core::video::{Cue, seek as should_seek, size as movie_size_for_screen, subtitles};
pub mod convert;
mod names;
pub mod probe;
pub mod source;
mod tracks;
use std::path::Path;
use tracks::*;

unsafe extern "C" {
    fn movie_show(path: *const c_char, title: *const c_char);
    fn movie_part(path: *const c_char, advance: bool);
    fn movie_hide(close: bool, exit_full: bool);
    fn movie_fullscreen() -> bool;
    fn movie_toggle();
    fn movie_close() -> bool;
    fn movie_options(aspect: bool, awake: bool, pinned: bool);
    fn movie_state(time: *mut f64, bounds: *mut f64) -> i32;
    fn movie_size(width: f64, height: f64);
    fn movie_sync(time: f64, rate: f32, seek: bool);
    fn movie_caption(text: *const c_char);
    fn movie_subtitle(index: u32) -> u32;
}

pub struct Clip {
    path: PathBuf,
    pub window: Option<std::sync::Arc<convert::Window>>,
    title: CString,
    pub start: f64,
    pub choices: Choices,
    pub index: u32,
    external: Vec<Vec<Cue>>,
}
impl Clip {
    fn subtitle_index(&self, enabled: bool, language: &str) -> usize {
        if !enabled || self.choices.subtitles.is_empty() {
            0
        } else if language.is_empty() {
            1
        } else {
            preferred(&self.choices.subtitles, language).map_or(0, |i| i + 1)
        }
    }

    pub fn new(track: &yarixamp_core::playback::Track, mut choices: Choices, index: u32) -> Self {
        let path = &track.path;
        let mut external = vec![];
        let paths = yarixamp_core::video::subtitle_files(path);
        let mut budget = 8 << 20;
        for file in paths {
            use std::io::Read;
            let mut bytes = vec![];
            if let Ok(f) = std::fs::File::open(&file)
                && f.take(budget + 1).read_to_end(&mut bytes).is_ok()
                && bytes.len() as u64 <= budget
            {
                budget -= bytes.len() as u64;
                let cues = subtitles(&bytes);
                if !cues.is_empty() {
                    choices
                        .subtitles
                        .insert(external.len(), Choice::sidecar(&file, path));
                    external.push(cues);
                }
            }
        }
        Self {
            path: path.clone(),
            window: None,
            title: CString::new(path.file_name().unwrap_or_default().as_encoded_bytes())
                .unwrap_or_default(),
            start: track.start,
            choices,
            index,
            external,
        }
    }
}

#[derive(Default)]
pub struct Screen {
    current: u64,
    part: Option<std::sync::Arc<convert::Part>>,
    queued: Option<std::sync::Arc<convert::Part>>,
    visible: bool,
    pub ready: bool,
    retry: Option<Instant>,
    zoom: Option<f64>,
    last_seek: Option<Instant>,
    subtitle: usize,
    last_cue: Option<usize>,
    pending_subtitle: Option<usize>,
    audio_index: Option<u32>,
}

impl App {
    pub fn refresh_movie_options(&mut self, i: usize) {
        if i == 7 {
            self.video.last_cue = None;
            self.video.pending_subtitle = self.state.clip.as_ref().map(|clip| {
                clip.subtitle_index(self.view.video.captions, &self.view.languages.subtitles)
            });
            unsafe {
                movie_caption(c"".as_ptr());
            }
        }
        if i == 2 && self.view.video.resize {
            self.video.zoom = Some(1.);
        }
        self.update_video();
    }
    // A paused session sends no periodic audio events while AVFoundation
    // asynchronously opens a new fragment or completes a seek.
    pub fn refresh_paused_frame(&mut self, el: &ActiveEventLoop) {
        use winit::event_loop::ControlFlow;
        if let Some(began) = self.video.retry {
            if began.elapsed() > Duration::from_secs(5) {
                self.video.retry = None;
                assert!(!self.smoke, "Paused movie frame timed out");
                return;
            }
            self.update_video();
            let next = Instant::now() + Duration::from_millis(33);
            if self.video.retry.is_some()
                && !matches!(el.control_flow(),ControlFlow::WaitUntil(t) if t<next)
            {
                el.set_control_flow(ControlFlow::WaitUntil(next));
            }
        }
    }
    pub fn update_video(&mut self) {
        let opts = self.view.video;
        let screen = &mut self.video;
        let active = self
            .state
            .clip
            .as_ref()
            .filter(|_| self.state.status != Status::Stopped && self.state.station.is_none());
        let Some(clip) = active else {
            if screen.current != 0 {
                unsafe {
                    movie_hide(opts.close, opts.exit_full);
                }
                menus(None, 0);
                *screen = Screen::default();
            }
            return;
        };
        let absolute = clip.start + self.state.position;
        let part = clip.window.as_ref().and_then(|w| w.part(absolute));
        if clip.window.is_some() && part.is_none() {
            unsafe {
                movie_sync(0., 0., false);
            }
            return;
        }
        if screen.current != self.state.current {
            *screen = Screen {
                current: self.state.current,
                visible: opts.open || screen.visible,
                zoom: opts.resize.then_some(1.),
                pending_subtitle: Some(
                    clip.subtitle_index(opts.captions, &self.view.languages.subtitles),
                ),
                ..Default::default()
            };
            if !screen.visible {
                menus(Some(clip), 0);
                return;
            }
            let file = part
                .as_ref()
                .map_or_else(|| clip.path.clone(), |p| p.path());
            screen.part = part.clone();
            let Ok(path) = CString::new(file.as_os_str().as_encoded_bytes()) else {
                return;
            };
            unsafe {
                movie_caption(c"".as_ptr());
                movie_show(path.as_ptr(), clip.title.as_ptr());
                self.canvas.movie_skin();
            }
        }
        if screen.audio_index != Some(clip.index) {
            screen.audio_index = Some(clip.index);
            menus(Some(clip), screen.subtitle);
        }
        if !screen.visible {
            screen.retry = None;
            return;
        }
        if let (Some(part), Some(window)) = (&part, &clip.window) {
            if screen
                .part
                .as_ref()
                .is_none_or(|old| !std::sync::Arc::ptr_eq(old, part))
            {
                let file = CString::new(part.path().as_os_str().as_encoded_bytes()).unwrap();
                unsafe {
                    movie_part(file.as_ptr(), true);
                }
                screen.part = Some(part.clone());
                screen.queued = None;
                screen.last_seek = None;
                screen.pending_subtitle.get_or_insert(screen.subtitle);
            }
            if screen.queued.is_none()
                && let Some(next) = window.part(part.end)
                && part.end < window.duration()
            {
                let file = CString::new(next.path().as_os_str().as_encoded_bytes()).unwrap();
                unsafe {
                    movie_part(file.as_ptr(), false);
                }
                screen.queued = Some(next);
            }
        }
        let mut time = 0.;
        let mut bounds = [0.; 4];
        let state = unsafe { movie_state(&mut time, bounds.as_mut_ptr()) };
        if state < 0 {
            screen.visible = false;
            unsafe {
                movie_hide(true, true);
            }
            if self.smoke {
                panic!("No video frame");
            }
            return profile::warn("macOS could not display this video.");
        }
        screen.ready = state == 1;
        let [w, h, mw, mh] = bounds;
        if w > 0.
            && h > 0.
            && !unsafe { movie_fullscreen() }
            && let Some(zoom) = screen.zoom.take()
        {
            let size = movie_size_for_screen(w, h, zoom, 19., 58., mw, mh);
            unsafe {
                movie_size(size.width, size.height);
            }
        }
        let base = part.as_ref().map_or(0., |p| p.start);
        let target = absolute - base;
        let playing = self.state.status == Status::Playing;
        let seek = should_seek(time, target, playing)
            && (!playing
                || screen
                    .last_seek
                    .is_none_or(|t| t.elapsed() > Duration::from_millis(400)));
        if !playing && (!screen.ready || seek) {
            screen.retry.get_or_insert_with(Instant::now);
        } else {
            screen.retry = None;
        }
        if let Some(sent) = self.probe.as_ref().and_then(|p| p.paused_seek) {
            assert!(
                sent.elapsed() < Duration::from_secs(8),
                "Paused seek stalled"
            );
            if screen.ready
                && !playing
                && !seek
                && (absolute - self.state.duration * 0.173).abs() < 0.05
            {
                println!(
                    "Paused seek reached {absolute:.3}s in {:.0} ms",
                    sent.elapsed().as_secs_f64() * 1000.
                );
                self.probe = None;
            }
        } else if screen.ready
            && playing
            && let Some(probe) = self.probe.as_mut()
        {
            let (done, jump) = probe.sample(
                time + base,
                absolute,
                self.state.duration,
                seek,
                part.is_some(),
            );
            if let Some(pos) = jump {
                let _ = self.tx.send(Command::Seek(pos));
            }
            if done && part.is_some() {
                probe.paused_seek = Some(Instant::now());
                let _ = self.tx.send(Command::RemotePause);
                for position in [0.28, 0.88, 0.173] {
                    let _ = self.tx.send(Command::Seek(position));
                }
            } else if done {
                self.probe = None;
            }
        }
        if seek {
            screen.last_seek = Some(Instant::now());
        }
        unsafe {
            movie_options(
                opts.aspect,
                opts.awake && movie_fullscreen(),
                self.view.pinned,
            );
            movie_sync(
                target,
                if playing {
                    self.state.sound.speed_percent as f32 / 100.
                } else {
                    0.
                },
                seek,
            );
            if screen.ready
                && let Some(index) = screen.pending_subtitle.take()
            {
                screen.subtitle = index;
                screen.last_cue = None;
                movie_caption(c"".as_ptr());
                movie_subtitle(screen.subtitle.saturating_sub(clip.external.len()) as u32);
                menus(Some(clip), screen.subtitle);
            }
        }
        if let Some(cues) = screen
            .subtitle
            .checked_sub(1)
            .and_then(|n| clip.external.get(n))
        {
            let i = cues
                .partition_point(|c| c.start <= absolute)
                .checked_sub(1)
                .filter(|&i| absolute < cues[i].end);
            if i != screen.last_cue {
                screen.last_cue = i;
                let text = CString::new(i.map_or("", |i| &cues[i].text)).unwrap_or_default();
                unsafe {
                    movie_caption(text.as_ptr());
                }
            }
        }
    }
    pub fn video_action(&mut self, name: &str) {
        let s = &mut self.video;
        match name {
            "video-close" => {
                s.visible = false;
                unsafe {
                    movie_hide(true, true);
                }
                if self.view.video.stop && s.current != 0 {
                    self.send(Command::Stop);
                }
                return;
            }
            "video-show" if self.state.clip.is_some() && self.state.status != Status::Stopped => {
                s.current = 0;
                s.visible = true;
            }
            "video-show" => return self.open(),
            "video-full" => unsafe {
                movie_toggle();
            },
            "video-half" => s.zoom = Some(0.5),
            "video-normal" => s.zoom = Some(1.),
            "video-double" => s.zoom = Some(2.),
            "video-back" | "video-forward" if self.state.duration > 0. => {
                return self.send(Command::Seek(
                    (self.state.position + if name == "video-back" { -5. } else { 5. })
                        / self.state.duration,
                ));
            }
            _ if name.starts_with("video-audio-") => {
                let Some(clip) = &self.state.clip else { return };
                if let Ok(index) = name[12..].parse::<usize>()
                    && let Some(t) = clip.choices.audio.get(index)
                {
                    self.view.languages.audio = t.language.clone();
                    self.send(Command::AudioTrack(self.state.current, index as u32));
                }
                return;
            }
            _ if name.starts_with("video-subtitle-") => {
                if let Some(clip) = &self.state.clip
                    && let Ok(i) = name[15..].parse::<usize>()
                    && i <= clip.choices.subtitles.len()
                {
                    self.view.video.captions = i > 0;
                    self.view.languages.subtitles = i
                        .checked_sub(1)
                        .map(|n| clip.choices.subtitles[n].language.clone())
                        .unwrap_or_default();
                    s.pending_subtitle = Some(i);
                    if !s.ready {
                        menus(Some(clip), i);
                    }
                    self.setup.redraw();
                }
            }
            _ => return,
        }
        self.update_video();
    }
    pub fn close_movie(&self) -> bool {
        unsafe { movie_close() }
    }
}

#[test]
fn sidecar_language_recall() {
    let dir = tempfile::tempdir().unwrap();
    let track = yarixamp_core::playback::Track {
        path: dir.path().join("Film.mp4"),
        title: String::new(),
        artist: String::new(),
        start: 0.,
        end: None,
    };
    for code in ["en", "ru"] {
        std::fs::write(
            dir.path().join(format!("Film.{code}.srt")),
            b"1\n00:00:01,000 --> 00:00:03,000\nCaption",
        )
        .unwrap();
    }
    let clip = Clip::new(&track, Choices::default(), 0);
    assert_eq!(clip.external.len(), 2);
    assert_eq!(clip.subtitle_index(true, "rus"), 2);
    assert_eq!(clip.subtitle_index(true, "en-US"), 1);
    assert_eq!(clip.subtitle_index(true, "de"), 0);
    assert_eq!(clip.subtitle_index(false, "ru"), 0);
}
