//! Control-thread state only. Never lock this from a device callback.
use crate::player::{Player, Status};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TrackState {
    pub id: usize,
    pub position: f64,
    pub duration: f64,
    pub live: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    Loaded(TrackState),
    Status(Status),
    Position(TrackState),
    Finished { id: usize, overlap: f64 },
}

#[derive(Default)]
pub(crate) struct Timeline {
    request: usize,
    pub(crate) generation: usize,
    pub(crate) finished: bool,
    pub(crate) scheduler: crate::scheduler::Scheduler,
    pub(crate) track: TrackState,
    events: std::collections::VecDeque<Event>,
}

impl Timeline {
    pub(crate) fn emit(&mut self, event: Event) {
        // A slow UI only needs the latest progress between discrete events.
        if matches!(event, Event::Position(_))
            && matches!(self.events.back(), Some(Event::Position(_)))
        {
            self.events.pop_back();
        }
        if self.events.len() == 64 {
            self.events.pop_front();
        }
        self.events.push_back(event);
    }
}

impl Player {
    pub fn poll_event(&self) -> Option<Event> {
        self.timeline.lock().unwrap().events.pop_front()
    }

    pub fn track(&self) -> TrackState {
        self.timeline.lock().unwrap().track
    }

    #[unsafe(export_name = "yarixamp_begin_load")]
    pub extern "C" fn begin_load(&self) -> usize {
        let mut t = self.timeline.lock().unwrap();
        t.request = t.request.wrapping_add(1).max(1);
        t.request
    }

    #[unsafe(export_name = "yarixamp_load_token")]
    pub extern "C" fn load_token(&self) -> usize {
        self.timeline.lock().unwrap().request
    }

    /// A gapless handoff retains the generation of the already scheduled segment.
    #[unsafe(export_name = "yarixamp_commit_load")]
    pub extern "C" fn commit_load(
        &self,
        token: usize,
        duration: f64,
        live: bool,
        gapless: bool,
    ) -> bool {
        let mut t = self.timeline.lock().unwrap();
        if token == 0
            || token != t.request
            || token == t.track.id
            || !duration.is_finite()
            || duration < 0.
        {
            return false;
        }
        if !gapless {
            t.generation = t.generation.wrapping_add(1);
        }
        t.finished = false;
        t.scheduler = Default::default();
        let track = TrackState {
            id: token,
            duration,
            live,
            position: 0.,
        };
        t.track = track;
        t.emit(Event::Loaded(track));
        true
    }

    #[unsafe(export_name = "yarixamp_generation")]
    pub extern "C" fn generation(&self) -> usize {
        self.timeline.lock().unwrap().generation
    }

    #[unsafe(export_name = "yarixamp_reschedule")]
    pub extern "C" fn reschedule(&self) -> usize {
        let mut t = self.timeline.lock().unwrap();
        t.generation = t.generation.wrapping_add(1);
        t.finished = false;
        t.scheduler = Default::default();
        t.generation
    }

    #[unsafe(export_name = "yarixamp_duration")]
    pub extern "C" fn duration(&self) -> f64 {
        self.track().duration
    }

    #[unsafe(export_name = "yarixamp_position")]
    pub extern "C" fn position(&self) -> f64 {
        self.track().position
    }

    #[unsafe(export_name = "yarixamp_progress")]
    pub extern "C" fn progress(&self, generation: usize, seconds: f64) -> bool {
        let mut t = self.timeline.lock().unwrap();
        if generation != t.generation || !seconds.is_finite() || seconds < 0. {
            return false;
        }
        if t.track.position != seconds {
            t.track.position = seconds;
            let track = t.track;
            t.emit(Event::Position(track));
        }
        true
    }

    #[unsafe(export_name = "yarixamp_finished")]
    pub extern "C" fn finish(&self, generation: usize, overlap: f64) -> bool {
        let mut t = self.timeline.lock().unwrap();
        if generation != t.generation || t.finished || !overlap.is_finite() || overlap < 0. {
            return false;
        }
        t.finished = true;
        let id = t.track.id;
        t.emit(Event::Finished { id, overlap });
        true
    }
}

#[test]
fn stale_callbacks_and_duplicate_finishes() {
    let p = Player::default();
    let old = p.begin_load();
    let pending = p.begin_load();
    assert!(!p.commit_load(old, 10., false, false));
    assert!(p.commit_load(pending, 12., false, false));
    let gen1 = p.generation();
    let gen2 = p.reschedule();
    assert!(!p.progress(gen1, 1.) && !p.finish(gen1, 0.));
    assert!(p.progress(gen2, 2.) && p.progress(gen2, 3.));
    assert!(p.finish(gen2, 0.5) && !p.finish(gen2, 0.));
    assert!(matches!(p.poll_event(), Some(Event::Loaded(_))));
    assert_eq!(p.poll_event(), Some(Event::Position(p.track())));
    assert_eq!(
        p.poll_event(),
        Some(Event::Finished {
            id: pending,
            overlap: 0.5
        })
    );
    assert_eq!(p.poll_event(), None);
    assert!(p.commit_load(p.begin_load(), 2., false, true));
    assert_eq!(p.generation(), gen2);
    assert!(p.finish(gen2, 0.));
}
