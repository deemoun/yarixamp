mod sound;
pub use sound::{Sound, Visual};
use std::{
    fs::File,
    sync::mpsc,
    time::{Duration, SystemTime},
};
use winit::event_loop::EventLoopProxy;
use yarixamp_core::{
    metadata,
    playback::{self, MixerDeviceSink, Session},
    player::{Event, Queue, Status},
};

use crate::{Message, list::Rows};
pub enum Command {
    Configure(Box<crate::profile::Settings>),
    Effects(Sound),
    Output(Option<String>),
    CycleVisual,
    Restore(Rows, usize, f64, Vec<usize>),
    Snapshot(mpsc::Sender<(State, Vec<usize>)>),
    List(Rows, bool),
    Play,
    Pause,
    Stop,
    Step(bool),
    Select(usize),
    Seek(f64),
    Volume(f32),
    Balance(f32),
    Shuffle,
    Repeat,
    Eq,
    Gain(usize, f32),
}

#[derive(Clone)]
pub struct State {
    pub current: u64,
    pub title: String,
    pub error: Option<String>,
    pub status: Status,
    pub position: f64,
    pub duration: f64,
    pub volume: f32,
    pub balance: f32,
    pub shuffle: bool,
    pub repeat: bool,
    pub eq: bool,
    pub gains: [f32; 11],
    pub output: Option<String>,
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
            current: 0,
            title: "DROP FILES OR PRESS O".into(),
            status: Status::Stopped,
            error: None,
            position: 0.,
            duration: 0.,
            volume: 0.7,
            balance: 0.,
            shuffle: false,
            repeat: false,
            eq: true,
            gains: [0.; 11],
            output: None,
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

#[derive(Default)]
struct Audio {
    session: Session,
    output: Option<MixerDeviceSink>,
    tracks: Rows,
    queue: Queue,
    ui: State,
    resume: Option<f64>,
}

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
fn seed() -> u64 {
    SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos() as u64
}

impl Audio {
    fn start(&mut self, overlap: f64) -> Result<()> {
        let i = self.queue.current().ok_or("Open a file first")?;
        let track = &self.tracks[i].track;
        if self.output.is_none() {
            let mut sink = playback::open_output(self.ui.output.as_deref())?;
            sink.log_on_drop(false);
            self.output = Some(sink);
        }
        self.session
            .load_track(self.output.as_ref().unwrap().mixer(), track, overlap)?;
        if let Some(position) = self.resume.take()
            && position > 0.
            && position < self.session.player().duration()
            && let Err(err) = self.session.seek(position)
        {
            eprintln!("Could not resume track: {err}");
        }
        self.ui.current = self.tracks[i].id;
        self.ui.title = format!("{}. {}", i + 1, track.display_name());
        let info = File::open(&track.path)
            .ok()
            .and_then(|f| metadata::read(f, false))
            .unwrap_or_default();
        self.ui.channels = info.channels;
        self.ui.bitrate = info.bitrate;
        self.ui.rate = info.sample_rate / 1000;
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
    fn next_id(&self) -> Option<u64> {
        self.queue.peek().map(|i| self.tracks[i].id)
    }
    fn handle(&mut self, command: Command) -> Result<()> {
        let next = self.next_id();
        use Command::*;
        self.ui.error = None;
        let p = self.session.player();
        match command {
            Snapshot(reply) => {
                let order = if self.ui.shuffle {
                    self.queue.order().to_vec()
                } else {
                    vec![]
                };
                let _ = reply.send((self.ui.clone(), order));
            }
            Effects(sound) => self.sound(sound),
            CycleVisual => self.ui.sound.visual = self.ui.sound.visual.next(),
            Output(id) => {
                if let Err(e) = self.switch_output(id) {
                    self.ui.error = Some(format!("Output unavailable: {e}"));
                }
            }
            Configure(s) => {
                self.sound(s.sound);
                self.handle(Volume(s.volume))?;
                self.handle(Balance(s.balance))?;
                if self.ui.shuffle != s.shuffle {
                    self.handle(Shuffle)?;
                }
                if self.ui.repeat != s.repeat {
                    self.handle(Repeat)?;
                }
                if self.ui.eq != s.eq {
                    self.handle(Eq)?;
                }
                for (i, gain) in s.gains.into_iter().enumerate() {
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
                if current.is_none() || replace {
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
            Play if p.status() == Status::Paused => {
                p.play();
            }
            Play => self.start(0.)?,
            Pause if p.status() == Status::Playing => {
                p.pause();
            }
            Pause if p.status() == Status::Paused => {
                p.play();
            }
            Pause => {}
            Stop => {
                self.resume = None;
                p.stop();
            }
            Select(i) if i < self.tracks.len() => {
                self.resume = None;
                self.queue.select(i);
                self.start(0.)?;
            }
            Select(_) => {}
            Step(back) => {
                self.resume = None;
                if self.queue.advance(back, 1., seed()).is_some() {
                    self.start(0.)?
                }
            }
            Seek(fraction) if self.session.player().status() != Status::Stopped => {
                self.session
                    .seek(fraction.clamp(0., 1.) * self.ui.duration)?;
            }
            Seek(_) => {}
            Volume(v) => {
                p.set_volume(v);
                self.ui.volume = p.volume();
            }
            Balance(v) => {
                self.ui.balance = v.clamp(-1., 1.);
                p.set_balance(self.ui.balance);
            }
            Shuffle => {
                self.ui.shuffle = !self.ui.shuffle;
                self.sync(self.queue.current().unwrap_or(0), true);
            }
            Repeat => {
                self.ui.repeat = !self.ui.repeat;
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
        if next != self.next_id() {
            self.session.cancel_preload();
        }
        Ok(())
    }

    fn tick(&mut self) -> Result<()> {
        self.session.tick(self.overlap());
        while let Some(e) = self.session.player().poll_event() {
            if let Event::Finished { id, overlap } = e
                && id == self.session.player().track().id
            {
                if self.queue.advance(false, 1., seed()).is_some() {
                    self.start(overlap)?;
                } else {
                    self.session.player().stop();
                    self.session.tick(0.);
                }
            }
        }
        if self.ui.sound.crossfade == 0.
            && let Some(i) = self.queue.peek()
            && self.session.player().status() == Status::Playing
            && let Err(error) = self.session.prepare_next(&self.tracks[i].track)
        {
            eprintln!("Could not preload next track: {error}");
        }
        Ok(())
    }
}

pub fn spawn(proxy: EventLoopProxy<Message>) -> mpsc::Sender<Command> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let mut a = Audio::default();
        a.session.enable_scope();
        a.session.player().set_volume(a.ui.volume);
        loop {
            let cmd = if a.ui.status == Status::Playing {
                match rx.recv_timeout(Duration::from_millis(33)) {
                    Ok(c) => Some(c),
                    Err(mpsc::RecvTimeoutError::Timeout) => None,
                    Err(_) => break,
                }
            } else {
                match rx.recv() {
                    Ok(c) => Some(c),
                    Err(_) => break,
                }
            };
            let result = cmd.map_or(Ok(()), |c| a.handle(c)).and_then(|_| a.tick());
            if let Err(err) = result {
                a.ui.error = Some(err.to_string());
                a.session.player().stop();
                a.session.tick(0.);
            }
            a.ui.status = a.session.player().status();
            if let (Some(position), Some(i)) = (a.resume, a.queue.current()) {
                a.ui.duration = a.tracks[i].duration;
                a.ui.position = position;
            } else {
                a.ui.duration = a.session.player().duration();
                a.ui.position = a.session.position();
            }
            a.visualize();
            if a.ui.status == Status::Stopped {
                a.output = None;
            }
            if proxy
                .send_event(Message::Player(Box::new(a.ui.clone())))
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
        Command::Volume(2.),
        Command::Balance(-2.),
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
    assert_eq!(a.ui.balance, -1.);
    assert_eq!(a.ui.gains[10], 12.);
    assert!(a.ui.repeat && a.ui.shuffle && !a.ui.eq);
    assert!(crate::list::load(vec!["https://example.invalid/song.mp3".into()]).is_err());
    assert!(a.output.is_none());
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
            return;
        }
    }
    panic!(
        "Expected playback from 42 seconds, got {}",
        a.session.position()
    );
}
