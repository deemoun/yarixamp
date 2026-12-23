mod search;
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    io::{self, BufRead},
    path::Path,
    sync::mpsc,
    thread,
    time::Duration,
};
type Fields = [String; 6];
enum Msg {
    Input(Value),
    Found(u64, String, Result<Fields, &'static str>),
    Done(u64),
}
#[derive(Default)]
struct Panel {
    online: bool,
    entries: Vec<Value>,
    counts: HashMap<String, usize>,
    answers: HashMap<String, Result<(Fields, bool), &'static str>>,
    lines: Vec<String>,
    cancel: Option<mpsc::Sender<()>>,
    generation: u64,
    pending: Vec<String>,
    status: String,
}
fn set(id: &str, key: &str, value: Value) {
    println!(
        "{}",
        json!({"cmd":"window_set","window":"autotag","id":id,key:value})
    )
}
fn file(v: &Value) -> &str {
    v["file"].as_str().unwrap_or("")
}
impl Panel {
    fn stop(&mut self) {
        self.generation += 1;
        self.cancel = None;
    }
    fn page(&mut self, v: &Value) -> bool {
        if v["offset"].as_u64().unwrap_or_default() == 0 {
            self.entries.clear();
            self.counts.clear();
        }
        for e in v["tracks"].as_array().into_iter().flatten() {
            let path = Path::new(file(e));
            if e["stream"] != false
                || !path.is_absolute()
                || !path.extension().and_then(|s| s.to_str()).is_some_and(|s| {
                    matches!(s.to_ascii_lowercase().as_str(), "mp3" | "m4a" | "flac")
                })
            {
                continue;
            }
            *self.counts.entry(file(e).into()).or_default() += 1;
            if self.entries.len() < 100000 {
                self.entries.push(e.clone());
            }
        }
        if v["more"] == true {
            return false;
        }
        self.entries.retain(|v| self.counts[file(v)] == 1);
        self.entries.truncate(1000);
        self.answers.retain(|p, _| self.counts.get(p) == Some(&1));
        self.status = if self.entries.is_empty() {
            "No MP3, FLAC or M4A files in the playlist.".into()
        } else {
            format!("{} files. Look up asks MusicBrainz.", self.entries.len())
        };
        true
    }
    fn draw(&mut self, controls: bool) {
        let mut lines = vec![];
        self.lines.clear();
        let mut bytes = 0;
        let mut selected = false;
        for v in &self.entries {
            let p = file(v);
            let title = v["title"].as_str().unwrap_or("");
            let artist = v["artist"].as_str().unwrap_or("");
            let label = if artist.is_empty() {
                title.into()
            } else {
                format!("{artist} - {title}")
            };
            let mut add = |s: String| {
                let line: String = s.chars().take(200).collect();
                bytes += json!(line).to_string().len() + 1;
                if bytes <= 64500 {
                    lines.push(line);
                    self.lines.push(p.to_owned());
                }
            };
            match self.answers.get(p) {
                Some(Ok((f, checked))) => {
                    selected |= *checked;
                    add(format!("{} {label}", if *checked { "[x]" } else { "[  ]" }));
                    let mut summary = format!("      → {} - {}", f[1], f[0]);
                    if !f[2].is_empty() {
                        summary += &format!(" · {}", f[2]);
                    }
                    if !f[3].is_empty() {
                        summary += &format!(" ({})", f[3]);
                    }
                    if !f[4].is_empty() {
                        summary += &format!(" #{}", f[4]);
                    }
                    add(summary)
                }
                result => {
                    add(format!("      {label}"));
                    if let Some(Err(reason)) = result {
                        add(format!("      {reason}"))
                    }
                }
            }
        }
        if controls {
            let idle = self.cancel.is_none() && self.pending.is_empty();
            set(
                "lookup",
                "text",
                json!(if self.cancel.is_some() {
                    "Stop"
                } else {
                    "Look up"
                }),
            );
            set("apply", "enabled", json!(idle && selected));
            set("all", "enabled", json!(idle));
        }
        println!(
            "{}",
            json!({"cmd":"window_lines","window":"autotag","lines":lines})
        );
        set("status", "text", json!(self.status));
    }
    fn lookup(&mut self, tx: mpsc::Sender<Msg>) {
        if self.cancel.is_some() {
            self.stop();
            self.status = "Stopped".into();
            return;
        }
        if !self.online {
            self.status = "Offline. Use Allow Network Once in Plug-ins.".into();
            return;
        }
        let mut todo: Vec<_> = self
            .entries
            .iter()
            .filter(|v| !matches!(self.answers.get(file(v)), Some(Ok(_) | Err("tags written"))))
            .cloned()
            .collect();
        if todo.is_empty() {
            todo = self.entries.clone();
        }
        if todo.is_empty() {
            return;
        }
        for e in &todo {
            self.answers.remove(file(e));
        }
        self.generation += 1;
        let id = self.generation;
        let (cancel, rx) = mpsc::channel();
        self.cancel = Some(cancel);
        self.status = format!("Looking up {} files…", todo.len());
        thread::spawn(move || {
            for (i, v) in todo.iter().enumerate() {
                if i > 0
                    && !matches!(
                        rx.recv_timeout(Duration::from_millis(1100)),
                        Err(mpsc::RecvTimeoutError::Timeout)
                    )
                {
                    return;
                }
                let result = search::lookup(v, &rx);
                if tx.send(Msg::Found(id, file(v).into(), result)).is_err() {
                    return;
                }
            }
            let _ = tx.send(Msg::Done(id));
        });
    }
    fn apply(&mut self) {
        let mut items = vec![];
        let mut size = 0;
        for e in &self.entries {
            let path = file(e);
            if self.lines.iter().any(|p| p == path)
                && let Some(Ok((fields, true))) = self.answers.get(path)
            {
                let item = json!({"file":path,"fields":fields});
                size += item.to_string().len() + 1;
                if size > 64500 || items.len() == 10 {
                    break;
                }
                items.push(item);
                self.pending.push(path.to_owned());
            }
        }
        if !items.is_empty() {
            self.status = "Review the changes in YarixAmp.".into();
            println!("{}", json!({"cmd":"review_tags","items":items}));
        }
    }
    fn handle(&mut self, e: Value, tx: &mpsc::Sender<Msg>) {
        let mut controls = true;
        match e["event"].as_str().unwrap_or("") {
            "hello" => {
                self.online = e["offline"] == false;
                println!(
                    "{}",
                    json!({"cmd":"window","id":"autotag","title":"Auto-Tag","height":406})
                );
                println!(
                    "{}",
                    json!({"cmd":"window_controls","window":"autotag","controls":[{"id":"lookup","type":"button","text":"Look up"},{"id":"apply","type":"button","text":"Apply","enabled":false},{"id":"all","type":"check","text":"All","value":true},{"id":"status","type":"label","text":"","bar":"bottom"}]})
                );
                return;
            }
            "settings" => {
                self.online = e["offline"] == false;
                if !self.online {
                    self.stop()
                }
                return;
            }
            "playlist" => {
                if !self.page(&e) {
                    return;
                }
            }
            "window_shown" => controls = false,
            "tag_results" => {
                let n = self.pending.len();
                let mut saved = 0;
                for (path, ok) in self
                    .pending
                    .drain(..)
                    .zip(e["saved"].as_array().into_iter().flatten())
                {
                    let text = if ok == true {
                        saved += 1;
                        "tags written"
                    } else {
                        "not written"
                    };
                    self.answers.insert(path, Err(text));
                }
                self.status =
                    format!("Saved {saved} of {n}. Apply reviews up to 10 files at a time.");
            }
            "window_click" if self.pending.is_empty() && self.cancel.is_none() => {
                let Some(Ok((_, checked))) = e["line"]
                    .as_u64()
                    .and_then(|i| self.lines.get(i as usize))
                    .and_then(|p| self.answers.get_mut(p))
                else {
                    return;
                };
                *checked = !*checked;
            }
            "window_control" if self.pending.is_empty() => match e["id"].as_str() {
                Some("lookup") => self.lookup(tx.clone()),
                Some("apply") if self.cancel.is_none() => self.apply(),
                Some("all") if self.cancel.is_none() => {
                    for (_, checked) in self.answers.values_mut().flatten() {
                        *checked = e["values"]["all"] != false
                    }
                }
                _ => return,
            },
            _ => return,
        }
        self.draw(controls);
    }
}
fn main() {
    let mut panel = Panel::default();
    let (tx, rx) = mpsc::channel();
    let input = tx.clone();
    thread::spawn(move || {
        for line in io::stdin().lock().lines().map_while(Result::ok) {
            if let Ok(v) = serde_json::from_str::<Value>(&line)
                && input.send(Msg::Input(v)).is_err()
            {
                return;
            }
        }
        let _ = input.send(Msg::Input(json!({"event":"quit"})));
    });
    for msg in rx {
        match msg {
            Msg::Input(e) if e["event"] == "quit" => break,
            Msg::Input(e) => panel.handle(e, &tx),
            Msg::Found(id, p, result) if id == panel.generation => {
                panel.answers.insert(p, result.map(|f| (f, true)));
                panel.draw(false);
            }
            Msg::Done(id) if id == panel.generation => {
                panel.stop();
                panel.status = "Select matches and click Apply to review.".into();
                panel.draw(true);
            }
            _ => {}
        }
    }
}
