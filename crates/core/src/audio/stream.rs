use std::sync::{
    OnceLock,
    atomic::{
        AtomicBool, AtomicU64,
        Ordering::{AcqRel, Acquire, Relaxed, Release},
    },
};
pub struct Radio {
    capacity: usize,
    rate: u32,
    data: OnceLock<Vec<AtomicU64>>,
    head: AtomicU64,
    tail: AtomicU64,
    playing: AtomicBool,
}
impl Radio {
    pub(crate) fn play(&self) {
        self.playing.store(true, Release);
    }
    pub(crate) fn new(rate: u32, capacity: usize) -> Self {
        Self {
            capacity,
            rate,
            data: OnceLock::new(),
            head: 0.into(),
            tail: 0.into(),
            playing: false.into(),
        }
    }
    pub(crate) fn queued(&self) -> u64 {
        self.tail
            .load(Acquire)
            .saturating_sub(self.head.load(Acquire))
    }
    pub(crate) fn elapsed(&self) -> f64 {
        self.head.load(Acquire) as f64 / self.rate as f64
    }
    pub(crate) fn window(&self) -> (f64, f64) {
        let tail = self.tail.load(Acquire);
        let start = tail.saturating_sub(self.capacity as u64);
        let rate = f64::from(self.rate);
        (
            (self.head.load(Acquire).clamp(start, tail) - start) as f64 / rate,
            (tail - start) as f64 / rate,
        )
    }

    pub(crate) fn rewind_to(&self, fraction: f64) {
        let tail = self.tail.load(Acquire);
        let start = tail.saturating_sub(self.capacity as u64);
        let target = start + ((tail - start) as f64 * fraction.clamp(0., 1.)) as u64;
        self.head.store(
            target
                .min(tail.saturating_sub(u64::from(self.rate) / 2))
                .max(start),
            Release,
        );
    }

    pub(crate) fn slide(&self, incoming: usize) {
        let oldest =
            (self.tail.load(Acquire) + incoming as u64).saturating_sub(self.capacity as u64);
        self.head.fetch_max(oldest, AcqRel);
    }

    fn storage(&self) -> &[AtomicU64] {
        self.data
            .get_or_init(|| (0..self.capacity).map(|_| AtomicU64::new(0)).collect())
    }
    pub(crate) fn push(&self, left: &[f32], right: &[f32]) -> bool {
        let data = self.storage();
        let tail = self.tail.load(Relaxed);
        if self.queued() + left.len() as u64 > data.len() as u64 {
            return false;
        }
        for (i, (&l, &r)) in left.iter().zip(right).enumerate() {
            let pair = u64::from(l.to_bits()) | (u64::from(r.to_bits()) << 32);
            data[(tail as usize + i) % data.len()].store(pair, Relaxed);
        }
        self.tail.store(tail + left.len() as u64, Release);
        true
    }
    pub(crate) fn pull(&self, left: &mut [f32], right: &mut [f32]) -> bool {
        left.fill(0.);
        right.fill(0.);
        if !self.playing.load(Acquire) {
            return false;
        }
        let Some(data) = self.data.get() else {
            return false;
        };
        let head = self.head.load(Acquire);
        let n = (self.tail.load(Acquire).saturating_sub(head) as usize).min(left.len());
        if n == 0 {
            return false;
        }
        for i in 0..n {
            let pair = data[(head as usize + i) % data.len()].load(Relaxed);
            left[i] = f32::from_bits(pair as u32);
            right[i] = f32::from_bits((pair >> 32) as u32);
        }
        // A station change may have discarded this block while it was being read.
        if self
            .head
            .compare_exchange(head, head + n as u64, AcqRel, Relaxed)
            .is_err()
        {
            left.fill(0.);
            right.fill(0.);
            return false;
        }
        true
    }
}
pub(crate) fn ready(r: &Radio) -> bool {
    r.queued() * 4 >= 3 * u64::from(r.rate)
}
#[cfg(test)]
fn reset(r: &Radio) {
    r.playing.store(false, Release);
    r.head.store(r.tail.load(Acquire), Release);
}
#[test]
fn radio_preroll_and_underrun() {
    let r = Radio::new(8000, 8192);
    let (mut l, mut right) = ([1.; 4], [1.; 4]);
    assert!(r.push(&[0.25; 5999], &[-0.5; 5999]));
    assert!(!ready(&r));
    assert!(!r.pull(&mut l, &mut right));
    assert_eq!(l, [0.; 4]);
    r.push(&[0.25], &[-0.5]);
    assert!(ready(&r));
    r.play();
    assert!(r.pull(&mut l, &mut right));
    assert_eq!((l, right), ([0.25; 4], [-0.5; 4]));
    reset(&r);
    assert_eq!(r.queued(), 0);
    assert!(!r.pull(&mut l, &mut right));
    assert_eq!(right, [0.; 4]);
    assert!(r.push(&[0.2; 6000], &[0.4; 6000]));
    assert!(ready(&r));
    r.play();
    let mut left = vec![1.; 6001];
    let mut right = vec![1.; 6001];
    assert!(r.pull(&mut left, &mut right));
    assert_eq!(
        (left[5999], right[5999], left[6000], right[6000]),
        (0.2, 0.4, 0., 0.)
    );
}

#[test]
fn timeshift_tracks_eviction_and_keeps_live_preroll() {
    let r = Radio::new(8, 16);
    let samples: Vec<_> = (0..16).map(|n| n as f32).collect();
    r.play();
    assert!(r.push(&samples, &samples));
    r.rewind_to(1.);
    assert_eq!(r.window(), (1.5, 2.));
    r.rewind_to(0.);
    r.slide(4);
    assert!(r.push(&[16.; 4], &[16.; 4]));
    let mut out = [0.; 4];
    assert!(r.pull(&mut out, &mut [0.; 4]));
    assert_eq!(out, [4., 5., 6., 7.]);
    r.rewind_to(0.5);
    assert!(r.pull(&mut out, &mut [0.; 4]));
    assert_eq!(out, [12., 13., 14., 15.]);
}
