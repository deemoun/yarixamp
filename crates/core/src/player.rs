//! Shared player state. One control thread issues commands. Backends schedule
//! audio and report successful transitions, including restoration to paused.
use crate::{
    audio::{dsp::Controls, mixer::Mix},
    playlist::MAX_SECONDS,
};
pub use crate::{
    queue::Queue,
    timeline::{Event, TrackState},
};
use std::sync::{
    Arc,
    atomic::{AtomicU8, AtomicU32, Ordering::Relaxed},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Status {
    Stopped,
    Playing,
    Paused,
}

pub struct Player {
    pub(crate) timeline: std::sync::Mutex<crate::timeline::Timeline>,
    status: AtomicU8,
    volume: AtomicU32,
    rate: AtomicU32,
    pub(crate) controls: Arc<Controls>,
}

impl Default for Player {
    fn default() -> Self {
        Self {
            timeline: Default::default(),
            status: (Status::Stopped as u8).into(),
            volume: 1f32.to_bits().into(),
            rate: 1f32.to_bits().into(),
            controls: Arc::default(),
        }
    }
}

impl Player {
    #[unsafe(export_name = "yarixamp_player_status")]
    pub extern "C" fn status(&self) -> Status {
        match self.status.load(Relaxed) {
            1 => Status::Playing,
            2 => Status::Paused,
            _ => Status::Stopped,
        }
    }

    fn transition(&self, status: Status) -> bool {
        if self.status.swap(status as u8, Relaxed) == status as u8 {
            return false;
        }
        let mut timeline = self.timeline.lock().unwrap();
        if status == Status::Playing {
            timeline.scheduler.resume();
        }
        timeline.emit(Event::Status(status));
        true
    }

    #[unsafe(export_name = "yarixamp_player_play")]
    pub extern "C" fn play(&self) -> bool {
        self.transition(Status::Playing)
    }

    #[unsafe(export_name = "yarixamp_player_pause")]
    pub extern "C" fn pause(&self) -> bool {
        self.transition(Status::Paused)
    }

    #[unsafe(export_name = "yarixamp_player_stop")]
    pub extern "C" fn stop(&self) -> bool {
        self.transition(Status::Stopped)
    }

    #[unsafe(export_name = "yarixamp_player_volume")]
    pub extern "C" fn volume(&self) -> f32 {
        f32::from_bits(self.volume.load(Relaxed))
    }

    #[unsafe(export_name = "yarixamp_player_set_volume")]
    pub extern "C" fn set_volume(&self, value: f32) {
        if value.is_finite() {
            self.volume.store(value.clamp(0., 1.).to_bits(), Relaxed);
        }
    }

    #[unsafe(export_name = "yarixamp_player_balance")]
    pub extern "C" fn set_balance(&self, pan: f32) {
        self.controls.set(15, pan.clamp(-1., 1.));
    }

    #[unsafe(export_name = "yarixamp_player_eq")]
    pub extern "C" fn set_eq_band(&self, index: usize, db: f32) {
        if index < 10 {
            self.controls.set(index, db.clamp(-12., 12.));
        }
    }

    #[unsafe(export_name = "yarixamp_player_preamp")]
    pub extern "C" fn set_preamp(&self, db: f32) {
        self.controls.set(10, db.clamp(-12., 12.));
    }

    #[unsafe(export_name = "yarixamp_player_eq_enabled")]
    pub extern "C" fn enable_eq(&self, enabled: bool) {
        self.controls.set(11, (!enabled) as u8 as f32);
    }

    #[unsafe(export_name = "yarixamp_player_reverb")]
    pub extern "C" fn set_reverb(&self, percent: f32, preset: u32) {
        if preset <= 6 {
            self.controls.set(14, preset as f32);
            self.controls.set(13, percent.clamp(0., 100.));
        }
    }

    pub fn rate(&self) -> f32 {
        f32::from_bits(self.rate.load(Relaxed))
    }

    /// The backend changes speed and pitch together. Compensate in the vocoder.
    #[unsafe(export_name = "yarixamp_player_speed")]
    pub extern "C" fn set_speed(&self, rate: f32, pitch: f32) -> f32 {
        if rate.is_finite() && pitch.is_finite() {
            let rate = rate.clamp(0.5, 2.);
            self.controls
                .set(12, pitch.clamp(-24., 24.) - 12. * rate.log2());
            self.rate.store(rate.to_bits(), Relaxed);
        }
        self.rate()
    }
}

// The Mac host borrows the player for the lifetime of its mixer.
#[unsafe(no_mangle)]
pub extern "C" fn yarixamp_player(mix: &Mix) -> &Player {
    &mix.player
}

/// Negative means rejected. A zero duration means the length is unknown.
#[unsafe(no_mangle)]
pub extern "C" fn yarixamp_seek_target(seconds: f64, duration: f64, live: bool) -> f64 {
    if live
        || !seconds.is_finite()
        || !duration.is_finite()
        || duration < 0.
        || seconds >= MAX_SECONDS
    {
        return -1.;
    }
    if duration > 0. {
        seconds.clamp(0., duration)
    } else {
        seconds.max(0.)
    }
}

#[test]
fn transport_and_controls_survive_track_changes() {
    let p = Player::default();
    assert_eq!(p.status(), Status::Stopped);
    assert!(p.play());
    assert!(!p.play());
    assert!(p.pause());
    assert_eq!(p.status(), Status::Paused);
    p.set_volume(0.4);
    p.set_preamp(-3.);
    p.set_eq_band(10, 12.);
    assert_eq!(p.controls.get(10), -3.);
    assert_eq!(p.set_speed(2., 3.), 2.);
    assert_eq!(p.controls.get(12), -9.);
    assert!(p.stop());
    assert!(p.play());
    assert_eq!(p.volume(), 0.4);
    assert_eq!(p.rate(), 2.);
    assert_eq!(yarixamp_seek_target(90., 60., false), 60.);
    assert_eq!(yarixamp_seek_target(12., 0., false), 12.);
    assert_eq!(yarixamp_seek_target(12., 0., true), -1.);
    assert_eq!(yarixamp_seek_target(f64::NAN, 90., false), -1.);
}
