//! The classic visualizer input format and render adapters shared by the two Mac hosts.
use crate::audio::analyzer::{Analyzer, yarixamp_bins};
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
            unsafe {
                yarixamp_bins(
                    &mut self.fft,
                    self.history[ch..].as_ptr(),
                    2,
                    bins.as_mut_ptr(),
                )
            }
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
#[unsafe(no_mangle)]
pub extern "C" fn yarixamp_vis_new() -> *mut VisData {
    Box::into_raw(Box::default())
}
/// # Safety
/// Release a live handle exactly once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn yarixamp_vis_free(v: *mut VisData) {
    unsafe { drop(Box::from_raw(v)) }
}
/// # Safety
/// Pass a live, exclusive handle and frames interleaved stereo pairs.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn yarixamp_vis_append(v: *mut VisData, pcm: *const f32, frames: usize) {
    unsafe { (*v).append(std::slice::from_raw_parts(pcm, frames * 2)) }
}
/// # Safety
/// Pass a live, exclusive handle and a writable AVS buffer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn yarixamp_vis_analyze(v: *mut VisData, bytes: *mut [u8; 2304]) -> bool {
    unsafe { (*v).analyze(&mut *bytes) }
}
pub type GoomRender =
    unsafe extern "C" fn(*const f32, u32, i32, f32, *const c_char, *const c_char) -> *const u32;
/// # Safety
/// The initialized GOOM singleton owns the result until the next call. Supply frames stereo pairs.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn yarixamp_goom_frame(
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
#[unsafe(no_mangle)]
pub unsafe extern "C" fn yarixamp_milk_input(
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

/// The fallback host only lends its tap buffer under a lock. Copy before rendering.
#[derive(Default)]
pub struct Frame(Vec<f32>);
#[unsafe(no_mangle)]
pub extern "C" fn yarixamp_frame_new() -> *mut Frame {
    Box::into_raw(Box::new(Frame(Vec::with_capacity(4096))))
}
/// # Safety
/// Release a live handle exactly once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn yarixamp_frame_free(ptr: *mut Frame) {
    unsafe { drop(Box::from_raw(ptr)) }
}
/// # Safety
/// Pass an exclusive handle and frames stereo pairs, or null to clear.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn yarixamp_frame_copy(ptr: *mut Frame, pcm: *const f32, frames: usize) {
    let buf = unsafe { &mut (*ptr).0 };
    buf.clear();
    if !pcm.is_null() {
        let n = frames.min(buf.capacity() / 2);
        buf.extend_from_slice(unsafe {
            std::slice::from_raw_parts(pcm.add(2 * (frames - n)), 2 * n)
        });
    }
}
/// # Safety
/// Use a live buffer with the initialized singleton on its render thread.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn yarixamp_frame_goom(
    ptr: *const Frame,
    render: GoomRender,
    effect: i32,
) -> *const u32 {
    let buf = unsafe { &(*ptr).0 };
    unsafe { yarixamp_goom_frame(render, buf.as_ptr(), buf.len() / 2, effect) }
}
/// # Safety
/// Use the matching live projectM instance and its current OpenGL context.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn yarixamp_frame_milk(
    ptr: *mut Frame,
    handle: *mut c_void,
    add: MilkInput,
    max: u32,
    draw: unsafe extern "C" fn(*mut c_void),
) {
    let buf = unsafe { &mut (*ptr).0 };
    unsafe {
        yarixamp_milk_input(add, handle, buf.as_ptr(), buf.len() / 2, max);
        draw(handle)
    }
    buf.clear();
}
/// # Safety
/// The two inputs and disjoint output contain count pixels.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn yarixamp_vis_blend(
    a: *const u32,
    b: *const u32,
    out: *mut u32,
    count: usize,
    mix: u32,
) {
    let mix = mix.min(256);
    for i in 0..count {
        let (a, b) = unsafe { (*a.add(i), *b.add(i)) };
        let channel = |mask| (((a & mask) * (256 - mix) + (b & mask) * mix) >> 8) & mask;
        unsafe { *out.add(i) = channel(0xff00ff) | channel(0xff00) }
    }
}
