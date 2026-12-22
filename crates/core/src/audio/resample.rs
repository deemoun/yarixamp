//! Producer-side windowed sinc resampling. Integer phase keeps duration independent of packet boundaries.
use std::f64::consts::PI;
const PHASES: usize = 256;
pub struct Converter {
    input: u64,
    output: u64,
    channels: usize,
    half: usize,
    kernel: Vec<f32>,
    samples: [Vec<f32>; 2],
    phase: u64,
}
impl Converter {
    fn new(input: u32, output: u32, channels: usize) -> Option<Self> {
        if !(1000..=768000).contains(&input)
            || !(8000..=384000).contains(&output)
            || !(1..=2).contains(&channels)
        {
            return None;
        }
        let ratio = (output as f64 / input as f64).min(1.);
        let half = (32. / ratio).ceil().min(512.) as usize;
        let cutoff = ratio * 0.94;
        let mut kernel = Vec::with_capacity(2 * half * PHASES);
        for p in 0..PHASES {
            let start = kernel.len();
            for j in 0..2 * half {
                let x = j as f64 + 1. - half as f64 - p as f64 / PHASES as f64;
                let angle = PI * x / half as f64;
                let window = 0.42 + 0.5 * angle.cos() + 0.08 * (2. * angle).cos();
                let sinc = if x == 0. {
                    cutoff
                } else {
                    (PI * x * cutoff).sin() / (PI * x)
                };
                kernel.push((window * sinc) as f32);
            }
            let total = kernel[start..].iter().sum::<f32>();
            for weight in &mut kernel[start..] {
                *weight /= total
            }
        }
        Some(Self {
            input: input.into(),
            output: output.into(),
            channels,
            half,
            kernel,
            samples: std::array::from_fn(|_| vec![0.; half - 1]),
            phase: 0,
        })
    }
    fn count(&self, n: usize, last: bool) -> usize {
        let available = (self.samples[0].len() + n + if last { self.half } else { 0 })
            .saturating_sub(2 * self.half - 1);
        (available as u64 * self.output)
            .saturating_sub(self.phase)
            .div_ceil(self.input) as usize
    }
    fn process(&mut self, src: &[&[f32]], dst: &mut [&mut [f32]], last: bool) {
        let mut next = self.phase;
        for ch in 0..self.channels {
            let samples = &mut self.samples[ch];
            samples.extend_from_slice(src[ch]);
            if last {
                samples.resize(samples.len() + self.half, 0.)
            }
            next = self.phase;
            for y in &mut *dst[ch] {
                let pos = (next / self.output) as usize;
                let phase = ((next % self.output) * PHASES as u64 / self.output) as usize;
                let taps = 2 * self.half;
                let weights = &self.kernel[phase * taps..(phase + 1) * taps];
                *y = samples[pos..pos + taps]
                    .iter()
                    .zip(weights)
                    .map(|(x, w)| x * w)
                    .sum();
                next += self.input;
            }
            samples.drain(..(next / self.output) as usize);
        }
        self.phase = next % self.output;
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn yarixamp_src_new(input: u32, output: u32, channels: u32) -> *mut Converter {
    Converter::new(input, output, channels as usize)
        .map(|c| Box::into_raw(Box::new(c)))
        .unwrap_or_default()
}
#[unsafe(no_mangle)]
pub extern "C" fn yarixamp_src_count(c: &Converter, frames: u32, last: bool) -> u32 {
    if frames > 1_048_576 {
        return u32::MAX;
    }
    c.count(frames as usize, last) as u32
}
/// # Safety
/// Use disjoint planes and the exact output count queried for this input.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn yarixamp_src_process(
    c: &mut Converter,
    l: *const f32,
    r: *const f32,
    n: u32,
    left: *mut f32,
    right: *mut f32,
    out: u32,
    last: bool,
) -> bool {
    use std::slice::{from_raw_parts, from_raw_parts_mut};
    if n > 1_048_576
        || out > 4_194_304
        || c.count(n as usize, last) != out as usize
        || l.is_null()
        || left.is_null()
        || (c.channels == 2 && (r.is_null() || right.is_null() || right == left))
    {
        return false;
    }
    unsafe {
        let src = from_raw_parts(l, n as usize);
        let dst = from_raw_parts_mut(left, out as usize);
        if c.channels == 1 {
            c.process(&[src], &mut [dst], last)
        } else {
            c.process(
                &[src, from_raw_parts(r, n as usize)],
                &mut [dst, from_raw_parts_mut(right, out as usize)],
                last,
            )
        }
    }
    true
}
/// # Safety
/// Release once after the producer finishes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn yarixamp_src_free(c: *mut Converter) {
    if !c.is_null() {
        unsafe { drop(Box::from_raw(c)) }
    }
}

#[test]
fn continuous_phase_and_alias_rejection() {
    fn convert(rate: u32, target: u32, freq: f64, chunk: usize) -> Vec<f32> {
        let mut c = Converter::new(rate, target, 1).unwrap();
        let input: Vec<_> = (0..rate)
            .map(|i| (2. * PI * i as f64 * freq / rate as f64).sin() as f32)
            .collect();
        let mut output = Vec::new();
        for (i, block) in input.chunks(chunk).enumerate() {
            let last = i * chunk + block.len() == input.len();
            let n = c.count(block.len(), last);
            let start = output.len();
            output.resize(start + n, 0.);
            c.process(&[block], &mut [&mut output[start..]], last);
        }
        assert_eq!(output.len(), target as usize);
        output
    }
    assert_eq!(
        convert(44100, 48000, 440., 137),
        convert(44100, 48000, 440., 44100)
    );
    let low = convert(48000, 16000, 1000., 127);
    let high = convert(48000, 16000, 12000., 127);
    assert!(low[100..15900].iter().any(|x| *x > 0.99));
    assert!(high[100..15900].iter().all(|x| x.abs() < 0.001));
}
