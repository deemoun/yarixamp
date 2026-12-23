use rustfft::{Fft, FftPlanner, num_complex::Complex32 as C};
use std::{f32::consts::TAU, sync::Arc};

pub struct Analyzer {
    fft: Arc<dyn Fft<f32>>,
    window: Vec<f32>,
    data: Vec<C>,
    scratch: Vec<C>,
}

impl Analyzer {
    pub fn new(n: usize) -> Option<Self> {
        if !n.is_power_of_two() || !(4..=65536).contains(&n) {
            return None;
        }
        let fft = FftPlanner::new().plan_fft_forward(n);
        Some(Self {
            scratch: vec![C::default(); fft.get_inplace_scratch_len()],
            fft,
            data: vec![C::default(); n],
            // Normalize a bin-centered full-scale sine to unity.
            window: (0..n)
                .map(|i| (1. - (TAU * i as f32 / n as f32).cos()) * 2. / n as f32)
                .collect(),
        })
    }
    #[cfg(feature = "local-playback")]
    pub(crate) fn mono(&mut self, samples: &[f32], bars: &mut [f32]) {
        assert_eq!(samples.len(), self.data.len());
        for ((x, s), w) in self.data.iter_mut().zip(samples).zip(&self.window) {
            *x = C::new(s * w, 0.);
        }
        self.bands(bars)
    }

    #[cfg(feature = "local-playback")]
    fn bands(&mut self, bars: &mut [f32]) {
        let n = self.data.len();
        let b = bars.len();
        self.fft
            .process_with_scratch(&mut self.data, &mut self.scratch);
        let bin = |i: usize| i * i * (n / 2) / (b * b);
        for (i, bar) in bars.iter_mut().enumerate() {
            let lo = bin(i).clamp(1, n / 2 - 1);
            let hi = bin(i + 1).max(lo + 1);
            let power = self.data[lo..hi]
                .iter()
                .map(|x| x.norm_sqr())
                .fold(1e-10, f32::max);
            *bar = (1. + power.log10() / 6.).clamp(0., 1.);
        }
    }

    pub(crate) fn stereo_bins(&mut self, input: &[f32], bins: &mut [f32]) {
        assert_eq!(bins.len(), self.data.len() / 2);
        for (i, (x, w)) in self.data.iter_mut().zip(&self.window).enumerate() {
            *x = C::new(input[2 * i] * w, 0.);
        }
        self.fft
            .process_with_scratch(&mut self.data, &mut self.scratch);
        for (y, x) in bins.iter_mut().zip(&self.data) {
            *y = 10. * x.norm_sqr().max(1e-12).log10();
        }
    }
}
#[test]
fn stereo_bin_scale() {
    let mut a = Analyzer::new(1024).unwrap();
    let mut samples = [0.; 2048];
    for i in 0..1024 {
        samples[i * 2 + 1] = 0.5 * (TAU * 32. * i as f32 / 1024.).sin()
    }
    let mut db = [0.; 512];
    a.stereo_bins(&samples[1..], &mut db);
    assert!((db[32] + 6.0206).abs() < 0.001 && db[12] < -90.);
}
