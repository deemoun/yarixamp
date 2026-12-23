//! The classic visualizer input format and render adapters.
use crate::audio::analyzer::Analyzer;
use std::ffi::{c_char, c_void};

pub struct VisData {
    fft: Analyzer,
    history: [f32; 2048],
    peak: i32,
    decay: i32,
    previous: i32,
}
impl Default for VisData {
    fn default() -> Self {
        Self {
            fft: Analyzer::new(1024).unwrap(),
            history: [0.; 2048],
            peak: 0,
            decay: 0,
            previous: 0,
        }
    }
}
impl VisData {
    pub fn append(&mut self, stereo: &[f32]) {
        let n = stereo.len().min(2048);
        self.history.copy_within(n.., 0);
        self.history[2048 - n..].copy_from_slice(&stereo[stereo.len() - n..]);
    }
    pub fn analyze(&mut self, bytes: &mut [u8; 2304]) -> bool {
        let mut level = 0;
        for ch in 0..2 {
            let mut bins = [0.; 512];
            self.fft.stereo_bins(&self.history[ch..], &mut bins);
            let mut sum = 0;
            for i in 0..576 {
                bytes[ch * 576 + i] = ((bins[i * 512 / 576] + 60.) / 60. * 255.) as u8;
                let sample = (self.history[(448 + i) * 2 + ch] * 127.).clamp(-127., 127.) as i8;
                bytes[(ch + 2) * 576 + i] = sample as u8;
                sum += i32::from(sample).abs();
            }
            level = level.max(sum);
        }
        // AVS 2.81d standard beat detection.
        self.peak = (self.peak * 125 + self.decay * 3) / 128;
        if level >= self.peak * 34 / 32 && level > 576 * 16 {
            self.peak = (level + self.previous) / 2;
            self.previous = level;
            return true;
        }
        self.decay = if level > self.decay {
            level
        } else {
            self.decay * 14 / 16
        };
        false
    }
}
pub type GoomRender =
    unsafe extern "C" fn(*const f32, u32, i32, f32, *const c_char, *const c_char) -> *const u32;
/// # Safety
/// The initialized GOOM singleton owns the result until the next call. Supply frames stereo pairs.
pub unsafe fn goom_frame(
    render: GoomRender,
    pcm: *const f32,
    frames: usize,
    effect: i32,
) -> *const u32 {
    let n = frames.min(512);
    unsafe {
        render(
            pcm.wrapping_add((frames - n) * 2),
            n as u32,
            effect,
            -1.,
            std::ptr::null(),
            std::ptr::null(),
        )
    }
}
pub type MilkInput = unsafe extern "C" fn(*mut c_void, *const f32, u32, i32);
/// # Safety
/// Use a live projectM instance with its GL context current and frames stereo pairs.
pub unsafe fn milk_input(
    add: MilkInput,
    handle: *mut c_void,
    pcm: *const f32,
    frames: usize,
    max: u32,
) {
    let n = frames.min(max as usize);
    if n > 0 {
        unsafe { add(handle, pcm.add((frames - n) * 2), n as u32, 2) }
    }
}

#[test]
fn legacy_stereo_and_beat() {
    let mut v = VisData::default();
    let mut bytes = [0; 2304];
    assert!(!v.analyze(&mut bytes));
    assert_eq!(bytes, [0; 2304]);
    let mut pcm = [0.; 2048];
    for (i, p) in pcm.chunks_mut(2).enumerate() {
        p[0] = (i as f32 * std::f32::consts::TAU / 32.).sin();
    }
    v.append(&pcm);
    assert!(v.analyze(&mut bytes));
    assert!(bytes[36] > 250);
    assert!(
        bytes[576..1152]
            .iter()
            .chain(&bytes[1728..])
            .all(|&b| b == 0)
    );
}

/// # Safety
/// The two inputs and disjoint output contain count pixels.
pub unsafe fn vis_blend(a: *const u32, b: *const u32, out: *mut u32, count: usize, mix: u32) {
    let mix = mix.min(256);
    for i in 0..count {
        let (a, b) = unsafe { (*a.add(i), *b.add(i)) };
        let channel = |mask| (((a & mask) * (256 - mix) + (b & mask) * mix) >> 8) & mask;
        unsafe { *out.add(i) = channel(0xff00ff) | channel(0xff00) }
    }
}
