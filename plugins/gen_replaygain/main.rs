//! ReplayGain tags take priority over BS.1770 gated loudness.
use lofty::{prelude::*, probe::Probe};
use rodio::Source;
use serde_json::{Value, json};
use std::{
    fs::File,
    io::{self, BufRead},
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
        mpsc,
    },
    time::Instant,
};

fn headroom(peak: f64) -> f64 {
    if peak > 0. { -20. * peak.log10() } else { 0. }
}
fn tagged(path: &str, album: bool) -> Option<f64> {
    use ItemKey::*;
    let file = Probe::open(path).ok()?.read().ok()?;
    let number = |key| {
        file.tags()
            .iter()
            .find_map(|tag| tag.get_string(key))
            .and_then(|text| {
                text.trim()
                    .to_ascii_lowercase()
                    .trim_end_matches("db")
                    .trim()
                    .parse::<f64>()
                    .ok()
                    .filter(|v| v.is_finite())
            })
    };
    for mode in [album, !album] {
        let (gain, peak) = if mode {
            (ReplayGainAlbumGain, ReplayGainAlbumPeak)
        } else {
            (ReplayGainTrackGain, ReplayGainTrackPeak)
        };
        if let Some(db) = number(gain) {
            return Some(db.min(headroom(number(peak).unwrap_or(0.))));
        }
    }
    None
}
#[path = "../filter.rs"]
mod filter;
use filter::Filter;
fn weighting(rate: f64) -> [Filter; 2] {
    let stage = |freq: f64, q: f64, shelf: bool| {
        let k = (std::f64::consts::PI * freq / rate).tan();
        let high = 10f64.powf(3.999843853973347 / 20.);
        let mid = high.powf(0.4996667741545416);
        let den = 1. + k / q + k * k;
        let b = if shelf {
            [
                (high + mid * k / q + k * k) / den,
                2. * (k * k - high) / den,
                (high - mid * k / q + k * k) / den,
            ]
        } else {
            [1., -2., 1.]
        };
        Filter {
            b,
            a: [2. * (k * k - 1.) / den, (1. - k / q + k * k) / den],
            z: [0.; 2],
        }
    };
    [
        stage(1681.974450955533, 0.7071752369554196, true),
        stage(38.13547087602444, 0.5003270373238773, false),
    ]
}
#[derive(Default, Clone)]
struct Meter {
    blocks: Vec<f64>,
    peak: f64,
}
impl Meter {
    fn lufs(&self) -> Option<f64> {
        let mean = |gate| {
            let (sum, n) = self
                .blocks
                .iter()
                .filter(|&&p| p >= gate)
                .fold((0., 0.), |(s, n), p| (s + p, n + 1.));
            sum / n
        };
        let absolute = 10f64.powf((-70. + 0.691) / 10.);
        let level = -0.691 + 10. * mean(absolute.max(mean(absolute) / 10.)).log10();
        level.is_finite().then_some(level)
    }
    fn level(&self) -> Option<f64> {
        Some((-18. - self.lufs()?).min(headroom(self.peak)))
    }
    fn add(&mut self, other: &Self) {
        self.blocks.extend(&other.blocks);
        self.peak = self.peak.max(other.peak);
    }
}
fn meter(
    samples: impl Iterator<Item = f32>,
    rate: usize,
    ch: usize,
    cancel: impl Fn() -> bool,
) -> Option<Meter> {
    if !(8000..=384000).contains(&rate) || !(1..=8).contains(&ch) {
        return None;
    }
    let mut filters = vec![weighting(rate as f64); ch];
    let mut meter = Meter::default();
    let mut bins = [0.; 4];
    let hop = rate / 10;
    for (i, x) in samples.enumerate() {
        let c = i % ch;
        let frame = i / ch;
        let block = frame / hop;
        if c == 0 && frame.is_multiple_of(hop) {
            if cancel() || block > 864000 {
                return None;
            }
            bins[block % 4] = 0.;
        }
        if !x.is_finite() {
            return None;
        }
        meter.peak = meter.peak.max(f64::from(x).abs());
        let [a, b] = &mut filters[c];
        let y = b.sample(a.sample(f64::from(x)));
        let weight = match (ch, c) {
            (1, _) => 2.,
            (6 | 8, 3) => 0.,
            (6 | 8, 4..) | (5, 3..) | (4, 2..) => 1.41,
            _ => 1.,
        };
        bins[block % 4] += weight * y * y;
        if c == ch - 1 && (frame + 1).is_multiple_of(hop) && block >= 3 {
            meter
                .blocks
                .push(bins.iter().sum::<f64>() / (hop * 4) as f64)
        }
    }
    Some(meter)
}
fn measure(path: &str, limit: usize, stop: impl Fn() -> bool) -> Option<Meter> {
    let s = rodio::Decoder::try_from(File::open(path).ok()?).ok()?;
    let rate = s.sample_rate().get() as usize;
    let ch = s.channels().get() as usize;
    meter(s.take(limit.saturating_mul(rate * ch)), rate, ch, stop)
}
fn selftest() {
    for (rate, ch, active, target) in [
        (44100, 2, 0, -23.),
        (48000, 2, 0, -23.),
        (48000, 6, 4, -24.52),
        (48000, 6, 3, 0.),
    ] {
        let wave = (0..rate * ch * 2).map(|n| {
            if ch == 2 || n % ch == active {
                (10f64.powf(-23. / 20.)
                    * (std::f64::consts::TAU * 1000. * (n / ch) as f64 / rate as f64).sin())
                    as f32
            } else {
                0.
            }
        });
        let m = meter(wave, rate, ch, || false).unwrap();
        assert!((m.lufs().unwrap_or(0.) - target).abs() < 0.1);
    }
    assert!((headroom(0.8) - 1.9382).abs() < 0.001)
}
fn send(path: &str, db: f64) {
    println!(
        "{}",
        json!({"cmd":"gain","url":path,"db":db.clamp(-60.,60.)})
    )
}
fn album_name(path: &str) -> Option<String> {
    Probe::open(path)
        .ok()?
        .read()
        .ok()?
        .primary_tag()?
        .album()
        .map(|s| s.into_owned())
}
struct Work {
    path: String,
    album: bool,
    playlist: Arc<Vec<String>>,
    id: u64,
}
fn worker(rx: mpsc::Receiver<Work>, latest: Arc<AtomicU64>) {
    let mut cache = std::collections::HashMap::new();
    for job in rx {
        let stop = || latest.load(Ordering::Acquire).saturating_sub(job.id) > 1;
        if stop() {
            continue;
        }
        let path = &job.path;
        let mut read = |p: &str| -> Option<Meter> {
            let stamp = std::fs::metadata(p).ok()?.modified().ok()?;
            let key = (p.to_owned(), stamp);
            if !cache.contains_key(&key) {
                if cache.len() >= 64 {
                    cache.clear()
                }
                let m = measure(p, usize::MAX, stop)?;
                cache.insert(key.clone(), m);
            }
            cache.get(&key).cloned()
        };
        let Some(mut m) = read(path) else { continue };
        if let Some(db) = m.level() {
            send(path, db)
        }
        if job.album
            && let Some(album) = album_name(path)
        {
            for other in job
                .playlist
                .iter()
                .filter(|p| *p != path && Path::new(p).parent() == Path::new(path).parent())
            {
                if stop() {
                    break;
                }
                if album_name(other).as_ref() == Some(&album)
                    && let Some(track) = read(other)
                {
                    m.add(&track)
                }
            }
            if !stop()
                && let Some(db) = m.level()
            {
                send(path, db)
            }
        }
    }
}
fn main() {
    let args = std::env::args().collect::<Vec<_>>();
    match args.get(1).map(String::as_str) {
        Some("--selftest") => return selftest(),
        Some("--gain") if args.len() == 3 => {
            println!(
                "{:?} {:?}",
                tagged(&args[2], false).unwrap_or_default(),
                tagged(&args[2], true).unwrap_or_default()
            );
            return;
        }
        Some("--measure") if args.len() == 3 => {
            let start = Instant::now();
            let m = measure(&args[2], usize::MAX, || false).unwrap_or_default();
            let elapsed = start.elapsed();
            let start = Instant::now();
            let estimate = measure(&args[2], 30, || false).unwrap_or_default();
            let level = |m: &Meter| m.lufs().map_or("none".into(), |v| format!("{v:.2}"));
            println!(
                "{} {} {:.2} {:.3} peak {:.4}",
                level(&m),
                level(&estimate),
                elapsed.as_secs_f64(),
                start.elapsed().as_secs_f64(),
                m.peak
            );
            return;
        }
        _ => {}
    }
    let (tx, rx) = mpsc::sync_channel(8);
    let latest = Arc::new(AtomicU64::new(0));
    let flag = latest.clone();
    std::thread::spawn(move || worker(rx, flag));
    let mut playlist = Arc::new(vec![]);
    let mut pages = Vec::new();
    let mut recent: Vec<String> = vec![];
    let mut settings = Value::Null;
    for line in io::stdin().lock().lines().map_while(Result::ok) {
        let Ok(event) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        match event["event"].as_str() {
            Some("quit") => break,
            Some("prepare") => {
                let Some(path) = event["url"].as_str() else {
                    continue;
                };
                recent.retain(|p| p != path);
                recent.insert(0, path.to_owned());
                recent.truncate(2);
            }
            Some("playlist") => {
                if event["offset"].as_u64().unwrap_or(0) == 0 {
                    pages.clear()
                }
                pages.extend(
                    event["tracks"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(|t| t["file"].as_str().map(str::to_owned)),
                );
                if event["more"] == true {
                    continue;
                }
                let mut paths = std::mem::take(&mut pages);
                paths.sort();
                paths.dedup();
                playlist = Arc::new(paths);
                continue;
            }
            Some("hello" | "settings") if settings != event["settings"] => {
                latest.fetch_add(2, Ordering::AcqRel);
                settings = event["settings"].clone()
            }
            _ => continue,
        }
        let album = settings["mode"] == "Album";
        let count = if event["event"] == "prepare" {
            1
        } else {
            recent.len()
        };
        for path in recent.iter().take(count) {
            let id = latest.fetch_add(1, Ordering::AcqRel) + 1;
            let gain = tagged(path, album);
            send(path, gain.unwrap_or_default());
            if gain.is_none() && settings["untagged"] == "Measure loudness" {
                let _ = tx.try_send(Work {
                    path: path.clone(),
                    album,
                    playlist: playlist.clone(),
                    id,
                });
            }
        }
    }
}
#[test]
fn calibration() {
    selftest()
}
