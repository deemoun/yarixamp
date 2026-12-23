use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::{Value, json};
use std::{
    ffi::c_void,
    fs::File,
    io::{self, BufRead, Read, Write},
    net::{TcpStream, ToSocketAddrs},
    os::unix::fs::FileExt,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};

type Handle = *mut c_void;
#[link(name = "mp3lame", kind = "static")]
unsafe extern "C" {
    fn lame_init() -> Handle;
    fn lame_set_in_samplerate(h: Handle, v: i32) -> i32;
    fn lame_set_out_samplerate(h: Handle, v: i32) -> i32;
    fn lame_set_num_channels(h: Handle, v: i32) -> i32;
    fn lame_set_brate(h: Handle, v: i32) -> i32;
    fn lame_set_mode(h: Handle, v: i32) -> i32;
    fn lame_set_bWriteVbrTag(h: Handle, v: i32) -> i32;
    fn lame_init_params(h: Handle) -> i32;
    fn lame_encode_buffer_interleaved_ieee_float(
        h: Handle,
        pcm: *const f32,
        n: i32,
        out: *mut u8,
        size: i32,
    ) -> i32;
    fn lame_close(h: Handle) -> i32;
}
struct Encoder(Handle, u32);
impl Drop for Encoder {
    fn drop(&mut self) {
        unsafe {
            lame_close(self.0);
        }
    }
}
impl Encoder {
    fn new(rate: u32, kbps: i32) -> Option<Self> {
        unsafe {
            let h = lame_init();
            if h.is_null() {
                return None;
            }
            let encoder = Self(h, rate);
            let out = match rate {
                32000 | 44100 | 48000 => rate,
                _ => 44100,
            };
            [
                lame_set_in_samplerate(h, rate as i32),
                lame_set_out_samplerate(h, out as i32),
                lame_set_num_channels(h, 2),
                lame_set_brate(h, kbps),
                lame_set_mode(h, 1),
                lame_set_bWriteVbrTag(h, 0),
                lame_init_params(h),
            ]
            .iter()
            .all(|v| *v >= 0)
            .then_some(encoder)
        }
    }
    fn encode(&self, a: &[f32]) -> Option<Vec<u8>> {
        let n = a.len() / 2;
        let mut buf = vec![0; n * 5 / 4 + 7200];
        let size = unsafe {
            lame_encode_buffer_interleaved_ieee_float(
                self.0,
                a.as_ptr(),
                n as i32,
                buf.as_mut_ptr(),
                buf.len() as i32,
            )
        };
        buf.truncate(usize::try_from(size).ok()?);
        Some(buf)
    }
}
struct Ring {
    file: File,
    rate: u32,
    ch: usize,
    frames: u64,
    pos: Option<u64>,
}
impl Ring {
    fn open(path: &str) -> Option<Self> {
        let file = File::open(path).ok()?;
        let mut h = [0; 20];
        file.read_exact_at(&mut h, 0).ok()?;
        let word = |i: usize| u32::from_le_bytes(h[i..i + 4].try_into().unwrap());
        let (rate, ch, frames) = (word(8), word(12) as usize, u64::from(word(16)));
        if word(0) != 0x5244414d
            || word(4) != 1
            || !(8000..=384000).contains(&rate)
            || !(1..=8).contains(&ch)
            || !frames.is_power_of_two()
            || frames > 1 << 20
            || file.metadata().ok()?.len() < 4096 + frames * ch as u64 * 8
        {
            return None;
        }
        Some(Self {
            file,
            rate,
            ch,
            frames,
            pos: None,
        })
    }
    fn read(&mut self) -> io::Result<Vec<f32>> {
        let mut n = [0; 8];
        self.file.read_exact_at(&mut n, 64)?;
        let end = u64::from_le_bytes(n);
        let mut start = self.pos.replace(end).unwrap_or(end);
        let mut result = vec![];
        if end.saturating_sub(start) > self.frames / 2 {
            return Ok(result);
        }
        while start < end {
            let offset = start % self.frames;
            let len = (end - start).min(self.frames - offset).min(4096);
            let mut buf = vec![0; len as usize * self.ch * 4];
            self.file
                .read_exact_at(&mut buf, 4096 + offset * self.ch as u64 * 4)?;
            for frame in buf.chunks_exact(self.ch * 4) {
                for i in [0, if self.ch > 1 { 4 } else { 0 }] {
                    result.push(f32::from_le_bytes(frame[i..i + 4].try_into().unwrap()));
                }
            }
            start += len;
        }
        Ok(result)
    }
}
#[derive(Default)]
struct Input {
    ring: Option<Ring>,
    playing: bool,
    title: String,
    changed: Option<Instant>,
}
struct Server {
    host: String,
    port: u16,
    shout: bool,
    mount: String,
    password: String,
    auth: String,
    name: String,
    public: u8,
    kbps: i32,
}
const TIMEOUT: Duration = Duration::from_secs(5);
const AGENT: &str = "YarixAmp SHOUTcast Source/1.0";
fn escape(text: &str) -> String {
    let mut result = String::new();
    for b in text.bytes() {
        if b.is_ascii_alphanumeric() || b"-._~/".contains(&b) {
            result.push(b as char);
        } else {
            result.push_str(&format!("%{b:02X}"));
        }
    }
    result
}
impl Server {
    fn parse(s: &Value) -> Option<Self> {
        let get = |key: &str, default: &str| {
            s[key]
                .as_str()
                .filter(|s| !s.is_empty())
                .unwrap_or(default)
                .to_owned()
        };
        let host = get("address", "").trim().to_owned();
        let password = get("password", "");
        let mount = format!("/{}", get("mount", "stream").trim_start_matches('/'));
        if host.is_empty()
            || password.is_empty()
            || host.contains(['/', '@'])
            || [&host, &mount]
                .iter()
                .any(|x| x.contains(char::is_whitespace) || x.contains(char::is_control))
            || password.contains(char::is_control)
        {
            return None;
        }
        let port = u16::try_from(s["port"].as_u64().unwrap_or(8000)).ok()?;
        let shout = s["server"] == "SHOUTcast 1";
        if port == 0 || shout && port == 65535 {
            return None;
        }
        let auth = STANDARD.encode(format!("{}:{password}", get("user", "source")));
        let kbps = get("bitrate", "128")
            .split_whitespace()
            .next()?
            .parse()
            .ok()?;
        if !matches!(kbps, 64 | 96 | 128 | 192 | 256 | 320) {
            return None;
        }
        Some(Self {
            host,
            port,
            shout,
            mount,
            password,
            auth,
            name: get("name", "YarixAmp").replace(char::is_control, " "),
            public: u8::from(s["public"] == true),
            kbps,
        })
    }
    fn address(&self) -> String {
        if self.host.contains(':') {
            format!("[{}]:{}", self.host, self.port)
        } else {
            format!("{}:{}", self.host, self.port)
        }
    }
    fn socket(&self, port: u16, active: &AtomicBool) -> Option<TcpStream> {
        if !active.load(Ordering::Acquire) {
            return None;
        }
        for addr in (self.host.as_str(), port).to_socket_addrs().ok()? {
            if !active.load(Ordering::Acquire) {
                break;
            }
            if let Ok(s) = TcpStream::connect_timeout(&addr, TIMEOUT) {
                s.set_read_timeout(Some(TIMEOUT)).ok()?;
                s.set_write_timeout(Some(TIMEOUT)).ok()?;
                if active.load(Ordering::Acquire) {
                    return Some(s);
                }
            }
        }
        None
    }
    fn open(&self, active: &AtomicBool) -> Result<TcpStream, &'static str> {
        let mut socket = self
            .socket(self.port + u16::from(self.shout), active)
            .ok_or("Cannot reach server, retrying")?;
        let greeting = if self.shout {
            format!("{}\r\n", self.password)
        } else {
            format!(
                "PUT {} HTTP/1.1\r\nHost: {}\r\nAuthorization: Basic {}\r\nUser-Agent: {AGENT}\r\nContent-Type: audio/mpeg\r\nIce-Name: {}\r\nIce-Public: {}\r\nIce-Bitrate: {}\r\nExpect: 100-continue\r\n\r\n",
                self.mount,
                self.address(),
                self.auth,
                self.name,
                self.public,
                self.kbps
            )
        };
        socket
            .write_all(greeting.as_bytes())
            .map_err(|_| "Server write failed")?;
        let mut reply = String::new();
        io::BufReader::new((&socket).take(4096))
            .read_line(&mut reply)
            .map_err(|_| "No response")?;
        if self.shout {
            if !reply.starts_with("OK") {
                return Err("Wrong password or server refused connection");
            }
            write!(
                socket,
                "icy-name:{}\r\nicy-pub:{}\r\nicy-br:{}\r\ncontent-type:audio/mpeg\r\n\r\n",
                self.name, self.public, self.kbps
            )
            .map_err(|_| "Header write failed")?;
        } else {
            match reply.split_whitespace().nth(1) {
                Some("100" | "200") if reply.starts_with("HTTP/") => (),
                Some("401") => return Err("Wrong user or password"),
                Some("403") => return Err("Mount busy or not allowed"),
                _ => return Err("Server refused connection"),
            }
        }
        Ok(socket)
    }
    fn metadata(&self, active: &AtomicBool, title: &str) {
        let Some(mut socket) = self.socket(self.port, active) else {
            return;
        };
        let song = escape(title);
        let query = if self.shout {
            format!(
                "admin.cgi?pass={}&mode=updinfo&song={song}",
                escape(&self.password)
            )
        } else {
            format!(
                "admin/metadata?mount={}&mode=updinfo&song={song}&charset=UTF-8",
                escape(&self.mount)
            )
        };
        let auth = if self.shout {
            String::new()
        } else {
            format!("Authorization: Basic {}\r\n", self.auth)
        };
        let _ = write!(
            socket,
            "GET /{query} HTTP/1.0\r\nHost: {}\r\n{auth}User-Agent: Mozilla/5.0 ({AGENT})\r\n\r\n",
            self.address()
        );
    }
}

fn status(s: &str) {
    println!("{}", json!({"cmd":"setting","key":"status","value":s}));
}
fn broadcast(server: Arc<Server>, input: Arc<Mutex<Input>>, active: Arc<AtomicBool>) {
    while active.load(Ordering::Acquire) {
        status(&format!("Connecting to {}...", server.address()));
        match server.open(&active) {
            Ok(mut socket) => {
                if !active.load(Ordering::Acquire) {
                    break;
                }
                status(&format!(
                    "On air: http://{}{}",
                    server.address(),
                    if server.shout { "/" } else { &server.mount }
                ));
                let (tx, rx) = mpsc::sync_channel::<Vec<u8>>(80);
                let send = active.clone();
                thread::spawn(move || {
                    while let Ok(data) = rx.recv() {
                        if !send.load(Ordering::Acquire) || socket.write_all(&data).is_err() {
                            break;
                        }
                    }
                });
                let mut encoder: Option<Encoder> = None;
                let mut sent = String::new();
                let mut first = true;
                while active.load(Ordering::Acquire) {
                    let (rate, pcm, title) = {
                        let mut i = input.lock().unwrap();
                        let title = if !i.title.is_empty()
                            && i.title != sent
                            && i.changed
                                .is_some_and(|t| t.elapsed() >= Duration::from_secs(1))
                        {
                            Some(i.title.clone())
                        } else {
                            None
                        };
                        let playing = i.playing;
                        let mut rate = encoder.as_ref().map_or(44100, |e| e.1);
                        let mut pcm = None;
                        if let Some(r) = &mut i.ring {
                            if first || !playing {
                                r.pos = None;
                            }
                            if playing {
                                rate = r.rate;
                                pcm = r.read().ok();
                            }
                        }
                        (rate, pcm, title)
                    };
                    first = false;
                    if let Some(title) = title {
                        sent = title.clone();
                        let s = server.clone();
                        let a = active.clone();
                        thread::spawn(move || s.metadata(&a, &title));
                    }
                    if encoder.as_ref().is_none_or(|e| e.1 != rate) {
                        encoder = Encoder::new(rate, server.kbps);
                    }
                    let Some(enc) = &encoder else {
                        status("Cannot start MP3 encoder");
                        return;
                    };
                    let delay = if pcm.is_some() { 20 } else { 100 };
                    let samples = pcm.unwrap_or_else(|| vec![0.; rate as usize / 5]);
                    if !samples.is_empty() {
                        let Some(data) = enc.encode(&samples) else {
                            break;
                        };
                        if tx.try_send(data).is_err() {
                            break;
                        }
                    }
                    thread::sleep(Duration::from_millis(delay));
                }
            }
            Err(e) => {
                if active.load(Ordering::Acquire) {
                    status(e);
                }
            }
        }
        if active.load(Ordering::Acquire) {
            thread::park_timeout(Duration::from_secs(10));
        }
    }
}

fn main() {
    let input = Arc::new(Mutex::new(Input::default()));
    let mut active = Arc::new(AtomicBool::new(false));
    let mut current = None;
    for line in io::stdin().lock().lines().map_while(Result::ok) {
        let Ok(e) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        match e["event"].as_str().unwrap_or_default() {
            "hello" | "settings" => {
                if e["event"] == "hello" {
                    if e["supports"]
                        .as_array()
                        .is_some_and(|a| a.iter().any(|v| v == "audio.process"))
                    {
                        println!("{}", json!({"cmd":"audio_subscribe","stream":"process"}));
                    } else {
                        status("Audio processing unavailable");
                        continue;
                    }
                }
                let mut settings = e["settings"].clone();
                if let Some(values) = settings.as_object_mut() {
                    values.remove("status");
                }
                let config = (settings, e["offline"] != false);
                if current.as_ref() == Some(&config) {
                    continue;
                }
                active.store(false, Ordering::Release);
                if config.1 {
                    status("Offline: use Allow Network Once in Plug-ins");
                } else if let Some(server) = Server::parse(&config.0) {
                    active = Arc::new(AtomicBool::new(true));
                    let (a, i) = (active.clone(), input.clone());
                    thread::spawn(move || broadcast(Arc::new(server), i, a));
                } else {
                    status("Set the server's address and password");
                }
                current = Some(config);
            }
            "audio_ready" if e["stream"] == "process" => {
                input.lock().unwrap().ring = e["path"].as_str().and_then(Ring::open)
            }
            "state" => input.lock().unwrap().playing = e["state"] == "playing",
            "track" => {
                let mut i = input.lock().unwrap();
                let t = e["title"].as_str().unwrap_or_default();
                i.title = match e["artist"].as_str() {
                    Some(a) if !a.is_empty() => format!("{a} - {t}"),
                    _ => t.into(),
                };
                i.changed = Some(Instant::now());
            }
            "quit" => break,
            _ => (),
        }
    }
    active.store(false, Ordering::Release);
}
