#[cfg(not(unix))]
fn main() {}

#[cfg(unix)]
fn main() {
    discord::run()
}

#[cfg(unix)]
mod discord {
    use serde_json::{Value, json};
    use std::{
        env,
        io::{self, BufRead, Read, Write},
        os::unix::net::UnixStream,
        path::PathBuf,
        sync::mpsc,
        time::{Duration, SystemTime, UNIX_EPOCH},
    };

    fn fit(text: &str) -> String {
        let mut s: String = text.chars().take(128).collect();
        while s.chars().count() < 2 {
            s.push('\u{2800}');
        }
        s
    }

    fn activity(track: &Value, start: i64) -> Value {
        let text = |key: &str| track[key].as_str().unwrap_or_default();
        let title = if !text("title").is_empty() {
            text("title")
        } else if text("url").starts_with('/') {
            text("url").rsplit('/').next().unwrap_or_default()
        } else {
            "Radio"
        };
        let mut a = json!({"type":2,"details":fit(title),"timestamps":{"start":start}});
        if !text("artist").is_empty() {
            a["state"] = fit(text("artist")).into();
        }
        if !text("album").is_empty() {
            a["assets"] = json!({"large_text":fit(text("album"))});
        }
        if track["stream"] != true
            && let Some(duration) = track["duration"].as_f64().filter(|d| *d > 0.)
        {
            a["timestamps"]["end"] = start.saturating_add((duration * 1000.) as i64).into();
        }
        a
    }

    fn frame(s: &mut UnixStream, op: u32, data: &[u8]) -> io::Result<()> {
        s.write_all(&op.to_le_bytes())?;
        s.write_all(&(data.len() as u32).to_le_bytes())?;
        s.write_all(data)
    }

    fn exchange(s: &mut UnixStream, op: u32, body: Value) -> io::Result<Value> {
        frame(s, op, body.to_string().as_bytes())?;
        for _ in 0..4 {
            let mut header = [0; 8];
            s.read_exact(&mut header)?;
            let n = u32::from_le_bytes(header[4..].try_into().unwrap());
            if n > 65536 {
                return Err(io::ErrorKind::InvalidData.into());
            }
            let mut data = vec![0; n as usize];
            s.read_exact(&mut data)?;
            match u32::from_le_bytes(header[..4].try_into().unwrap()) {
                1 => return Ok(serde_json::from_slice(&data)?),
                3 => frame(s, 4, &data)?,
                _ => break,
            }
        }
        Err(io::ErrorKind::InvalidData.into())
    }

    fn connect() -> Option<UnixStream> {
        let mut seen = std::collections::HashSet::new();
        for dir in ["XDG_RUNTIME_DIR", "TMPDIR", "TMP", "TEMP"]
            .into_iter()
            .filter_map(env::var_os)
            .map(PathBuf::from)
            .chain([PathBuf::from("/tmp")])
        {
            if !dir.is_absolute() || !seen.insert(dir.clone()) {
                continue;
            }
            for i in 0..10 {
                let Ok(mut s) = UnixStream::connect(dir.join(format!("discord-ipc-{i}"))) else {
                    continue;
                };
                let timeout = Some(Duration::from_millis(500));
                s.set_read_timeout(timeout).ok()?;
                s.set_write_timeout(timeout).ok()?;
                if exchange(&mut s, 0, json!({"v":1,"client_id":"1582395504904503298"}))
                    .is_ok_and(|r| r["evt"] == "READY")
                {
                    return Some(s);
                }
            }
        }
        None
    }

    fn now() -> i64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as i64
    }

    pub fn run() {
        let (tx, rx) = mpsc::sync_channel::<Value>(128);
        std::thread::spawn(move || {
            let (mut online, mut playing, mut pending) = (false, false, false);
            let mut track = Value::Null;
            let mut shown: Option<(Value, i64)> = None;
            let mut socket = None;
            let mut start = now();
            loop {
                let event = if pending {
                    match rx.recv_timeout(Duration::from_secs(1)) {
                        Ok(e) => Some(e),
                        Err(mpsc::RecvTimeoutError::Timeout) => None,
                        Err(_) => break,
                    }
                } else if let Ok(e) = rx.recv() {
                    Some(e)
                } else {
                    break;
                };
                if let Some(e) = event {
                    match e["event"].as_str().unwrap_or_default() {
                        "hello" | "settings" => online = e["offline"] == false,
                        "track" if e["url"].is_string() => track = e,
                        "state" | "seek" => {
                            if e["event"] == "state" {
                                playing = e["state"] == "playing";
                            }
                            start = now().saturating_sub(
                                (e["position"].as_f64().unwrap_or_default() * 1000.) as i64,
                            );
                        }
                        _ => continue,
                    }
                    pending = true;
                    continue;
                }
                pending = false;
                let publish = online && playing && !track.is_null();
                let mut args = json!({"pid":std::process::id()});
                if publish {
                    if shown
                        .as_ref()
                        .is_some_and(|(old, t)| old == &track && t.abs_diff(start) < 1000)
                    {
                        continue;
                    }
                    args["activity"] = activity(&track, start);
                } else if shown.is_none() {
                    continue;
                }
                for _ in 0..2 {
                    if socket.is_none() && publish {
                        socket = connect();
                    }
                    let Some(s) = &mut socket else { break };
                    if let Ok(r) = exchange(
                        s,
                        1,
                        json!({"cmd":"SET_ACTIVITY","nonce":now().to_string(),"args":args}),
                    ) {
                        if r["evt"] == "ERROR" {
                            eprintln!("Discord rejected activity");
                        } else {
                            shown = publish.then(|| (track.clone(), start));
                        }
                        break;
                    }
                    socket = None;
                    shown = None;
                }
                if !online {
                    socket = None;
                    shown = None;
                }
            }
        });
        for line in io::stdin().lock().lines().map_while(Result::ok) {
            if let Ok(e) = serde_json::from_str::<Value>(&line)
                && (e["event"] == "quit" || tx.send(e).is_err())
            {
                break;
            }
        }
    }

    #[test]
    fn bounded_presence() {
        let mut t = json!({"url":"/Music/Untitled.mp3","duration":200});
        let a = activity(&t, 950000);
        assert_eq!(a["details"], "Untitled.mp3");
        assert_eq!(a["timestamps"]["end"], 1150000);
        t["stream"] = true.into();
        t["url"] = "https://example.invalid/secret".into();
        assert_eq!(
            activity(&t, 0),
            json!({"type":2,"details":"Radio","timestamps":{"start":0}})
        );
        assert_eq!(fit("X"), "X\u{2800}");
        assert_eq!(fit(&"a".repeat(300)).len(), 128);
    }
}
