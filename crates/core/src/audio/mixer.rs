use std::f64::consts::FRAC_PI_2;

#[unsafe(no_mangle)]
pub extern "C" fn yarixamp_track_gain(db: f64, limit: f64) -> f32 {
    if db.is_finite() {
        10f64.powf(db.min(limit) / 20.) as f32
    } else {
        1.
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn yarixamp_crossfade_due(end: f64, time: f64, duration: f64) -> bool {
    duration > 0. && end > 2. * duration && end - time <= duration
}

#[repr(C)]
pub struct Levels {
    pub incoming: f32,
    pub outgoing: f32,
}

#[unsafe(no_mangle)]
pub extern "C" fn yarixamp_crossfade(progress: f64, incoming: f32, outgoing: f32) -> Levels {
    let (a, b) = (progress.clamp(0., 1.) * FRAC_PI_2).sin_cos();
    Levels {
        incoming: a as f32 * incoming,
        outgoing: b as f32 * outgoing,
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn yarixamp_fade(progress: f64, start: f32, target: f32) -> f32 {
    let t = progress.clamp(0., 1.);
    start + (target - start) * (t * t * (3. - 2. * t)) as f32
}

pub fn stereo(pan: f32) -> [f32; 2] {
    [1. - pan.clamp(0., 1.), 1. + pan.clamp(-1., 0.)]
}

#[test]
fn transitions() {
    assert!(!yarixamp_crossfade_due(4., 3., 2.));
    assert!(yarixamp_crossfade_due(5., 3., 2.));
    for i in 0..101 {
        let p = yarixamp_crossfade(i as f64 / 100., 1., 1.);
        assert!((p.incoming * p.incoming + p.outgoing * p.outgoing - 1.).abs() < 1e-6);
    }
    assert_eq!(yarixamp_fade(0.5, 1., 0.), 0.5);
    assert_eq!(stereo(-1.), [1., 0.]);
}

use std::{
    sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed},
    time::Instant,
};

/// A single control thread publishes ramps. Render takes one snapshot per block.
#[derive(Clone, Copy)]
struct Ramp {
    start: f64,
    length: f64,
    from: f32,
    to: f32,
}
impl Ramp {
    fn progress(self, now: f64) -> f64 {
        if self.length <= 0. {
            1.
        } else {
            ((now - self.start) / self.length).clamp(0., 1.)
        }
    }
    fn level(self, now: f64) -> f32 {
        yarixamp_fade(self.progress(now), self.from, self.to)
    }
}
struct Automation {
    time: AtomicU64,
    length: AtomicU64,
    from: AtomicU32,
    to: AtomicU32,
}
impl Automation {
    fn new() -> Self {
        Self {
            time: 0.into(),
            length: 0.into(),
            from: 1f32.to_bits().into(),
            to: 1f32.to_bits().into(),
        }
    }
    fn read(&self) -> Ramp {
        Ramp {
            start: f64::from_bits(self.time.load(Relaxed)),
            length: f64::from_bits(self.length.load(Relaxed)),
            from: f32::from_bits(self.from.load(Relaxed)),
            to: f32::from_bits(self.to.load(Relaxed)),
        }
    }
    fn set(&self, now: f64, length: f64, from: f32, to: f32) {
        self.time.store(now.to_bits(), Relaxed);
        self.length.store(length.to_bits(), Relaxed);
        self.from.store(from.to_bits(), Relaxed);
        self.to.store(to.to_bits(), Relaxed);
    }
}

pub struct Mix {
    pub(crate) player: crate::player::Player,
    pub(super) monitor: super::graph::Monitor,
    epoch: Instant,
    fade: Automation,
    overlap: Automation,
    revision: AtomicU64,
}
impl Mix {
    fn now(&self) -> f64 {
        self.epoch.elapsed().as_secs_f64()
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn yarixamp_mix_new() -> *mut Mix {
    Box::into_raw(Box::new(Mix {
        player: Default::default(),
        monitor: super::graph::Monitor::new(),
        epoch: Instant::now(),
        fade: Automation::new(),
        overlap: Automation::new(),
        revision: 0.into(),
    }))
}
/// # Safety
/// Free once after detaching the render block.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn yarixamp_mix_free(ptr: *mut Mix) {
    if !ptr.is_null() {
        unsafe { drop(Box::from_raw(ptr)) }
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn yarixamp_master(m: &Mix, level: f32) {
    m.player.set_volume(level)
}
#[unsafe(no_mangle)]
pub extern "C" fn yarixamp_fade_level(m: &Mix) -> f32 {
    m.fade.read().level(m.now())
}
#[unsafe(no_mangle)]
pub extern "C" fn yarixamp_remaining(m: &Mix, cross: bool) -> f64 {
    let r = if cross {
        m.overlap.read()
    } else {
        m.fade.read()
    };
    (r.start + r.length - m.now()).max(0.)
}
/// For overlaps, target is the incoming deck index (0 or 1).
#[unsafe(no_mangle)]
pub extern "C" fn yarixamp_transition(m: &Mix, cross: bool, target: f32, seconds: f64) {
    use std::sync::atomic::Ordering::SeqCst;
    if !seconds.is_finite() || !target.is_finite() {
        return;
    }
    let now = m.now();
    m.revision.fetch_add(1, SeqCst);
    if cross {
        m.overlap.set(now, seconds, 0., target)
    } else {
        m.fade
            .set(now, seconds, m.fade.read().level(now), target.clamp(0., 1.))
    }
    m.revision.fetch_add(1, SeqCst);
}

#[derive(Clone, Copy)]
struct Block {
    fade: Ramp,
    overlap: Ramp,
}
pub struct RenderMix {
    last: Block,
}
impl RenderMix {
    pub(super) fn new(m: &Mix) -> Self {
        Self {
            last: Block {
                fade: m.fade.read(),
                overlap: m.overlap.read(),
            },
        }
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn yarixamp_render_new(m: &Mix) -> *mut RenderMix {
    Box::into_raw(Box::new(RenderMix::new(m)))
}
/// # Safety
/// Release the render state once after the unit stops.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn yarixamp_render_free(ptr: *mut RenderMix) {
    if !ptr.is_null() {
        unsafe { drop(Box::from_raw(ptr)) }
    }
}

/// # Safety
/// Each array holds channels planar buffers of frames samples. The first
/// deck is also the output. Its planes must be exclusive and disjoint.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn yarixamp_sum(
    m: &Mix,
    state: &mut RenderMix,
    out: *const *mut f32,
    second: *const *const f32,
    radio: *const *const f32,
    channels: usize,
    frames: usize,
    rate: f64,
) {
    use std::sync::atomic::{
        Ordering::{Acquire, SeqCst},
        fence,
    };
    if channels > 8
        || frames > 65536
        || out.is_null()
        || second.is_null()
        || radio.is_null()
        || !rate.is_finite()
        || rate <= 0.
    {
        return;
    }
    // Never spin on the audio thread. Keep the previous ramps during a concurrent update.
    let seq = m.revision.load(Acquire);
    let snapshot = Block {
        fade: m.fade.read(),
        overlap: m.overlap.read(),
    };
    fence(SeqCst);
    if seq & 1 == 0 && m.revision.load(Relaxed) == seq {
        state.last = snapshot
    }
    let Block { fade, overlap } = state.last;
    let now = m.now();
    for i in 0..frames {
        let t = now + i as f64 / rate;
        let gain = fade.level(t);
        let (a, b, r) = if overlap.length > 0. {
            let levels = yarixamp_crossfade(overlap.progress(t), gain, gain);
            let (new, old) = (levels.incoming, levels.outgoing);
            if overlap.to == 0. {
                (new, old, new)
            } else {
                (old, new, new)
            }
        } else {
            (gain, gain, gain)
        };
        for c in 0..channels {
            unsafe {
                let dst = (*out.add(c)).add(i);
                *dst = *dst * a + *(*second.add(c)).add(i) * b + *(*radio.add(c)).add(i) * r;
            }
        }
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn yarixamp_volume(m: &Mix) -> f32 {
    m.player.volume()
}

/// # Safety
/// The render thread owns the writable buffer of frames samples.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn yarixamp_scale(gain: f32, plane: *mut f32, frames: usize) {
    if gain == 1. || plane.is_null() {
        return;
    }
    for x in unsafe { std::slice::from_raw_parts_mut(plane, frames) } {
        *x *= gain
    }
}

#[test]
fn three_inputs_master_and_deck_swap() {
    unsafe {
        let mix = yarixamp_mix_new();
        let m = &*mix;
        let render = yarixamp_render_new(m);
        let render_block = || {
            let mut a = [0.125; 8];
            let b = [0.25; 8];
            let r = [0.5; 8];
            yarixamp_sum(
                m,
                &mut *render,
                &a.as_mut_ptr(),
                &b.as_ptr(),
                &r.as_ptr(),
                1,
                8,
                48000.,
            );
            a
        };
        let mut sum = render_block();
        assert_eq!(sum, [0.875; 8]);
        yarixamp_master(m, 0.5);
        yarixamp_scale(yarixamp_volume(m), sum.as_mut_ptr(), 8);
        assert_eq!(sum, [0.4375; 8]);
        yarixamp_master(m, 0.);
        yarixamp_scale(yarixamp_volume(m), sum.as_mut_ptr(), 8);
        assert_eq!(sum, [0.; 8]);
        assert_eq!(render_block(), [0.875; 8]);
        for (deck, expected) in [(0., 0.625), (1., 0.75)] {
            yarixamp_transition(m, true, deck, 1.);
            m.overlap.set(-2., 1., 0., deck);
            assert_eq!(render_block(), [expected; 8]);
        }
        yarixamp_transition(m, true, 0., 0.);
        yarixamp_transition(m, false, 0., 0.);
        assert_eq!(render_block(), [0.; 8]);
        yarixamp_transition(m, false, 1., 10.);
        let block = render_block();
        assert!(block[0] < block[7]);
        assert!(yarixamp_remaining(m, false) > 0.);
        yarixamp_render_free(render);
        yarixamp_mix_free(mix);
    }
}
