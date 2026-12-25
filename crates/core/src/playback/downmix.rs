//! Fold interleaved PCM after per-channel DSP and before Rodio discards excess channels.
use super::{Effects, Scope};
use crate::audio::mixer;
use rodio::{ChannelCount, SampleRate, Source, source::SeekError};
use std::{f32::consts::FRAC_1_SQRT_2 as K, sync::Arc, time::Duration};

impl Effects {
    pub(super) fn output(mut self, channels: u16) -> Box<dyn Source + Send> {
        let input = self.channels().get();
        if input <= 2 || channels >= input {
            return Box::new(self);
        }
        Box::new(Downmix {
            scope: self.scope.take(),
            source: self,
            input: input as usize,
            right: None,
        })
    }
}

// Standard PCM order: fronts, center, LFE, back pair, side pair.
// Normalize by the row sum to leave room for fully correlated full-scale inputs.
fn stereo(frame: &[f32], lfe: f32) -> [f32; 2] {
    let (left, right, common, weight) = match *frame {
        [l, r, c] => (l, r, K * c, 1. + K),
        [l, r, bl, br] => (l + K * bl, r + K * br, 0., 1. + K),
        [l, r, c, bl, br] => (l + K * bl, r + K * br, K * c, 1. + 2. * K),
        [l, r, c, sub, bl, br] => (l + K * bl, r + K * br, K * c + lfe * sub, 1. + 2. * K + lfe),
        [l, r, c, sub, b, sl, sr] => (
            l + K * sl,
            r + K * sr,
            K * c + lfe * sub + 0.5 * b,
            1.5 + 2. * K + lfe,
        ),
        [l, r, c, sub, bl, br, sl, sr] => (
            l + 0.5 * (bl + sl),
            r + 0.5 * (br + sr),
            K * c + lfe * sub,
            2. + K + lfe,
        ),
        _ => return [0.; 2],
    };
    [left, right].map(|v| {
        let sample = (v + common) / weight;
        if sample.is_finite() {
            sample.clamp(-1., 1.)
        } else {
            0.
        }
    })
}

struct Downmix {
    source: Effects,
    scope: Option<Arc<Scope>>,
    input: usize,
    right: Option<f32>,
}

impl Iterator for Downmix {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        if let Some(r) = self.right.take() {
            return Some(r);
        }
        let mut pcm = [0.; 8];
        let frame = pcm.get_mut(..self.input)?;
        for sample in frame.iter_mut() {
            let v = self.source.next()?;
            *sample = if v.is_finite() { v } else { 0. };
        }
        let controls = &self.source.controls;
        let [l, r] = stereo(frame, controls.get(16));
        let [lp, rp] = mixer::stereo(controls.get(15));
        let (l, r) = (l * lp, r * rp);
        if let Some(scope) = &self.scope {
            scope.push(l, r);
        }
        self.right = Some(r);
        Some(l)
    }
}

impl Source for Downmix {
    fn current_span_len(&self) -> Option<usize> {
        self.source
            .current_span_len()
            .map(|n| n / self.input * 2 + usize::from(self.right.is_some()))
    }
    fn channels(&self) -> ChannelCount {
        ChannelCount::new(2).unwrap()
    }
    fn sample_rate(&self) -> SampleRate {
        self.source.sample_rate()
    }
    fn total_duration(&self) -> Option<Duration> {
        self.source.total_duration()
    }
    fn try_seek(&mut self, pos: Duration) -> Result<(), SeekError> {
        self.source.try_seek(pos)?;
        self.right = None;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::Player;
    use rodio::buffer::SamplesBuffer;

    #[test]
    fn surround_headroom_and_routing() {
        for count in 3..=8 {
            for lfe in [0., 0.5, 1.] {
                for scale in [-1., 1., 2.] {
                    for v in stereo(&[scale; 8][..count], lfe) {
                        assert!((v - scale.signum()).abs() < 1e-6);
                    }
                }
                for ch in 0..count {
                    let mut frame = [0.; 8];
                    frame[ch] = 1.;
                    let [l, r] = stereo(&frame[..count], lfe);
                    assert_eq!(l + r > 0., !(count >= 6 && ch == 3 && lfe == 0.));
                }
            }
        }
    }

    #[test]
    fn surround_live_lfe_seek_and_discrete_output() {
        let player = Player::default();
        let source = |out| {
            let frame = [0., 0., 0., 1., 0., 0.];
            let pcm = SamplesBuffer::new(
                6.try_into().unwrap(),
                48000.try_into().unwrap(),
                frame.repeat(48),
            );
            Effects::new(Box::new(pcm), player.controls.clone())
                .unwrap()
                .output(out)
        };
        let mut mix = source(2);
        let v = mix.next().unwrap();
        assert!((v - 0.5 / (1.5 + 2. * K)).abs() < 1e-6);
        player.set_lfe_mix(0.);
        assert_eq!(mix.next(), Some(v));
        assert_eq!(mix.next(), Some(0.));
        player.set_lfe_mix(100.);
        mix.try_seek(Duration::ZERO).unwrap();
        assert!(mix.next().unwrap() > v);
        let native = source(6);
        assert_eq!(native.channels().get(), 6);
        assert_eq!(native.take(6).collect::<Vec<_>>(), [0., 0., 0., 1., 0., 0.]);
    }
}
