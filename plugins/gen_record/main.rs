#[cfg(not(target_os = "macos"))]
fn main() {}
#[cfg(target_os = "macos")]
fn main() {
    recorder::run()
}

#[cfg(target_os = "macos")]
mod recorder {
    use serde_json::{Value, json};
    use std::{
        fs::{self, File},
        io::{self, BufRead, Read, Write},
        path::{Path, PathBuf},
        sync::{
            Arc, Mutex, Weak,
            mpsc::{RecvTimeoutError, SyncSender, sync_channel},
        },
        thread,
        time::{Duration, Instant},
    };
    use yarixamp_core::live::{self, Info};

    const FOLDER: &str = "~/Music/YarixAmp Radio";

    fn safe(text: &str) -> String {
        let clean = text.replace(|c: char| c.is_control() || "/:\\".contains(c), "_");
        let trimmed = clean.trim_matches(|c: char| c == '.' || c.is_whitespace());
        if trimmed.is_empty() {
            return "Radio".into();
        }
        let mut result = String::new();
        for c in trimmed.chars().take(120) {
            if result.len() + c.len_utf8() > 220 {
                break;
            }
            result.push(c);
        }
        result
    }
    fn stamp() -> String {
        unsafe {
            let now = libc::time(std::ptr::null_mut());
            let mut date: libc::tm = std::mem::zeroed();
            libc::localtime_r(&now, &mut date);
            format!(
                "{:04}-{:02}-{:02} {:02}.{:02}.{:02}",
                date.tm_year + 1900,
                date.tm_mon + 1,
                date.tm_mday,
                date.tm_hour,
                date.tm_min,
                date.tm_sec
            )
        }
    }

    struct Take {
        file: File,
        path: PathBuf,
        started: Instant,
        bytes: usize,
    }
    fn unique<T>(
        dir: &Path,
        title: &str,
        ext: &str,
        mut create: impl FnMut(&Path) -> io::Result<T>,
    ) -> io::Result<(PathBuf, T)> {
        let base = safe(title);
        for n in 1..=10000 {
            let leaf = if n == 1 {
                format!("{base}.{ext}")
            } else {
                format!("{base} ({n}).{ext}")
            };
            let path = dir.join(leaf);
            match create(&path) {
                Ok(value) => return Ok((path, value)),
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e),
            }
        }
        Err(io::ErrorKind::AlreadyExists.into())
    }
    fn extension(kind: &'static str, bytes: &[u8]) -> &'static str {
        if matches!(kind, "aac" | "mp3") {
            for pair in bytes[..bytes.len().min(4096)].windows(2) {
                if pair[0] == 255 {
                    if pair[1] & 0xf6 == 0xf0 {
                        return "aac";
                    }
                    if pair[1] & 0xe6 == 0xe2 {
                        return "mp3";
                    }
                }
            }
        }
        kind
    }
    enum Message {
        Event(Value),
        Data(usize, Vec<u8>, String, &'static str, bool),
        End(usize, &'static str),
        Retry(usize),
        Quit,
    }
    fn download(
        id: usize,
        url: String,
        info: Weak<Mutex<Info>>,
        tx: &SyncSender<Message>,
    ) -> Result<(), &'static str> {
        let (mut stream, kind, icy) = live::recording(&url, info.clone())?;
        let mut bytes = [0; 16384];
        loop {
            let n = stream.read(&mut bytes).map_err(|_| "Stream interrupted")?;
            if n == 0 {
                return Err("Stream ended");
            }
            let Some(owner) = info.upgrade() else {
                return Ok(());
            };
            let title = owner.lock().unwrap().title.clone();
            drop(owner);
            if tx
                .send(Message::Data(id, bytes[..n].to_vec(), title, kind, icy))
                .is_err()
            {
                return Ok(());
            }
        }
    }
    #[derive(Default)]
    struct Recorder {
        url: String,
        station: String,
        song: String,
        folder: String,
        online: bool,
        playing: bool,
        record: bool,
        split: bool,
        skin: bool,
        visible: bool,
        icy: bool,
        generation: usize,
        retries: u8,
        info: Option<Arc<Mutex<Info>>>,
        take: Option<Take>,
        error: Option<&'static str>,
        shown: [String; 2],
    }
    impl Recorder {
        fn stop(&mut self) {
            self.generation += 1;
            self.info = None;
            self.take = None;
            self.icy = false;
            self.retries = 0;
            self.error = None;
        }
        fn start(&mut self, tx: &SyncSender<Message>) {
            if self.info.is_some()
                || !self.online
                || !self.record
                || !self.playing
                || self.url.is_empty()
            {
                return;
            }
            let owner = Arc::new(Mutex::new(Info::default()));
            let weak = Arc::downgrade(&owner);
            self.info = Some(owner);
            self.generation += 1;
            let (id, url, tx) = (self.generation, self.url.clone(), tx.clone());
            thread::spawn(move || {
                if let Err(e) = download(id, url, weak, &tx) {
                    let _ = tx.send(Message::End(id, e));
                }
            });
        }
        fn song(&mut self, next: String) -> io::Result<()> {
            if next.is_empty() || next == self.song {
                return Ok(());
            }
            if self.split
                && let Some(t) = &mut self.take
            {
                if self.song.is_empty() {
                    let (path, ()) = unique(
                        t.path.parent().unwrap(),
                        &next,
                        t.path.extension().unwrap().to_str().unwrap(),
                        |p| fs::hard_link(&t.path, p),
                    )?;
                    fs::remove_file(&t.path)?;
                    t.path = path;
                } else {
                    self.take = None;
                }
            }
            self.song = next;
            Ok(())
        }
        fn audio(&mut self, data: &[u8], kind: &'static str) -> io::Result<()> {
            let rollover = self.split
                && self
                    .take
                    .as_ref()
                    .is_some_and(|t| t.started.elapsed().as_secs() >= 3600);
            if self.take.is_none() || rollover {
                if self.station.is_empty() {
                    self.station = self.info.as_ref().unwrap().lock().unwrap().station.clone();
                    if self.station.is_empty() {
                        self.station = live::address(&self.url)
                            .ok()
                            .and_then(|u| u.host_str().map(str::to_owned))
                            .unwrap_or_else(|| "Radio".into());
                    }
                }
                let root = if let Some(rest) = self.folder.strip_prefix("~/") {
                    std::env::home_dir()
                        .ok_or(io::ErrorKind::NotFound)?
                        .join(rest)
                } else {
                    PathBuf::from(&self.folder)
                };
                if !root.is_absolute() {
                    return Err(io::ErrorKind::InvalidInput.into());
                }
                let dir = root.join(safe(&self.station));
                if dir.is_symlink() {
                    return Err(io::ErrorKind::PermissionDenied.into());
                }
                fs::create_dir_all(&dir)?;
                let title = if !self.split || self.song.is_empty() || rollover {
                    format!("{} {}", self.station, stamp())
                } else {
                    self.song.clone()
                };
                let (path, file) =
                    unique(&dir, &title, extension(kind, data), |p| File::create_new(p))?;
                self.take = Some(Take {
                    file,
                    path,
                    bytes: 0,
                    started: Instant::now(),
                });
            }
            let t = self.take.as_mut().unwrap();
            t.file.write_all(data)?;
            t.bytes += data.len();
            self.retries = 0;
            self.error = None;
            Ok(())
        }
        fn event(&mut self, e: Value, tx: &SyncSender<Message>) -> io::Result<()> {
            let text = |key: &str| e[key].as_str().unwrap_or_default();
            match text("event") {
                "hello" | "settings" => {
                    if text("event") == "hello" {
                        self.skin = e["supports"]
                            .as_array()
                            .is_some_and(|a| a.iter().any(|v| v == "window.skin"));
                    }
                    if let Some(v) = e["offline"].as_bool() {
                        self.online = !v;
                    }
                    let s = &e["settings"];
                    if let Some(v) = s["record"].as_bool() {
                        self.record = v;
                    }
                    if let Some(v) = s["split"].as_bool() {
                        self.split = v;
                    }
                    if let Some(v) = s["folder"].as_str() {
                        self.folder = if v.trim().is_empty() {
                            FOLDER
                        } else {
                            v.trim()
                        }
                        .into();
                    }
                    if !self.online || !self.record {
                        self.stop();
                    }
                }
                "state" => {
                    self.playing = text("state") == "playing";
                    if !self.playing {
                        self.stop();
                    }
                }
                "track" => {
                    let url = e["stationURL"].as_str().unwrap_or_else(|| text("url"));
                    if e["stream"] != true || live::address(url).is_err() {
                        self.stop();
                        self.url.clear();
                        self.song.clear();
                        self.station.clear();
                        return Ok(());
                    }
                    let title = text("title");
                    if url != self.url {
                        self.stop();
                        self.url = url.into();
                        self.station = if title == "Connecting to radio..."
                            || title == url
                            || url.rsplit('/').next() == Some(title)
                        {
                            String::new()
                        } else {
                            title.into()
                        };
                        self.song.clear();
                    } else if !self.icy && !title.is_empty() {
                        self.song(if text("artist").is_empty() {
                            title.into()
                        } else {
                            format!("{} - {title}", text("artist"))
                        })?;
                    }
                }
                "window_shown" | "window_hidden" if e["window"] == "@skin" => {
                    self.visible = e["event"] == "window_shown";
                    return Ok(());
                }
                _ => return Ok(()),
            }
            self.start(tx);
            Ok(())
        }
        fn draw(&mut self) {
            if !self.skin {
                return;
            }
            let active = self.record && self.online && self.playing && !self.url.is_empty();
            let title = if !active {
                &self.folder
            } else if self.song.is_empty() {
                &self.station
            } else {
                &self.song
            };
            let status = if !self.record {
                "STANDBY · PRESS REC TO RECORD".into()
            } else if !self.online {
                "OFFLINE: NOT RECORDING".into()
            } else if !active {
                "READY: PLAY A RADIO STATION".into()
            } else if let Some(t) = &self.take {
                let seconds = t.started.elapsed().as_secs();
                format!(
                    "REC  {}:{:02}  ·  {} KB",
                    seconds / 60,
                    seconds % 60,
                    t.bytes / 1000
                )
            } else {
                self.error.unwrap_or("CONNECTING…").into()
            };
            for (i, (id, value)) in [("song", title), ("info", &status)].into_iter().enumerate() {
                if self.shown[i] != *value {
                    println!(
                        "{}",
                        json!({"cmd":"skin_text","id":id,"text":value.chars().take(200).collect::<String>()})
                    );
                    self.shown[i] = value.clone();
                }
            }
        }
    }
    pub fn run() {
        let (tx, rx) = sync_channel(16);
        let input = tx.clone();
        thread::spawn(move || {
            for line in io::stdin().lock().lines().map_while(Result::ok) {
                if let Ok(e) = serde_json::from_str::<Value>(&line)
                    && (e["event"] == "quit" || input.send(Message::Event(e)).is_err())
                {
                    break;
                }
            }
            let _ = input.send(Message::Quit);
        });
        let mut r = Recorder {
            folder: FOLDER.into(),
            split: true,
            record: true,
            ..Default::default()
        };
        let mut last_draw = Instant::now();
        loop {
            let message = if r.visible && r.take.is_some() {
                match rx.recv_timeout(Duration::from_secs(1)) {
                    Ok(m) => m,
                    Err(RecvTimeoutError::Timeout) => {
                        r.draw();
                        continue;
                    }
                    _ => break,
                }
            } else if let Ok(m) = rx.recv() {
                m
            } else {
                break;
            };
            let packet = matches!(message, Message::Data(..));
            let result = match message {
                Message::Event(e) => r.event(e, &tx),
                Message::Data(id, data, title, kind, icy) if id == r.generation => {
                    r.icy = icy;
                    r.song(title).and_then(|_| r.audio(&data, kind))
                }
                Message::End(id, error) if id == r.generation => {
                    r.take = None;
                    r.error = Some(error);
                    if r.retries < 3 && error != "Playlist recording is unsupported" {
                        r.retries += 1;
                        let retry = tx.clone();
                        thread::spawn(move || {
                            thread::sleep(Duration::from_secs(2));
                            let _ = retry.send(Message::Retry(id));
                        });
                    }
                    Ok(())
                }
                Message::Retry(id) if id == r.generation => {
                    r.info = None;
                    r.start(&tx);
                    Ok(())
                }
                Message::Quit => break,
                _ => continue,
            };
            if result.is_err() {
                r.stop();
                r.error = Some("COULD NOT SAVE RECORDING");
            }
            if !packet
                || r.take.is_none()
                || r.shown[1].starts_with("CONNECTING")
                || (r.visible && last_draw.elapsed() >= Duration::from_secs(1))
            {
                last_draw = Instant::now();
                r.draw();
            }
        }
    }

    #[test]
    fn split_titles_and_preserve_older_recordings() {
        let dir = tempfile::tempdir().unwrap();
        let mut r = Recorder {
            folder: dir.path().to_str().unwrap().into(),
            station: "Radio".into(),
            split: true,
            ..Default::default()
        };
        r.audio(&[255, 241], "mp3").unwrap();
        r.song("Title".into()).unwrap();
        r.audio(&[1], "aac").unwrap();
        r.song("Next".into()).unwrap();
        r.audio(&[2], "aac").unwrap();
        r.song("Title".into()).unwrap();
        r.audio(&[3], "aac").unwrap();
        r.stop();
        assert_eq!(
            fs::read(dir.path().join("Radio/Title.aac")).unwrap(),
            [255, 241, 1]
        );
        assert_eq!(
            fs::read(dir.path().join("Radio/Title (2).aac")).unwrap(),
            [3]
        );
        assert_eq!(safe(".."), "Radio");
        assert_eq!(safe("/bad:name"), "_bad_name");
    }
}
