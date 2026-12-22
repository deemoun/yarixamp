use super::Session;
use crate::audio::analyzer::Analyzer;
const N: usize = 1024;
const CAP: usize = N * 2;
use std::sync::{
    Arc,
    atomic::{
        AtomicU32, AtomicUsize,
        Ordering::{Acquire, Relaxed, Release},
    },
};

/// One render producer and a UI reader. Overwriting stale display samples is intentional.
pub(super) struct Scope {
    samples: [AtomicU32; CAP],
    cursor: AtomicUsize,
}

impl Scope {
    pub(super) fn push(&self, sample: f32) {
        let i = self.cursor.load(Relaxed);
        self.samples[i].store(sample.to_bits(), Relaxed);
        self.cursor.store((i + 1) % CAP, Release);
    }
}

impl Session {
    pub fn enable_scope(&mut self) {
        self.scope = Some(Arc::new(Scope {
            samples: [const { AtomicU32::new(0) }; CAP],
            cursor: 0.into(),
        }));
    }
    pub fn spectrum(&mut self) -> [f32; 19] {
        let mut bars = [0.; 19];
        if let Some(scope) = &self.scope {
            let cursor = scope.cursor.load(Acquire);
            let samples: [f32; N] = std::array::from_fn(|i| {
                f32::from_bits(scope.samples[(cursor + CAP - N + i) % CAP].load(Relaxed))
            });
            self.analyzer
                .get_or_insert_with(|| Analyzer::new(N).unwrap())
                .mono(&samples, &mut bars);
        }
        bars
    }
    pub fn waveform(&self) -> [f32; 76] {
        let Some(scope) = &self.scope else {
            return [0.; 76];
        };
        let cursor = scope.cursor.load(Acquire);
        std::array::from_fn(|i| {
            f32::from_bits(scope.samples[(cursor + CAP - (76 - i) * 8) % CAP].load(Relaxed))
        })
    }
}

#[test]
fn newest_samples_in_order_after_wrap() {
    let mut s = Session::default();
    s.enable_scope();
    for i in 0..3000 {
        s.scope.as_ref().unwrap().push(i as f32);
    }
    assert_eq!(
        s.waveform(),
        std::array::from_fn(|i| (3000 - (76 - i) * 8) as f32)
    );
}

#[test]
fn spectrum_tracks_a_bin_centered_tone() {
    let mut s = Session::default();
    s.enable_scope();
    assert_eq!(s.spectrum(), [0.; 19]);
    for i in 0..N {
        s.scope
            .as_ref()
            .unwrap()
            .push((i as f32 * std::f32::consts::TAU * 32. / N as f32).sin());
    }
    let bars = s.spectrum();
    assert!(bars[4] > 0.98 && bars[0] < 0.05 && bars[18] < 0.05);
}
