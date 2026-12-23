use super::Session;
use crate::audio::analyzer::Analyzer;
const N: usize = 1024;
const CAP: usize = N * 2;
use std::sync::{
    Arc,
    atomic::{
        AtomicU64, AtomicUsize,
        Ordering::{Acquire, Relaxed, Release},
    },
};

/// One render producer and a UI reader. Overwriting stale display samples is intentional.
pub struct Scope {
    samples: [AtomicU64; CAP],
    cursor: AtomicUsize,
}

impl Scope {
    fn sample(&self, i: usize) -> [f32; 2] {
        let pair = self.samples[i % CAP].load(Relaxed);
        [
            f32::from_bits(pair as u32),
            f32::from_bits((pair >> 32) as u32),
        ]
    }
    fn mono(&self, i: usize) -> f32 {
        let [left, right] = self.sample(i);
        (left + right) * 0.5
    }
    pub fn stereo(&self) -> [f32; 2048] {
        let cursor = self.cursor.load(Acquire);
        let mut pcm = [0.; 2048];
        for (i, frame) in pcm.chunks_mut(2).enumerate() {
            frame.copy_from_slice(&self.sample(cursor + CAP - N + i));
        }
        pcm
    }
    pub(super) fn push(&self, left: f32, right: f32) {
        let i = self.cursor.load(Relaxed);
        self.samples[i].store(
            left.to_bits() as u64 | ((right.to_bits() as u64) << 32),
            Relaxed,
        );
        self.cursor.store((i + 1) % CAP, Release);
    }
}

impl Session {
    pub fn enable_scope(&mut self) {
        self.scope = Some(Arc::new(Scope {
            samples: [const { AtomicU64::new(0) }; CAP],
            cursor: 0.into(),
        }));
    }
    pub fn scope(&self) -> Option<Arc<Scope>> {
        self.scope.clone()
    }
    pub fn spectrum(&mut self) -> [f32; 19] {
        let mut bars = [0.; 19];
        if let Some(scope) = &self.scope {
            let cursor = scope.cursor.load(Acquire);
            let samples: [f32; N] = std::array::from_fn(|i| scope.mono(cursor + CAP - N + i));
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
        std::array::from_fn(|i| scope.mono(cursor + CAP - (76 - i) * 8))
    }
}

#[test]
fn newest_samples_in_order_after_wrap() {
    let mut s = Session::default();
    s.enable_scope();
    for i in 0..3000 {
        s.scope.as_ref().unwrap().push(i as f32 - 1., i as f32 + 1.);
    }
    assert_eq!(&s.scope().unwrap().stereo()[2046..], &[2998., 3000.]);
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
        let v = (i as f32 * std::f32::consts::TAU * 32. / N as f32).sin();
        s.scope.as_ref().unwrap().push(v, v);
    }
    let bars = s.spectrum();
    assert!(bars[4] > 0.98 && bars[0] < 0.05 && bars[18] < 0.05);
}
