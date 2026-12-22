use rustfft::{Fft, FftPlanner, num_complex::Complex32 as C};
use std::{f32::consts::TAU, slice, sync::Arc};

pub struct Analyzer {
    fft: Arc<dyn Fft<f32>>,
    window: Vec<f32>,
    data: Vec<C>,
    scratch: Vec<C>,
}

#[unsafe(no_mangle)]
pub extern "C" fn yarixamp_fft_new(n: usize) -> *mut Analyzer {
    Analyzer::new(n).map_or(std::ptr::null_mut(), |a| Box::into_raw(Box::new(a)))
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
}
/// # Safety
/// Release the handle once after the last analysis.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn yarixamp_fft_free(ptr: *mut Analyzer) {
    if !ptr.is_null() {
        unsafe { drop(Box::from_raw(ptr)) }
    }
}

/// # Safety
/// Provide exclusive state and disjoint output slices. Each input plane must
/// contain start + frames samples and remain valid for the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn yarixamp_fft(
    ptr: *mut Analyzer,
    planes: *const *const f32,
    count: usize,
    start: usize,
    frames: usize,
    gain: f32,
    bars: *mut f32,
    b: usize,
    wave: *mut f32,
    w: usize,
    step: usize,
) -> bool {
    if ptr.is_null()
        || planes.is_null()
        || count == 0
        || count > 256
        || frames == 0
        || start.checked_add(frames).is_none()
        || b > 65536
        || w > 65536
        || !gain.is_finite()
        || (b > 0 && bars.is_null())
        || (w > 0 && wave.is_null())
    {
        return false;
    }
    let a = unsafe { &mut *ptr };
    let bars = if b == 0 {
        &mut []
    } else {
        unsafe { slice::from_raw_parts_mut(bars, b) }
    };
    let wave = if w == 0 {
        &mut []
    } else {
        unsafe { slice::from_raw_parts_mut(wave, w) }
    };
    bars.fill(0.);
    wave.fill(0.);
    let inputs = unsafe { slice::from_raw_parts(planes, count) };
    if inputs.iter().any(|p| p.is_null()) {
        return false;
    }
    let channel = |i: usize| unsafe { slice::from_raw_parts(inputs[i].add(start), frames) };
    if !(0..count.min(2)).any(|i| channel(i).iter().any(|v| v.abs() > 1e-5)) {
        return false;
    }
    if step > 0 && w <= frames / step {
        let (l, r) = (channel(0), channel(1.min(count - 1)));
        for (i, x) in wave.iter_mut().enumerate() {
            *x = ((l[i * step] + r[i * step]) * 0.5 * gain).clamp(-1., 1.)
        }
    }
    let n = a.data.len();
    if frames < n || b == 0 {
        return true;
    }
    a.data.fill(C::default());
    for i in 0..count {
        for (x, y) in a.data.iter_mut().zip(channel(i)) {
            x.re += y
        }
    }
    for (x, y) in a.data.iter_mut().zip(&a.window) {
        x.re *= y * gain / count as f32
    }
    a.bands(bars);
    true
}

impl Analyzer {
    #[cfg(feature = "local-playback")]
    pub(crate) fn mono(&mut self, samples: &[f32], bars: &mut [f32]) {
        assert_eq!(samples.len(), self.data.len());
        for ((x, s), w) in self.data.iter_mut().zip(samples).zip(&self.window) {
            *x = C::new(s * w, 0.);
        }
        self.bands(bars)
    }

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
}

/// # Safety
/// Provide exclusive analyzer state, n strided input samples and n/2 writable bins.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn yarixamp_bins(
    ptr: *mut Analyzer,
    input: *const f32,
    stride: usize,
    db: *mut f32,
) {
    if ptr.is_null() || input.is_null() || db.is_null() || !(1..=2).contains(&stride) {
        return;
    }
    let a = unsafe { &mut *ptr };
    for (i, (x, w)) in a.data.iter_mut().zip(&a.window).enumerate() {
        *x = C::new(unsafe { *input.add(i * stride) } * w, 0.);
    }
    a.fft.process_with_scratch(&mut a.data, &mut a.scratch);
    let bins = unsafe { slice::from_raw_parts_mut(db, a.data.len() / 2) };
    for (y, x) in bins.iter_mut().zip(&a.data) {
        *y = 10. * x.norm_sqr().max(1e-12).log10();
    }
}

#[test]
fn stereo_bin_scale() {
    let a = yarixamp_fft_new(1024);
    let mut samples = [0.; 2048];
    for i in 0..1024 {
        samples[i * 2 + 1] = 0.5 * (TAU * 32. * i as f32 / 1024.).sin()
    }
    let mut db = [0.; 512];
    unsafe {
        yarixamp_bins(a, samples.as_ptr().add(1), 2, db.as_mut_ptr());
        yarixamp_fft_free(a);
    }
    assert!((db[32] + 6.0206).abs() < 0.001 && db[12] < -90.);
}
