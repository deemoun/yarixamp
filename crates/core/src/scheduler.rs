//! Control-thread decisions. Hosts enqueue sources and apply ramps on their own clocks.
use crate::player::{Player, Status};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[repr(C)]
pub struct Transition {
    pub action: u32,
    pub seconds: f64,
}

pub const GAPLESS: u32 = 1;
pub const FADE_OUT: u32 = 2;
pub const CROSSFADE: u32 = 3;

pub(crate) fn length(seconds: f64) -> f64 {
    if seconds.is_finite() && seconds > 0. {
        seconds
    } else {
        0.
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn yarixamp_start_fade(start: f64, first: f64, minimum: f64) -> f64 {
    let first = length(first);
    length(minimum).max(if first > 0. { first } else { length(start) })
}

/// Keep short tracks intact. A viable overlap replaces the end fade.
pub fn end_fade(end: f64, fade: f64, overlap: f64) -> f64 {
    let overlap = length(overlap);
    if end > 2. * overlap && overlap > 0. {
        return 0.;
    }
    if end > 2. * length(fade) {
        length(fade)
    } else {
        0.
    }
}

#[derive(Default)]
pub(crate) struct Scheduler {
    queued: bool,
    fading: bool,
}

impl Scheduler {
    pub(crate) fn resume(&mut self) {
        self.fading = false;
    }
}

impl Player {
    /// A zero lead disables prequeueing. Pass zero overlap when no successor is available.
    #[unsafe(export_name = "yarixamp_schedule")]
    pub extern "C" fn schedule(
        &self,
        generation: usize,
        end: f64,
        fade: f64,
        overlap: f64,
        lead: f64,
    ) -> Transition {
        let none = Transition::default();
        if self.status() != Status::Playing || !end.is_finite() || end <= 0. {
            return none;
        }
        let mut t = self.timeline.lock().unwrap();
        if generation != t.generation
            || t.finished
            || t.track.live
            || t.scheduler.queued
            || t.scheduler.fading
        {
            return none;
        }
        let left = end - t.track.position;
        if left <= 0. {
            return none;
        }
        let overlap = length(overlap);
        if crate::audio::mixer::yarixamp_crossfade_due(end, t.track.position, overlap) {
            drop(t);
            if self.finish(generation, left) {
                return Transition {
                    action: CROSSFADE,
                    seconds: left,
                };
            }
        } else if left <= end_fade(end, fade, overlap) {
            t.scheduler.fading = true;
            return Transition {
                action: FADE_OUT,
                seconds: left,
            };
        } else if overlap == 0. && length(fade) == 0. && left <= length(lead) {
            t.scheduler.queued = true;
            return Transition {
                action: GAPLESS,
                seconds: left,
            };
        }
        none
    }
}

#[test]
fn boundaries_follow_the_active_segment() {
    let p = Player::default();
    assert!(p.commit_load(p.begin_load(), 10., false, false));
    let g = p.generation();
    p.progress(g, 9.25);
    assert_eq!(p.schedule(g, 10., 1., 2., 1.).action, 0);
    p.play();
    assert_eq!(
        p.schedule(g, 10., 1., 2., 1.),
        Transition {
            action: CROSSFADE,
            seconds: 0.75
        }
    );
    assert_eq!(p.schedule(g, 10., 1., 2., 1.).action, 0);
    let next = p.reschedule();
    assert_eq!(p.schedule(g, 10., 0., 0., 1.).action, 0);
    assert_eq!(p.schedule(next, 10., 0., 0., 1.).action, GAPLESS);
    assert_eq!(p.schedule(next, 10., 0., 0., 1.).action, 0);
    assert!(p.commit_load(p.begin_load(), 10., false, true));
    p.progress(next, 9.);
    assert_eq!(p.schedule(next, 10., 1., 0., 1.).action, FADE_OUT);
    assert_eq!(p.schedule(next, 10., 1., 0., 1.).action, 0);
    p.pause();
    assert_eq!(p.schedule(next, 10., 1., 0., 1.).action, 0);
    p.play();
    assert_eq!(p.schedule(next, 10., 1., 0., 1.).action, FADE_OUT);
    assert_eq!(end_fade(2., 1., 0.), 0.);
    assert_eq!(yarixamp_start_fade(0.4, 0.2, 0.03), 0.2);
    assert_eq!(yarixamp_start_fade(0., f64::NAN, 0.03), 0.03);
}
