use super::pitch::Pitch;
use rustfft::FftPlanner;
use std::{
    f32::consts::TAU,
    sync::atomic::{AtomicU32, Ordering},
};

pub const BANDS: [f32; 10] = [
    60., 170., 310., 600., 1000., 3000., 6000., 12000., 14000., 16000.,
];

// Gains, preamp, EQ bypass, pitch in semitones, wet percent, room preset, balance and LFE mix.
pub struct Controls([AtomicU32; 17]);
impl Default for Controls {
    fn default() -> Self {
        let controls = Self(Default::default());
        controls.set(16, 0.5);
        controls
    }
}
impl Controls {
    pub fn set(&self, index: usize, value: f32) {
        if let Some(slot) = self.0.get(index)
            && value.is_finite()
        {
            slot.store(value.to_bits(), Ordering::Relaxed)
        }
    }
    pub(crate) fn get(&self, index: usize) -> f32 {
        f32::from_bits(self.0[index].load(Ordering::Relaxed))
    }
}

#[derive(Default, Clone, Copy)]
struct Peak {
    b0: f32,
    b1: f32,
    b2: f32,
    a2: f32,
}

impl Peak {
    fn new(rate: f32, hz: f32, db: f32) -> Option<Self> {
        if db == 0. || hz >= rate * 0.49 {
            return None;
        }
        let w = TAU * hz / rate;
        let a = 10f32.powf(db / 40.);
        let alpha = w.sin() / (2. * std::f32::consts::SQRT_2);
        let scale = 1. / (1. + alpha / a);
        Some(Self {
            b0: (1. + alpha * a) * scale,
            b1: -2. * w.cos() * scale,
            b2: (1. - alpha * a) * scale,
            a2: (1. - alpha / a) * scale,
        })
    }
    fn apply(&self, x: f32, z: &mut [f32; 2]) -> f32 {
        let y = self.b0 * x + z[0];
        z[0] = self.b1 * (x - y) + z[1];
        z[1] = self.b2 * x - self.a2 * y;
        y
    }
}

// Four decorrelated feedback delays with an orthogonal mixing matrix and high-frequency damping.
struct Room {
    lines: [Vec<f32>; 4],
    cursor: [usize; 4],
    low: [f32; 4],
    valid: usize,
}
impl Room {
    fn new(rate: f32, channel: usize) -> Self {
        Self {
            lines: [0.0297, 0.0371, 0.0411, 0.0437]
                .map(|s| vec![0.; (s * rate) as usize + channel * 13]),
            cursor: [0; 4],
            low: [0.; 4],
            valid: 0,
        }
    }
    fn clear(&mut self) {
        self.valid = 0;
        self.low.fill(0.);
    }
    fn sample(&mut self, x: f32, preset: usize) -> f32 {
        let (size, feedback, damping) = [
            (0.43, 0.55, 0.45),
            (0.6, 0.64, 0.4),
            (0.8, 0.72, 0.4),
            (0.88, 0.8, 0.35),
            (1., 0.85, 0.3),
            (0.66, 0.84, 0.16),
            (1., 0.92, 0.26),
        ][preset];
        let mut sum = 0.;
        for i in 0..4 {
            let line = &self.lines[i];
            let length = (line.len() as f32 * size) as usize;
            let tap = if self.valid >= length {
                line[(self.cursor[i] + line.len() - length) % line.len()]
            } else {
                0.
            };
            self.low[i] = tap + (self.low[i] - tap) * damping;
            sum += self.low[i];
        }
        for i in 0..4 {
            let line = &mut self.lines[i];
            line[self.cursor[i]] = x * 0.5 + feedback * (self.low[i] - sum * 0.5);
            self.cursor[i] = (self.cursor[i] + 1) % line.len();
        }
        self.valid = self.valid.saturating_add(1);
        sum * 0.5
    }
}

struct Channel {
    z: [[f32; 2]; 10],
    room: Room,
    pitch: Pitch,
}

pub struct Processor {
    channels: Vec<Channel>,
    rate: f32,
    gains: [f32; 10],
    filters: [Option<Peak>; 10],
    preamp: f32,
    mix: [f32; 2],
    pitch: f32,
    wet: f32,
    preset: usize,
}

impl Processor {
    pub fn new(rate: u32, count: usize) -> Option<Self> {
        if !(1000..=768000).contains(&rate) || !(1..=8).contains(&count) {
            return None;
        }
        let rate = rate as f32;
        let mut planner = FftPlanner::new();
        let channels = (0..count)
            .map(|c| Channel {
                z: [[0.; 2]; 10],
                room: Room::new(rate, c),
                pitch: Pitch::new(&mut planner),
            })
            .collect();
        Some(Self {
            channels,
            rate,
            gains: [0.; 10],
            filters: [None; 10],
            preamp: 1.,
            mix: [1.; 2],
            pitch: 1.,
            wet: 0.,
            preset: 0,
        })
    }

    pub fn reset(&mut self) {
        for c in &mut self.channels {
            c.z.fill([0.; 2]);
            c.room.clear();
            c.pitch.clear();
        }
    }

    pub fn update(&mut self, params: &Controls) {
        self.mix = super::mixer::stereo(params.get(15));
        let bypass = params.get(11) != 0.;
        self.preamp = if bypass {
            1.
        } else {
            10f32.powf(params.get(10).clamp(-12., 12.) / 20.)
        };
        for (i, &hz) in BANDS.iter().enumerate() {
            let db = if bypass {
                0.
            } else {
                params.get(i).clamp(-12., 12.)
            };
            if self.gains[i] != db {
                self.gains[i] = db;
                self.filters[i] = Peak::new(self.rate, hz, db);
                for c in &mut self.channels {
                    c.z[i] = [0.; 2];
                }
            }
        }
        let pitch = 2f32.powf(params.get(12).clamp(-36., 36.) / 12.);
        let wet = params.get(13).clamp(0., 100.) / 100.;
        self.preset = params.get(14).clamp(0., 6.) as usize;
        if self.pitch != 1. && pitch == 1. {
            for c in &mut self.channels {
                c.pitch.clear()
            }
        }
        if self.wet != 0. && wet == 0. {
            for c in &mut self.channels {
                c.room.clear()
            }
        }
        self.pitch = pitch;
        self.wet = wet;
    }

    pub fn process(&mut self, channel: usize, buffer: &mut [f32]) {
        let gain = self.preamp
            * if self.channels.len() == 2 {
                self.mix.get(channel).copied().unwrap_or(1.)
            } else {
                1.
            };
        let Some(c) = self.channels.get_mut(channel) else {
            return;
        };
        if gain != 1. {
            for x in &mut *buffer {
                *x *= gain;
            }
        }
        for (filter, z) in self.filters.iter().zip(&mut c.z) {
            if let Some(f) = filter {
                for x in &mut *buffer {
                    *x = f.apply(*x, z);
                }
            }
        }
        if self.pitch != 1. {
            for x in &mut *buffer {
                *x = c.pitch.sample(*x, self.pitch);
            }
        }
        if self.wet != 0. {
            for x in buffer {
                *x += self.wet * (c.room.sample(*x, self.preset) - *x);
            }
        }
    }
}
