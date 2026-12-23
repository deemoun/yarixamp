use std::f64::consts::FRAC_PI_2;

pub fn crossfade_due(end: f64, time: f64, duration: f64) -> bool {
    duration > 0. && end > 2. * duration && end - time <= duration
}

pub struct Levels {
    pub incoming: f32,
    pub outgoing: f32,
}

pub fn crossfade(progress: f64, incoming: f32, outgoing: f32) -> Levels {
    let (a, b) = (progress.clamp(0., 1.) * FRAC_PI_2).sin_cos();
    Levels {
        incoming: a as f32 * incoming,
        outgoing: b as f32 * outgoing,
    }
}

pub fn fade(progress: f64, start: f32, target: f32) -> f32 {
    let t = progress.clamp(0., 1.);
    start + (target - start) * (t * t * (3. - 2. * t)) as f32
}

pub fn stereo(pan: f32) -> [f32; 2] {
    [1. - pan.clamp(0., 1.), 1. + pan.clamp(-1., 0.)]
}

#[test]
fn transitions() {
    assert!(!crossfade_due(4., 3., 2.));
    assert!(crossfade_due(5., 3., 2.));
    for i in 0..101 {
        let p = crossfade(i as f64 / 100., 1., 1.);
        assert!((p.incoming * p.incoming + p.outgoing * p.outgoing - 1.).abs() < 1e-6);
    }
    assert_eq!(fade(0.5, 1., 0.), 0.5);
    assert_eq!(stereo(-1.), [1., 0.]);
}
