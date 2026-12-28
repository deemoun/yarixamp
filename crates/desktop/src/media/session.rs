use super::*;
use std::sync::{
    Arc, Mutex,
    mpsc::{self, SyncSender},
};
#[cfg(target_os = "linux")]
use std::time::Instant;
use winit::event_loop::EventLoopProxy;

pub(super) type SendAction = Arc<dyn Fn(Action) + Send + Sync>;
pub(super) type Shared = Arc<Mutex<Now>>;

#[derive(Clone)]
pub(super) struct Now {
    pub id: u64,
    pub playable: bool,
    pub queued: bool,
    pub status: Status,
    pub title: String,
    pub artist: String,
    pub duration: f64,
    pub position: f64,
    pub rate: f64,
    #[cfg(target_os = "linux")]
    pub volume: f64,
    #[cfg(target_os = "linux")]
    pub sampled: Instant,
}

impl Now {
    pub fn new(s: &State) -> Self {
        let (title, artist) = if s.status == Status::Stopped {
            ("", "")
        } else {
            playing_labels(s)
        };
        let clean = |text: &str| text.chars().filter(|c| !c.is_control()).take(512).collect();
        let duration = if s.status != Status::Stopped
            && (s.station.is_none() || s.podcast)
            && s.duration.is_finite()
        {
            s.duration.max(0.)
        } else {
            0.
        };
        Self {
            id: s.current,
            playable: s.playing_row.is_some() || s.station.is_some() || s.status != Status::Stopped,
            queued: if s.station.is_some() {
                s.streams.len() > 1
            } else {
                s.playing_row.is_some()
            },
            status: s.status,
            title: clean(title),
            artist: clean(artist),
            duration,
            position: s.position.max(0.).min(duration),
            rate: f64::from(if s.station.is_some() {
                s.stream_speed
            } else {
                s.sound.speed_percent
            }) / 100.,
            #[cfg(target_os = "linux")]
            volume: s.volume.into(),
            #[cfg(target_os = "linux")]
            sampled: Instant::now(),
        }
    }
    pub fn same_track(&self, other: &Self) -> bool {
        self.id == other.id
            && self.title == other.title
            && self.artist == other.artist
            && self.duration == other.duration
    }
}

pub struct Controls {
    state: Shared,
    wake: SyncSender<()>,
    worker: std::thread::JoinHandle<()>,
}

impl Controls {
    pub fn start(
        _window: &Window,
        proxy: EventLoopProxy<Message>,
        initial: &State,
    ) -> Option<Self> {
        #[cfg(windows)]
        let hwnd = {
            use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
            let RawWindowHandle::Win32(w) = _window.window_handle().ok()?.as_raw() else {
                return None;
            };
            w.hwnd.get()
        };
        let send: SendAction = Arc::new(move |action| {
            let _ = proxy.send_event(Message::Media(action));
        });
        let state = Arc::new(Mutex::new(Now::new(initial)));
        let latest = state.clone();
        let (wake, rx) = mpsc::sync_channel(1);
        let worker = std::thread::Builder::new()
            .name("media-controls".into())
            .spawn(move || {
                #[cfg(target_os = "linux")]
                let result = mpris::run(latest, send, rx);
                #[cfg(windows)]
                let result = smtc::run(hwnd, latest, send, rx);
                if result.is_err() {
                    eprintln!("System media controls unavailable");
                }
            })
            .ok()?;
        Some(Self {
            state,
            wake,
            worker,
        })
    }
    pub fn running(&self) -> bool {
        !self.worker.is_finished()
    }
    pub fn update(&self, old: &State, s: &State) {
        if !self.running()
            || (s.status == old.status
                && s.current == old.current
                && s.playing_row.is_some() == old.playing_row.is_some()
                && s.volume == old.volume
                && s.stream_speed == old.stream_speed
                && s.sound.speed_percent == old.sound.speed_percent
                && s.duration == old.duration
                && s.station.is_some() == old.station.is_some()
                && s.position.floor() == old.position.floor()
                && (s.position == old.position
                    || (s.status == Status::Playing && (s.position - old.position).abs() < 0.2))
                && playing_labels(s) == playing_labels(old))
        {
            return;
        }
        let next = Now::new(s);
        *self.state.lock().unwrap() = next;
        let _ = self.wake.try_send(());
    }
}
