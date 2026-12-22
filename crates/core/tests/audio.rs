use std::{f32::consts::TAU, fs::File, path::Path};
use yarixamp_core::audio::{
    Deck,
    dsp::{BANDS, Controls, Processor},
};

fn fixture(name: &str) -> File {
    File::open(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../scripts/fixtures")
            .join(name),
    )
    .unwrap()
}

#[test]
fn playback_ranges_and_channels() {
    let mut all = Deck::open(fixture("tone.flac"), 0, 8000).unwrap();
    assert_eq!((all.rate(), all.channels()), (8000, 1));
    let mut pcm = vec![0.; 8000];
    assert_eq!(all.render(&mut pcm, None), 8000);
    let mut segment = Deck::open(fixture("tone.flac"), 123, 511).unwrap();
    let mut block = [0.; 256];
    assert_eq!(segment.render(&mut block, None), 256);
    assert_eq!(&block[..4], &pcm[123..127]);
    assert_eq!(segment.render(&mut block, None), 255);
    assert_eq!(segment.render(&mut block, None), 0);
    let mut stereo = Deck::open(fixture("tone.ogg"), 0, 1024).unwrap();
    let mut right = [0.; 256];
    assert_eq!(stereo.render(&mut block, Some(&mut right)), 256);
    assert!(right.iter().chain(&block).all(|v| v.is_finite()));
    assert!(Deck::open(fixture("tone.mp3"), 0, 1).is_some());
    assert!(Deck::open(fixture("tone.lrc"), 0, 1).is_none());
}

fn tone(freq: f32) -> Vec<f32> {
    (0..48000)
        .map(|i| 0.1 * (TAU * freq * i as f32 / 48000.).sin())
        .collect()
}
fn rms(data: &[f32]) -> f32 {
    (data.iter().map(|v| v * v).sum::<f32>() / data.len() as f32).sqrt()
}

#[test]
fn eq_response_bypass_and_stereo_isolation() {
    let mut processor = Processor::new(48000, 2).unwrap();
    let controls = Controls::default();
    for (band, hz) in BANDS.into_iter().enumerate() {
        let mut data = tone(hz);
        controls.set(band, 6.);
        processor.update(&controls);
        processor.process(0, &mut data);
        let gain = 20. * (rms(&data[24000..]) / 0.07071068).log10();
        assert!((gain - 6.).abs() < 0.1, "{hz}: {gain} dB");
        let mut silent = [0.; 100];
        processor.process(1, &mut silent);
        assert_eq!(silent, [0.; 100]);
        controls.set(band, 0.);
    }
    controls.set(10, -6.);
    processor.update(&controls);
    let mut values = [1.; 64];
    processor.process(0, &mut values);
    assert!((values[0] - 0.5011872).abs() < 0.0001);
    controls.set(11, 1.);
    processor.update(&controls);
    let mut samples = tone(440.);
    processor.process(0, &mut samples);
    assert_eq!(samples, tone(440.));
}

#[test]
fn pitch_tracks_frequency_and_reverb_clears_on_seek() {
    let controls = Controls::default();
    let mut dsp = Processor::new(48000, 1).unwrap();
    for shift in [12., -12., 3.] {
        dsp.reset();
        controls.set(12, shift);
        dsp.update(&controls);
        let mut data = tone(440.);
        for block in data.chunks_mut(173) {
            dsp.process(0, block);
        }
        let steady = &data[12000..];
        let freq = steady
            .windows(2)
            .filter(|p| p[0] < 0. && p[1] >= 0.)
            .count() as f32
            / 0.75;
        let expected = 440. * 2f32.powf(shift / 12.);
        assert!(
            (freq - expected).abs() < 5.,
            "{shift}: {freq} instead of {expected}"
        );
        assert!(rms(steady) > 0.01);
    }
    controls.set(12, 0.);
    controls.set(13, 60.);
    for room in 0..7 {
        controls.set(14, room as f32);
        dsp.update(&controls);
        let mut data = vec![0.; 16000];
        data[0] = 1.;
        dsp.process(0, &mut data);
        assert!(data[1..].iter().any(|v| v.abs() > 0.01));
        dsp.reset();
        data.fill(0.);
        dsp.process(0, &mut data);
        assert_eq!(rms(&data), 0.);
    }
}

#[test]
fn exact_stereo_seek() {
    let dir = std::env::temp_dir().join(format!("yarixamp-deck-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let path = dir.join("ramp.wav");
    let mut wav=b"RIFF\x24\x40\0\0WAVEfmt \x10\0\0\0\x01\0\x02\0\x44\xac\0\0\x10\xb1\x02\0\x04\0\x10\0data\0\x40\0\0".to_vec();
    for i in 0..4096i16 {
        wav.extend(i.to_le_bytes());
        wav.extend((-i).to_le_bytes());
    }
    std::fs::write(&path, wav).unwrap();
    let mut deck = Deck::open(File::open(&path).unwrap(), 1357, 3).unwrap();
    let (mut left, mut right) = ([0.; 10], [0.; 10]);
    assert_eq!(deck.render(&mut left, Some(&mut right)), 3);
    assert_eq!(left[0] * 32768., 1357.);
    assert_eq!(right[2] * 32768., -1359.);
    drop(deck);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn stereo_balance_is_independent_of_eq() {
    let controls = Controls::default();
    controls.set(11, 1.);
    controls.set(15, 0.25);
    let mut processor = Processor::new(44100, 2).unwrap();
    processor.update(&controls);
    let mut frame = [1., 1.];
    for (channel, sample) in frame.iter_mut().enumerate() {
        processor.process(channel, std::slice::from_mut(sample));
    }
    assert_eq!(frame, [0.75, 1.]);
}

#[cfg(feature = "local-playback")]
#[test]
fn overlap_mixes_both_players_without_hardware() {
    use rodio::{buffer::SamplesBuffer, mixer::mixer};
    use yarixamp_core::audio::mixer::yarixamp_crossfade;
    use yarixamp_core::playback::start;
    let channels = 2.try_into().unwrap();
    let rate = 48000.try_into().unwrap();
    let (bus, mut stream) = mixer(channels, rate);
    let levels = yarixamp_crossfade(0.5, 1., 0.5);
    let _left = start(
        &bus,
        SamplesBuffer::new(channels, rate, [1., 0.].repeat(2048)),
        1.,
        levels.outgoing,
    );
    let _right = start(
        &bus,
        SamplesBuffer::new(channels, rate, [0., 1.].repeat(2048)),
        1.,
        levels.incoming,
    );
    for _ in 0..512 {
        assert!((stream.next().unwrap() - levels.outgoing).abs() < 1e-6);
        assert!((stream.next().unwrap() - levels.incoming).abs() < 1e-6);
    }
}
