//! API 1 lyrics tool. Only the explicitly online helper may query LRCLIB.
use lofty::{prelude::*, probe::Probe};
use serde_json::{Value, json};
use std::{
    io::{self, BufRead, Read},
    path::Path,
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

fn local(path: &Path) -> Option<String> {
    if let Ok(file) = Probe::open(path).and_then(|probe| probe.read()) {
        for tag in file.tags() {
            if let Some(text) = tag
                .get_string(ItemKey::UnsyncLyrics)
                .or_else(|| tag.get_string(ItemKey::Lyrics))
                .filter(|s| !s.trim().is_empty())
            {
                return Some(text.to_string());
            }
        }
    }
    let mut text = String::new();
    std::fs::File::open(path.with_extension("lrc"))
        .ok()?
        .take(1 << 20)
        .read_to_string(&mut text)
        .ok()?;
    (!text.trim().is_empty()).then_some(text)
}

fn lyrics(v: &Value) -> Option<String> {
    ["syncedLyrics", "plainLyrics"].into_iter().find_map(|k| {
        v[k].as_str()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(String::from)
    })
}
fn fetch(track: &Value) -> Option<String> {
    let artist = track["artist"].as_str().unwrap_or_default();
    let title = track["title"].as_str()?.trim();
    if title.is_empty() {
        return None;
    }
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .https_only(true)
        .max_redirects(0)
        .timeout_global(Some(Duration::from_secs(15)))
        .build()
        .into();
    let request = |url: url::Url| -> Option<Value> {
        let mut response = agent
            .get(url.as_str())
            .header("User-Agent", "YarixAmp Lyrics/1.1")
            .call()
            .ok()?;
        if response.status() != 200 {
            return None;
        }
        let data = response
            .body_mut()
            .with_config()
            .limit(2 << 20)
            .read_to_vec()
            .ok()?;
        serde_json::from_slice(&data).ok()
    };
    if !artist.is_empty() {
        let mut url = url::Url::parse("https://lrclib.net/api/get").ok()?;
        url.query_pairs_mut()
            .append_pair("artist_name", artist)
            .append_pair("track_name", title);
        if let Some(d) = track["duration"].as_f64().filter(|d| *d > 0.) {
            url.query_pairs_mut()
                .append_pair("duration", &d.round().to_string());
        }
        if let Some(text) = request(url).as_ref().and_then(lyrics) {
            return Some(text);
        }
    }
    let mut url = url::Url::parse("https://lrclib.net/api/search").ok()?;
    url.query_pairs_mut()
        .append_pair("q", format!("{artist} {title}").trim());
    request(url)?.as_array()?.iter().find_map(lyrics)
}

type Lines = Vec<(Option<f64>, String)>;
fn parse(input: &str) -> Lines {
    let mut plain = vec![];
    let mut timed = vec![];
    let mut offset = 0.;
    for line in input.trim().lines().take(4096) {
        let mut text = line.trim().trim_start_matches('\u{feff}');
        let mut stamps = vec![];
        let mut meta = false;
        while let Some((tag, rest)) = text.strip_prefix('[').and_then(|s| s.split_once(']')) {
            let Some((k, v)) = tag.split_once(':') else {
                break;
            };
            if let (Ok(min), Ok(sec)) = (k.parse::<u32>(), v.parse::<f64>())
                && (0.0..60.).contains(&sec)
            {
                stamps.push(min as f64 * 60. + sec)
            } else if k.eq_ignore_ascii_case("offset") {
                offset = v.parse::<i32>().unwrap_or(0) as f64 / 1000.;
                meta = true;
            } else if ["ar", "al", "ti", "by", "au", "ve", "re", "length"].contains(&k) {
                meta = true
            } else {
                break;
            }
            text = rest;
            if stamps.len() >= 64 {
                break;
            }
        }
        if stamps.is_empty() && !meta {
            plain.push((None, line.to_string()))
        }
        for time in stamps {
            if timed.len() >= 4096 {
                break;
            }
            timed.push((Some(time), text.trim().chars().take(1024).collect()))
        }
    }
    if timed.is_empty() {
        return plain;
    }
    timed.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
    for (time, _) in &mut timed {
        *time = time.map(|t| (t - offset).max(0.))
    }
    timed
}
fn emit(v: Value) {
    println!("{v}")
}
fn display(lines: &Lines) {
    let mut items = vec![];
    let mut bytes = 0;
    for (_, s) in lines {
        bytes += json!(s).to_string().len() + 1;
        if bytes > 60000 {
            break;
        }
        items.push(s)
    }
    emit(json!({"cmd":"window_lines","window":"lyrics","lines":items}));
}
enum Input {
    Event(Value),
    Found(u64, Lines),
    Quit,
}
fn main() {
    let (tx, rx) = mpsc::sync_channel(32);
    let input = tx.clone();
    thread::spawn(move || {
        for line in io::stdin().lock().lines().map_while(Result::ok) {
            if let Ok(v) = serde_json::from_str(&line)
                && input.send(Input::Event(v)).is_err()
            {
                return;
            }
        }
        let _ = input.send(Input::Quit);
    });
    let mut track = Value::Null;
    let mut shown = false;
    let mut offline = true;
    let mut generation = 0;
    let mut lines = vec![];
    let mut anchor = Instant::now();
    let mut position = 0.;
    let mut playing = false;
    let mut selected = None;
    let mut pending = None;
    let mut busy = false;
    loop {
        if !busy && let Some((id, t, online)) = pending.take() {
            let t: Value = t;
            let sender = tx.clone();
            busy = true;
            thread::spawn(move || {
                let text = if t["stream"] == true {
                    Some("No lyrics for streams".to_owned())
                } else {
                    t["file"]
                        .as_str()
                        .and_then(|p| local(Path::new(p)))
                        .or_else(|| if online { fetch(&t) } else { None })
                };
                let _ = sender.send(Input::Found(
                    id,
                    parse(text.as_deref().unwrap_or("No lyrics found")),
                ));
            });
        }
        let now = position
            + if playing {
                anchor.elapsed().as_secs_f64()
            } else {
                0.
            };
        let cursor =
            lines.partition_point(|(t, _): &(Option<f64>, String)| t.is_some_and(|t| t <= now));
        let current = cursor.checked_sub(1);
        if shown && selected != current {
            selected = current;
            emit(json!({"cmd":"window_select","window":"lyrics","line":current}));
        }
        let wait = lines
            .get(cursor)
            .and_then(|r| r.0)
            .filter(|_| shown && playing)
            .map(|t| Duration::from_secs_f64((t - now).clamp(0.001, 60.)))
            .unwrap_or(Duration::from_secs(3600));
        let Ok(msg) = rx.recv_timeout(wait) else {
            continue;
        };
        let v = match msg {
            Input::Quit => break,
            Input::Found(id, result) => {
                busy = false;
                if generation == id && shown {
                    lines = result;
                    selected = None;
                    display(&lines)
                }
                continue;
            }
            Input::Event(v) => v,
        };
        match v["event"].as_str() {
            Some("hello" | "settings") => {
                if v["event"] == "hello" {
                    emit(json!({"cmd":"window","id":"lyrics","title":"Lyrics","height":290}));
                }
                let s = &v["settings"];
                emit(
                    json!({"cmd":"window_style","window":"lyrics","font":s["font"].as_str().filter(|s|*s!="Skin font"),"size":s["size"].as_u64().unwrap_or(10).clamp(7,24),"align":s["align"].as_str().unwrap_or("Left").to_lowercase()}),
                );
                let next = v["offline"].as_bool().unwrap_or(offline);
                if next == offline {
                    continue;
                }
                offline = next;
            }
            Some("window_shown") => shown = true,
            Some("window_hidden") => shown = false,
            Some("track") => {
                track = v;
                position = 0.;
                anchor = Instant::now();
            }
            Some("state" | "seek") => {
                position = v["position"].as_f64().unwrap_or(0.);
                anchor = Instant::now();
                if v["event"] == "state" {
                    playing = v["state"] == "playing"
                }
                continue;
            }
            Some("window_click") => {
                if let Some(index) = v["line"].as_u64()
                    && let Some((Some(time), _)) = lines.get(index as usize)
                {
                    emit(json!({"cmd":"seek","seconds":time}))
                }
                continue;
            }
            Some("quit") => break,
            _ => continue,
        }
        generation += 1;
        lines.clear();
        pending = shown.then(|| (generation, track.clone(), !offline));
    }
}
#[test]
fn lrc_offset_and_duplicate_timestamps() {
    assert_eq!(
        parse("[offset:+500]\n[00:01.00][00:02]Hello"),
        [(Some(0.5), "Hello".into()), (Some(1.5), "Hello".into())]
    );
}
