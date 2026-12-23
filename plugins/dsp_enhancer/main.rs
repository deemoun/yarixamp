//! API 1 DSP client. Only the helper opens the shared audio file.
#[path = "../filter.rs"]
mod filter;
use filter::Filter;
use serde_json::Value;
use std::{
    f64::consts::TAU,
    fs::{File, OpenOptions},
    io::{self, BufRead, Read, Seek, SeekFrom, Write},
    sync::mpsc,
    thread,
    time::Duration,
};

struct Delay {
    samples: Vec<f64>,
    index: usize,
    low: f64,
}
impl Delay {
    fn run(&mut self, x: f64, comb: bool) -> f64 {
        let old = self.samples[self.index];
        self.low = 0.65 * old + 0.35 * self.low;
        self.samples[self.index] = x + if comb { 0.7 * self.low } else { 0.5 * old };
        self.index = (self.index + 1) % self.samples.len();
        if comb { old } else { old - x }
    }
}
struct Channel {
    bass: Filter,
    high: Filter,
    room: [Delay; 6],
}
impl Channel {
    fn new(rate: f64, i: usize) -> Self {
        let w = TAU * 3000. / rate;
        let alpha = w.sin() / 2f64.sqrt();
        let c = w.cos();
        let b = (1. + c) / 2. / (1. + alpha);
        let high = Filter {
            b: [b, -2. * b, b],
            a: [-2. * c / (1. + alpha), (1. - alpha) / (1. + alpha)],
            z: [0.; 2],
        };
        let room = [25.3, 26.9, 28.9, 30.7, 5.1, 1.7].map(|ms| Delay {
            samples: vec![0.; ((ms + i as f64 * 0.53) * rate / 1000.) as usize],
            index: 0,
            low: 0.,
        });
        Self {
            bass: high,
            high,
            room,
        }
    }
    fn sample(&mut self, x: f64, fidelity: f64, ambience: f64) -> f64 {
        let mut y = self.bass.sample(x);
        if fidelity > 0. {
            y += fidelity * 0.5 * (2. * self.high.sample(y)).tanh()
        }
        if ambience > 0. {
            let mut wet = self.room[..4]
                .iter_mut()
                .map(|d| d.run(y, true))
                .sum::<f64>()
                / 4.;
            for d in &mut self.room[4..] {
                wet = d.run(wet, false)
            }
            y += ambience * 0.35 * wet
        }
        y
    }
}
struct Effect {
    rate: f64,
    channels: Vec<Channel>,
    power: bool,
    headphones: bool,
    fidelity: f64,
    ambience: f64,
    width: f64,
    boost: f64,
    attack: f64,
    release: f64,
    envelope: f64,
    cross: [f64; 2],
    low: f64,
}
impl Effect {
    fn new(rate: f64, n: usize, settings: &Value) -> Self {
        let mut effect = Self {
            rate,
            channels: (0..n).map(|i| Channel::new(rate, i)).collect(),
            power: true,
            headphones: false,
            fidelity: 0.,
            ambience: 0.,
            width: 0.,
            boost: 1.,
            attack: (-1. / (0.005 * rate)).exp(),
            release: (-1. / (0.2 * rate)).exp(),
            envelope: 0.,
            cross: [0.; 2],
            low: (-TAU * 700. / rate).exp(),
        };
        effect.configure(settings);
        effect
    }
    fn configure(&mut self, s: &Value) {
        let knob = |k: &str| s[k].as_f64().unwrap_or_default().clamp(0., 100.) / 100.;
        self.power = s["power"].as_bool().unwrap_or(true);
        self.headphones = s["output"] == "Headphones";
        self.fidelity = knob("fidelity");
        self.ambience = knob("ambience");
        self.width = knob("surround");
        self.boost = 10f64.powf(knob("boost") * 9. / 20.);
        let a = 10f64.powf(knob("hyperbass") * 12. / 40.);
        let w = TAU * 150. / self.rate;
        let root = w.sin() * (2. * a).sqrt();
        let c = w.cos();
        let (p, m) = (a + 1., a - 1.);
        let den = p + m * c + root;
        for ch in &mut self.channels {
            ch.bass.b = [
                a * (p - m * c + root) / den,
                2. * a * (m - p * c) / den,
                a * (p - m * c - root) / den,
            ];
            ch.bass.a = [-2. * (m + p * c) / den, (p + m * c - root) / den];
        }
    }
    fn process(&mut self, frame: &mut [f64]) {
        if !self.power {
            return;
        }
        for (v, ch) in frame.iter_mut().zip(&mut self.channels) {
            *v = ch.sample(*v, self.fidelity, self.ambience)
        }
        if let [l, r] = frame {
            if self.headphones {
                self.cross[0] = *r + self.low * (self.cross[0] - *r);
                self.cross[1] = *l + self.low * (self.cross[1] - *l);
                *l = (*l + 0.4 * self.cross[0]) / 1.4;
                *r = (*r + 0.4 * self.cross[1]) / 1.4;
            }
            let extra = (*l - *r) * 0.5 * self.width;
            *l += extra;
            *r -= extra;
        }
        let mut gain = self.boost;
        if gain > 1. {
            let peak = frame.iter().map(|v| v.abs() * gain).fold(0., f64::max);
            let coeff = if peak > self.envelope {
                self.attack
            } else {
                self.release
            };
            self.envelope = coeff * self.envelope + (1. - coeff) * peak;
            gain *= 0.6 / self.envelope.max(0.6);
        }
        for v in frame {
            *v *= gain;
            if v.abs() > 0.8 {
                *v = (0.8 + 0.2 * ((v.abs() - 0.8) / 0.2).tanh()).copysign(*v)
            }
        }
    }
}
struct Ring {
    file: File,
    effect: Effect,
    capacity: u64,
    cursor: u64,
    buffer: Vec<u8>,
}
impl Ring {
    fn open(v: &Value, s: &Value) -> Option<Self> {
        let mut file = OpenOptions::new()
            .read(true)
            .write(true)
            .open(v["path"].as_str()?)
            .ok()?;
        let mut header = [0; 24];
        file.read_exact(&mut header).ok()?;
        let n = |i: usize| u32::from_le_bytes(header[i..i + 4].try_into().unwrap());
        let (rate, ch, frames) = (n(8), n(12), n(16));
        if n(0) != 0x5244414D
            || n(4) != 1
            || !(8000..=384000).contains(&rate)
            || !(1..=8).contains(&ch)
            || !frames.is_power_of_two()
            || frames > 1 << 20
            || file.metadata().ok()?.len() < 4096 + 8 * frames as u64 * ch as u64
        {
            return None;
        }
        Some(Self {
            file,
            effect: Effect::new(rate as f64, ch as usize, s),
            capacity: frames as u64,
            cursor: 0,
            buffer: vec![0; 4096 * ch as usize * 4],
        })
    }
    fn pass(&mut self) -> io::Result<()> {
        let mut count = [0; 8];
        self.file.seek(SeekFrom::Start(64))?;
        self.file.read_exact(&mut count)?;
        let end = u64::from_le_bytes(count);
        let ch = self.effect.channels.len();
        self.cursor = self.cursor.max(end.saturating_sub(self.capacity));
        while self.cursor < end {
            let offset = self.cursor % self.capacity;
            let n = (end - self.cursor).min(self.capacity - offset).min(4096);
            let buf = &mut self.buffer[..n as usize * ch * 4];
            let pos = 4096 + offset * ch as u64 * 4;
            self.file.seek(SeekFrom::Start(pos))?;
            self.file.read_exact(buf)?;
            for frame in buf.chunks_exact_mut(ch * 4) {
                let mut values = [0.; 8];
                for (x, b) in values.iter_mut().zip(frame.as_chunks::<4>().0) {
                    *x = f32::from_le_bytes(*b) as f64
                }
                self.effect.process(&mut values[..ch]);
                for (x, b) in values.iter().zip(frame.as_chunks_mut::<4>().0) {
                    *b = (*x as f32).to_le_bytes()
                }
            }
            self.file
                .seek(SeekFrom::Start(pos + self.capacity * ch as u64 * 4))?;
            self.file.write_all(buf)?;
            self.cursor += n;
            self.file.seek(SeekFrom::Start(128))?;
            self.file.write_all(&self.cursor.to_le_bytes())?;
        }
        Ok(())
    }
}
fn selftest() {
    let mut e = Effect::new(44100., 2, &serde_json::json!({"surround":100}));
    let mut f = [0.4, 0.];
    e.process(&mut f);
    assert!((f[0] - 0.6).abs() < 0.00001 && (f[1] + 0.2).abs() < 0.00001);
    e.configure(&serde_json::json!({"power":false}));
    let copy = f;
    e.process(&mut f);
    assert_eq!(f, copy);
}
fn main() {
    if std::env::args().nth(1).as_deref() == Some("--selftest") {
        return selftest();
    }
    let (tx, rx) = mpsc::sync_channel(32);
    thread::spawn(move || {
        for line in io::stdin().lock().lines().map_while(Result::ok) {
            if let Ok(v) = serde_json::from_str::<Value>(&line)
                && tx.send(v).is_err()
            {
                break;
            }
        }
    });
    let mut playing = false;
    let mut settings = Value::Null;
    let mut ring: Option<Ring> = None;
    loop {
        let wait = if playing && ring.is_some() {
            Duration::from_millis(2)
        } else {
            Duration::from_secs(3600)
        };
        match rx.recv_timeout(wait) {
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
            Err(_) => {}
            Ok(v) => match v["event"].as_str() {
                Some("quit") => break,
                Some("hello" | "settings") => {
                    settings = v["settings"].clone();
                    if let Some(r) = &mut ring {
                        r.effect.configure(&settings)
                    }
                    if v["event"] == "hello"
                        && v["supports"]
                            .as_array()
                            .is_some_and(|a| a.iter().any(|s| s == "audio.process"))
                    {
                        println!(
                            "{}",
                            serde_json::json!({"cmd":"audio_subscribe","stream":"process"})
                        )
                    }
                }
                Some("audio_ready") => {
                    ring = Ring::open(&v, &settings);
                    if ring.is_none() {
                        println!(
                            "{}",
                            serde_json::json!({"cmd":"status","text":"Could not open audio ring"})
                        )
                    }
                }
                Some("audio_flush") => {
                    if let Some(r) = &mut ring {
                        r.effect = Effect::new(r.effect.rate, r.effect.channels.len(), &settings)
                    }
                }
                Some("state") => playing = v["state"] == "playing",
                _ => {}
            },
        }
        if playing
            && let Some(r) = &mut ring
            && r.pass().is_err()
        {
            ring = None;
        }
    }
}
#[test]
fn stereo_and_bypass() {
    selftest()
}
