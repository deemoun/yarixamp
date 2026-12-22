//! Streaming phase vocoder with four overlapping Hann windows.
use rustfft::{Fft, FftPlanner, num_complex::Complex32 as C};
use std::{f32::consts::TAU, sync::Arc};

const N: usize = 1024;
const HOP: usize = N / 4;
const BINS: usize = N / 2 + 1;

pub(super) struct Pitch {
    forward: Arc<dyn Fft<f32>>,
    inverse: Arc<dyn Fft<f32>>,
    window: Vec<f32>,
    input: Vec<f32>,
    output: Vec<f32>,
    spectrum: Vec<C>,
    shifted: Vec<C>,
    scratch: Vec<C>,
    previous: Vec<f32>,
    phase: Vec<f32>,
    offset: usize,
}

impl Pitch {
    pub fn new(planner: &mut FftPlanner<f32>) -> Self {
        let forward = planner.plan_fft_forward(N);
        let inverse = planner.plan_fft_inverse(N);
        let scratch = vec![
            C::default();
            forward
                .get_inplace_scratch_len()
                .max(inverse.get_inplace_scratch_len())
        ];
        Self {
            forward,
            inverse,
            scratch,
            window: (0..N)
                .map(|i| 0.5 - 0.5 * (TAU * i as f32 / N as f32).cos())
                .collect(),
            input: vec![0.; N],
            output: vec![0.; N],
            spectrum: vec![C::default(); N],
            shifted: vec![C::default(); N],
            previous: vec![0.; BINS],
            phase: vec![0.; BINS],
            offset: 0,
        }
    }
    pub fn clear(&mut self) {
        self.input.fill(0.);
        self.output.fill(0.);
        self.previous.fill(0.);
        self.phase.fill(0.);
        self.offset = 0;
    }
    pub fn sample(&mut self, x: f32, ratio: f32) -> f32 {
        let y = self.output[self.offset];
        self.input[N - HOP + self.offset] = x;
        self.offset += 1;
        if self.offset == HOP {
            self.offset = 0;
            self.process(ratio);
        }
        y
    }
    fn process(&mut self, ratio: f32) {
        for i in 0..N {
            self.spectrum[i] = C::new(self.input[i] * self.window[i], 0.);
        }
        self.forward
            .process_with_scratch(&mut self.spectrum, &mut self.scratch);
        self.shifted.fill(C::default());
        for i in 0..BINS {
            let z = self.spectrum[i];
            let angle = z.arg();
            let expected = TAU * HOP as f32 / N as f32 * i as f32;
            let delta = angle - self.previous[i] - expected;
            self.previous[i] = angle;
            let advance = expected + delta - TAU * (delta / TAU).round();
            self.phase[i] = (self.phase[i] + advance * ratio) % TAU;
            let dst = (i as f32 * ratio).round() as usize;
            if dst < BINS {
                self.shifted[dst] += C::from_polar(z.norm(), self.phase[i]);
            }
        }
        for k in 1..N / 2 {
            self.shifted[N - k] = self.shifted[k].conj();
        }
        self.inverse
            .process_with_scratch(&mut self.shifted, &mut self.scratch);
        self.output.copy_within(HOP.., 0);
        self.output[N - HOP..].fill(0.);
        for i in 0..N {
            self.output[i] += self.shifted[i].re * self.window[i] / (1.5 * N as f32);
        }
        self.input.copy_within(HOP.., 0);
    }
}
