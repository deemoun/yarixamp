mod preset;
#[path = "../process_ring.rs"]
mod process_ring;
mod script;
use preset::Preset;
use process_ring::Ring;
use script::Script;
use serde_json::{Value, json};
use std::{
    collections::{HashMap, VecDeque},
    fs,
    io::{self, BufRead},
    path::{Path, PathBuf},
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

struct Panel {
    tx: mpsc::SyncSender<Value>,
    used: [bool; 4],
    triggers: [bool; 4],
    texts: HashMap<String, String>,
    lines: Vec<String>,
    list: bool,
}
impl Panel {
    fn send(&self, v: Value) {
        self.tx.send(v).unwrap()
    }
    fn show(&mut self, p: &Preset, error: Option<&str>) {
        let mut controls = vec![];
        let mut used = p.reads("slider");
        for (u, labels) in used.iter_mut().zip(&p.labels) {
            *u |= labels.iter().any(|s| !s.is_empty());
        }
        if self.used != used {
            let mut x = 6 + used.iter().filter(|&&u| !u).count() * 51 / 2;
            for (i, visible) in used.iter().enumerate() {
                controls.push(
                    json!({"setting":format!("slider{}",i+1),"visible":visible,"at":[x+20,48]}),
                );
                for (name, y) in [("top", 40), ("bottom", 89), ("name", 98)] {
                    controls
                        .push(json!({"id":format!("{name}{}",i+1),"visible":visible,"at":[x+1,y]}));
                }
                if *visible {
                    x += 51
                }
            }
            self.used = used;
        }
        let mut text = |id: String, value: &str| {
            let prev = self.texts.entry(id.clone()).or_default();
            if prev != value {
                *prev = value.into();
                controls.push(json!({"id":id,"text":value}));
            }
        };
        text(
            "preset".into(),
            &format!(
                "{}{}",
                p.name,
                if error.is_some() { " (error)" } else { "" }
            ),
        );
        for (i, row) in p.labels.iter().enumerate() {
            for (name, value) in ["name", "top", "bottom"].into_iter().zip(row) {
                text(format!("{name}{}", i + 1), value);
            }
        }
        let triggers = p.reads("trig");
        for (i, &enabled) in triggers.iter().enumerate() {
            if enabled != self.triggers[i] {
                controls.push(json!({"setting":format!("trig{}",i+1),"enabled":enabled}));
            }
        }
        self.triggers = triggers;
        if !controls.is_empty() {
            self.send(json!({"cmd":"skin_set","controls":controls}));
        }
    }
    fn select(&self, i: usize) {
        if self.list {
            self.send(json!({"cmd":"window_select","window":"presets","line":i}));
        }
    }
}
fn output(rx: mpsc::Receiver<Value>) {
    let mut sent = VecDeque::new();
    for v in rx {
        if sent.len() == 16 {
            let oldest: Instant = sent.pop_front().unwrap();
            thread::sleep(Duration::from_secs(1).saturating_sub(oldest.elapsed()));
        }
        println!("{v}");
        sent.push_back(Instant::now());
    }
}
fn main() {
    script::init();
    if std::env::args().nth(1).as_deref() == Some("--selftest") {
        selftest();
        return;
    }
    let (tx, rx) = mpsc::sync_channel(64);
    let writer = thread::spawn(move || output(rx));
    let mut panel = Panel {
        tx,
        used: [true; 4],
        triggers: [true; 4],
        texts: HashMap::new(),
        lines: vec![],
        list: false,
    };
    let (tx, rx) = mpsc::sync_channel(16);
    thread::spawn(move || {
        for line in io::stdin().lock().lines().map_while(Result::ok) {
            if let Ok(e) = serde_json::from_str::<Value>(&line)
                && tx.send(e).is_err()
            {
                break;
            }
        }
    });
    let folder = std::env::home_dir().unwrap().join("Music/YarixAmp SPS");
    let mut cache: Option<PathBuf> = None;
    let mut presets = vec![];
    let mut current = String::new();
    let mut sliders = [500; 4];
    let mut playing = false;
    let mut enabled = true;
    let mut ring: Option<Ring<(f64, usize)>> = None;
    let mut script: Option<Script> = None;
    loop {
        let wait = if playing && ring.is_some() {
            Duration::from_millis(2)
        } else {
            Duration::from_secs(3600)
        };
        let e = match rx.recv_timeout(wait) {
            Ok(e) => e,
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
            Err(_) => Value::Null,
        };
        let event = e["event"].as_str().unwrap_or("");
        let hello = event == "hello";
        let supports = |key: &str| {
            e["supports"]
                .as_array()
                .is_some_and(|a| a.iter().any(|s| s == key))
        };
        let mut rescan = hello;
        let mut step = 0isize;
        let mut select = None;
        let mut reset = false;
        if hello {
            cache = e["cache"]
                .as_str()
                .map(|dir| Path::new(dir).join("preset.txt"));
            panel.list = supports("window.lines");
            if panel.list {
                panel.send(
                    json!({"cmd":"window","id":"presets","title":"SPS Presets","height":232}),
                );
            }
            if supports("window.controls") {
                panel.send(json!({"cmd":"window_controls","window":"presets","controls":[{"id":"folder","type":"button","text":"Open Folder","bar":"bottom"}]}));
            }
        }
        match event {
            "quit" => break,
            "hello" | "settings" => {
                let s = &e["settings"];
                enabled = s["enabled"].as_bool().unwrap_or(enabled);
                let before = sliders;
                for (i, v) in sliders.iter_mut().enumerate() {
                    if let Some(n) = s[format!("slider{}", i + 1)].as_i64() {
                        *v = n.clamp(0, 1000)
                    }
                }
                if sliders != before
                    && let Some(script) = &mut script
                {
                    script.configure(None, sliders);
                }
                for (i, key) in [
                    "trig1", "trig2", "trig3", "trig4", "prev", "next", "presets",
                ]
                .into_iter()
                .enumerate()
                {
                    if s[key] != true {
                        continue;
                    }
                    panel.send(json!({"cmd":"setting","key":key,"value":false}));
                    if hello {
                        continue;
                    }
                    match key {
                        "prev" => step = -1,
                        "next" => step = 1,
                        "presets" => panel.send(json!({"cmd":"window_show","window":"presets"})),
                        _ => {
                            if let Some(script) = &mut script {
                                script.trigger(i)
                            }
                        }
                    }
                }
                rescan |= step != 0;
            }
            "state" => playing = e["state"] == "playing",
            "audio_ready" if e["stream"] == "process" => {
                ring = Ring::open(&e, |r, c| (r, c));
                reset = true;
                if ring.is_none() {
                    panel.send(json!({"cmd":"status","text":"Cannot open the audio ring"}));
                }
            }
            "window_shown" if e["window"] == "presets" => rescan = true,
            "window_click" if e["window"] == "presets" => {
                select = e["line"].as_u64().map(|i| i as usize)
            }
            "window_control" if e["id"] == "folder" && fs::create_dir_all(&folder).is_ok() => {
                let _ = std::process::Command::new("/usr/bin/open")
                    .arg(&folder)
                    .status();
            }
            _ => {}
        }
        let mut restore = false;
        if rescan {
            presets = Preset::load(&folder);
            let lines: Vec<_> = presets.iter().map(|p| p.name.clone()).collect();
            let index = presets.iter().position(|p| p.id == current);
            if panel.list && panel.lines != lines {
                panel.send(json!({"cmd":"window_lines","window":"presets","lines":lines}));
                panel.lines = lines;
                if let Some(i) = index {
                    panel.select(i)
                }
            }
            if hello {
                select = cache
                    .as_ref()
                    .and_then(|p| fs::read_to_string(p).ok())
                    .and_then(|id| presets.iter().position(|p| p.id == id));
                restore = select.is_some();
                select.get_or_insert(0);
            } else if step != 0 {
                select = Some(
                    (index.unwrap_or(0) as isize + step).rem_euclid(presets.len() as isize)
                        as usize,
                );
            }
        }
        if let Some(i) = select
            && let Some(p) = presets.get(i)
        {
            let next = Script::compile(p);
            if !restore {
                for (j, n) in p.sliders.iter().enumerate() {
                    if *n != sliders[j] {
                        panel
                            .send(json!({"cmd":"setting","key":format!("slider{}",j+1),"value":n}));
                    }
                }
                sliders = p.sliders;
            }
            current = p.id.clone();
            if let Some(path) = &cache {
                let tmp = path.with_extension("tmp");
                if fs::create_dir_all(path.parent().unwrap())
                    .and_then(|_| fs::write(&tmp, &current))
                    .and_then(|_| fs::rename(&tmp, path))
                    .is_err()
                {
                    panel.send(json!({"cmd":"status","text":"Could not save preset selection"}));
                }
            }
            panel.show(p, next.error.as_deref());
            panel.select(i);
            if let Some(error) = &next.error {
                panel.send(json!({"cmd":"status","text":format!("{}: {error}",p.name)}));
            }
            script = Some(next);
            reset = true;
        }
        if hello {
            if supports("audio.process") {
                panel.send(json!({"cmd":"audio_subscribe","stream":"process"}));
            } else {
                panel.send(json!({"cmd":"status","text":"Audio processing unavailable"}));
            }
        }
        if let (Some(r), Some(s)) = (&mut ring, &mut script) {
            if reset {
                s.configure(Some(r.effect), sliders)
            }
            if playing
                && r.pass(|_, frame| {
                    if enabled {
                        s.process(frame)
                    }
                })
                .is_err()
            {
                ring = None;
            }
        }
    }
    drop(panel);
    writer.join().unwrap();
}
fn selftest() {
    let presets: Vec<Preset> = serde_json::from_str(include_str!("presets.json")).unwrap();
    for p in &presets {
        let mut s = Script::compile(p);
        assert!(s.error.is_none(), "{:?}", s.error);
        s.configure(Some((44100., 2)), p.sliders);
        for i in 0..44100 {
            if i % 10000 == 9999 {
                s.trigger(i / 10000)
            }
            let mut frame = [0.5, -0.25];
            s.process(&mut frame);
            assert!(frame.iter().all(|v| v.is_finite() && v.abs() <= 1.));
            if p.name == "Stereo Width" {
                assert_eq!(frame, [0.5, -0.25]);
            }
        }
    }
    let mut echo = Script::compile(&presets[2]);
    echo.configure(Some((44100., 2)), [0, 0, 500, 0]);
    for i in 0..=882 {
        let mut frame = [if i == 0 { 0.5 } else { 0. }, 0.];
        echo.process(&mut frame);
        if i == 882 {
            assert!((frame[0] - 0.25).abs() < 1e-6)
        } else if i > 0 {
            assert_eq!(frame, [0.; 2])
        }
    }
    let p = Preset::parse(
        Path::new("Test.sps"),
        b"[SPS PRESET]\r\nslider1=1200\r\ncode1_size=10\r\ncode1_data=73706c303d303b00ff",
    )
    .unwrap();
    assert_eq!(p.sliders[0], 1000);
    assert_eq!(p.code[1], "spl0=0;");
}
