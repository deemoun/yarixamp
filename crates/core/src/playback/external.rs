//! The render thread only touches player-owned memory. A worker exchanges
//! complete frames with the writable plug-in file, which may be truncated.
use super::*;
use std::sync::{OnceLock, atomic::AtomicU32};
pub const FRAMES: usize = 65536;

pub struct External {
    pub rate: u32,
    pub channels: usize,
    gain: AtomicU32,
    pub ring: OnceLock<Ring>,
}
impl External {
    pub fn new(rate: u32, channels: usize) -> Self {
        Self {
            rate,
            channels,
            gain: AtomicU32::new(1f32.to_bits()),
            ring: OnceLock::new(),
        }
    }
    pub fn gain_db(&self, db: f64) {
        if db.is_finite() {
            self.gain.store(
                10f32.powf(db.clamp(-60., 60.) as f32 / 20.).to_bits(),
                Ordering::Relaxed,
            )
        }
    }
    pub fn attach(&self) -> Option<&Ring> {
        if !(1..=8).contains(&self.channels) || !(8000..=384000).contains(&self.rate) {
            return None;
        }
        Some(
            self.ring
                .get_or_init(|| Ring::new(self.channels, self.rate as usize / 10)),
        )
    }
    pub(super) fn process(&self, sample: f32, channel: usize, delay: &mut usize) -> f32 {
        let value = sample * f32::from_bits(self.gain.load(Ordering::Relaxed));
        let Some(r) = self.ring.get() else {
            return value;
        };
        if !r.enabled.load(Ordering::Acquire) {
            *delay = 0;
            return value;
        }
        let frame = r.written.load(Ordering::Relaxed) as usize;
        let index = (frame % FRAMES) * self.channels + channel;
        r.input[index].store(value.to_bits(), Ordering::Relaxed);
        let filled = *delay >= r.latency * self.channels;
        if !filled {
            *delay += 1;
        }
        if channel + 1 == self.channels {
            r.written.store(frame as u64 + 1, Ordering::Release)
        }
        if !filled {
            return 0.;
        }
        let past = frame - r.latency;
        let old = (past % FRAMES) * self.channels + channel;
        if r.processed.load(Ordering::Acquire) > past as u64 {
            let out = f32::from_bits(r.output[old].load(Ordering::Relaxed));
            if out.is_finite() {
                return out.clamp(-1., 1.);
            }
        }
        f32::from_bits(r.input[old].load(Ordering::Relaxed))
    }
}
pub struct Ring {
    pub input: Vec<AtomicU32>,
    pub output: Vec<AtomicU32>,
    pub latency: usize,
    pub written: AtomicU64,
    pub processed: AtomicU64,
    pub enabled: AtomicBool,
}
impl Ring {
    fn new(channels: usize, latency: usize) -> Self {
        let samples = || (0..FRAMES * channels).map(|_| AtomicU32::new(0)).collect();
        Self {
            input: samples(),
            output: samples(),
            latency,
            written: 0.into(),
            processed: 0.into(),
            enabled: false.into(),
        }
    }
}
/// Preloads pass None and never wait. Manual loads can interrupt a pending reply.
pub type Prepare = fn(&Path, &Arc<External>, Option<&AtomicBool>);
impl Effects {
    pub(super) fn external(&self) -> &Arc<External> {
        self.clock.external.get_or_init(|| {
            Arc::new(External::new(
                self.sample_rate().get(),
                self.channels().get() as usize,
            ))
        })
    }

    pub(super) fn prepare_gain(
        &self,
        path: &Path,
        prepare: Prepare,
        cancelled: Option<&AtomicBool>,
    ) {
        prepare(path, self.external(), cancelled);
    }
}
impl Session {
    pub fn set_gain_preparation(&mut self, callback: Option<Prepare>) {
        self.prepare_gain = callback;
        self.cancel_preload();
    }
    pub fn external(&self) -> Option<Arc<External>> {
        if self.direct {
            return None;
        }
        let (ch, rate) = self.format?;
        Some(
            self.clock
                .external
                .get_or_init(|| Arc::new(External::new(rate.get(), ch.get() as usize)))
                .clone(),
        )
    }
}
#[test]
fn late_and_invalid_output_use_input() {
    let audio = External::new(8000, 1);
    let ring = audio.attach().unwrap();
    let mut delay = 0;
    audio.gain_db(-6.020599913);
    ring.enabled.store(true, Ordering::Release);
    for _ in 0..800 {
        assert_eq!(audio.process(0.5, 0, &mut delay), 0.)
    }
    assert!((audio.process(0., 0, &mut delay) - 0.25).abs() < 0.00001);
    ring.output[1].store(0.75f32.to_bits(), Ordering::Relaxed);
    ring.output[2].store(f32::NAN.to_bits(), Ordering::Relaxed);
    ring.processed.store(3, Ordering::Release);
    assert_eq!(audio.process(0., 0, &mut delay), 0.75);
    assert!((audio.process(0., 0, &mut delay) - 0.25).abs() < 0.00001);
}

#[test]
fn drain_preserves_short_audio_and_seeks_clear_delay() {
    let samples = rodio::buffer::SamplesBuffer::new(
        2.try_into().unwrap(),
        44100.try_into().unwrap(),
        vec![0.5; 256],
    );
    let mut source = Effects::new(Box::new(samples), Arc::new(Controls::default())).unwrap();
    source.prepare_gain(
        Path::new("test"),
        |_, audio, _| {
            audio.gain_db(-6.020599913);
            audio
                .attach()
                .unwrap()
                .enabled
                .store(true, Ordering::Release)
        },
        Some(&AtomicBool::new(false)),
    );
    assert_eq!(source.next(), Some(0.));
    source.try_seek(Duration::ZERO).unwrap();
    let data = source.collect::<Vec<_>>();
    assert_eq!(data.len(), 8820 + 256);
    assert!(data[..8820].iter().all(|x| *x == 0.));
    assert!(data[8820..].iter().all(|x| (*x - 0.25).abs() < 0.00001));
}
