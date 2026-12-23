use super::*;
use std::{
    collections::VecDeque,
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    ops::Range,
    sync::Mutex,
    thread,
};
const BLOCK: u64 = 512 << 10;
fn range(s: &str, size: u64) -> Option<Range<u64>> {
    let (a, b) = s.strip_prefix("bytes=")?.split_once('-')?;
    if size == 0 || !a.bytes().chain(b.bytes()).all(|c| c.is_ascii_digit()) {
        return None;
    }
    if a.is_empty() {
        let n = b.parse::<u64>().ok()?;
        return (n > 0).then_some(size.saturating_sub(n)..size);
    }
    let start = a.parse().ok()?;
    let end = if b.is_empty() {
        size
    } else {
        b.parse::<u64>().ok()?.saturating_add(1).min(size)
    };
    (start < end).then_some(start..end)
}
struct Audio {
    path: String,
    first: Vec<u8>,
    size: u64,
    mime: String,
}
impl Audio {
    fn open(web: &Web, path: String, convert: bool) -> Result<Self> {
        let mut res = web.request(&path, "GET", None, (!convert).then_some("bytes=0-524287"))?;
        let mime = res
            .headers()
            .get("Content-Type")
            .and_then(|s| s.to_str().ok())
            .unwrap_or("application/octet-stream")
            .split(';')
            .next()
            .unwrap()
            .to_owned();
        if !mime.starts_with("audio/")
            && !matches!(mime.as_str(), "video/mp4" | "application/octet-stream")
        {
            return Err(BAD);
        }
        let (size, first) = if res.status() == 206 {
            let r = res
                .headers()
                .get("Content-Range")
                .and_then(|s| s.to_str().ok())
                .ok_or(BAD)?;
            let size = r
                .split_once('/')
                .and_then(|(_, n)| n.parse::<u64>().ok())
                .filter(|&n| n > 0)
                .ok_or(BAD)?;
            let end = size.min(BLOCK);
            if r != format!("bytes 0-{}/{size}", end - 1) {
                return Err(BAD);
            }
            (size, read(&mut res, end)?)
        } else {
            let bytes = res
                .body_mut()
                .with_config()
                .limit(64 << 20)
                .read_to_vec()
                .map_err(|_| BAD)?;
            if bytes.is_empty() {
                return Err(BAD);
            }
            (bytes.len() as u64, bytes)
        };
        Ok(Self {
            path,
            first,
            size,
            mime,
        })
    }
    fn block(&self, web: &Web, start: u64, end: u64) -> Result<Vec<u8>> {
        if end <= self.first.len() as u64 {
            return Ok(self.first[start as usize..end as usize].to_vec());
        }
        let spec = format!("{start}-{}", end - 1);
        let mut res = web.request(&self.path, "GET", None, Some(&format!("bytes={spec}")))?;
        if res.status() != 206
            || res
                .headers()
                .get("Content-Range")
                .and_then(|s| s.to_str().ok())
                != Some(&format!("bytes {spec}/{}", self.size))
        {
            return Err(BAD);
        }
        read(&mut res, end - start)
    }
}
fn read(res: &mut Response<ureq::Body>, size: u64) -> Result<Vec<u8>> {
    let data = res
        .body_mut()
        .with_config()
        .limit(size + 1)
        .read_to_vec()
        .map_err(|_| BAD)?;
    if data.len() as u64 != size {
        return Err(BAD);
    }
    Ok(data)
}
struct Source {
    web: Web,
    audio: Option<Audio>,
    cover: Vec<String>,
    path: String,
}
type Sources = Arc<Mutex<VecDeque<Arc<Source>>>>;
pub struct Relay {
    sources: Sources,
    port: u16,
    active: Arc<AtomicBool>,
}
impl Drop for Relay {
    fn drop(&mut self) {
        self.active.store(false, Ordering::Release);
        self.sources.lock().unwrap().clear();
    }
}
impl Relay {
    pub fn new() -> Result<Self> {
        let listener =
            TcpListener::bind("127.0.0.1:0").map_err(|_| "Cannot start local playback")?;
        let port = listener.local_addr().map_err(|_| BAD)?.port();
        listener.set_nonblocking(true).map_err(|_| BAD)?;
        let sources: Sources = Arc::default();
        let active = Arc::new(AtomicBool::new(true));
        let (live, list) = (active.clone(), sources.clone());
        thread::spawn(move || {
            while live.load(Ordering::Acquire) {
                if let Ok((socket, _)) = listener.accept() {
                    if Arc::strong_count(&list) > 10 {
                        continue;
                    }
                    let list = list.clone();
                    let live = live.clone();
                    thread::spawn(move || {
                        let _ = serve(socket, list, live);
                    });
                } else {
                    thread::sleep(Duration::from_millis(30))
                }
            }
        });
        Ok(Self {
            sources,
            port,
            active,
        })
    }
    pub fn add(
        &self,
        web: Web,
        audio: Option<(String, &str, bool)>,
        cover: Vec<String>,
    ) -> Result<Value> {
        let prefix = format!("/{}", uuid::Uuid::new_v4());
        let base = format!("http://127.0.0.1:{}{prefix}", self.port);
        let mut out = json!({});
        if !cover.is_empty() {
            out["art"] = json!(format!("{base}/cover"))
        }
        let (path, audio) = if let Some((target, ext, convert)) = audio {
            let path = format!("{prefix}/audio.{ext}");
            out["stream"] = json!(format!("{base}/audio.{ext}"));
            (path, Some(Audio::open(&web, target, convert)?))
        } else {
            (format!("{prefix}/"), None)
        };
        let mut list = self.sources.lock().unwrap();
        let same = |s: &&Arc<Source>| s.audio.is_some() == audio.is_some();
        if list.iter().filter(same).count() >= 4
            && let Some(i) = list.iter().position(|s| same(&s))
        {
            list.remove(i);
        }
        list.push_back(Arc::new(Source {
            web,
            audio,
            cover,
            path,
        }));
        Ok(out)
    }
}
fn serve(mut socket: TcpStream, list: Sources, live: Arc<AtomicBool>) -> io::Result<()> {
    socket.set_nonblocking(false)?;
    socket.set_read_timeout(Some(Duration::from_secs(3)))?;
    socket.set_write_timeout(Some(Duration::from_secs(8)))?;
    let mut buf = [0; 8192];
    let mut n = 0;
    while !buf[..n].windows(4).any(|s| s == b"\r\n\r\n") {
        let count = socket.read(&mut buf[n..])?;
        if count == 0 {
            return Ok(());
        }
        n += count;
    }
    let mut headers = [httparse::EMPTY_HEADER; 32];
    let mut req = httparse::Request::new(&mut headers);
    if !matches!(req.parse(&buf[..n]), Ok(httparse::Status::Complete(_))) {
        return Ok(());
    }
    let path = req.path.unwrap_or("");
    let source = list
        .lock()
        .unwrap()
        .iter()
        .find(|s| {
            s.path == path && s.audio.is_some()
                || !s.cover.is_empty()
                    && path == format!("{}/cover", s.path.rsplit_once('/').unwrap().0)
        })
        .cloned();
    let error = |s: &mut TcpStream, code: &str| {
        write!(
            s,
            "HTTP/1.1 {code}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
        )
    };
    let Some(src) = source else {
        return error(&mut socket, "404 Not Found");
    };
    if !matches!(req.method, Some("GET" | "HEAD")) {
        return error(&mut socket, "405 Method Not Allowed");
    }
    let head = req.method == Some("HEAD");
    if path.ends_with("/cover") {
        for target in &src.cover {
            if let Ok(mut res) = src.web.request(target, "GET", None, None)
                && let Ok(bytes) = res.body_mut().with_config().limit(8 << 20).read_to_vec()
                && let Some(mime) = if bytes.starts_with(&[255, 216]) {
                    Some("image/jpeg")
                } else if bytes.starts_with(b"\x89PNG") {
                    Some("image/png")
                } else {
                    None
                }
            {
                write!(
                    socket,
                    "HTTP/1.1 200 OK\r\nContent-Type: {mime}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
                    bytes.len()
                )?;
                if !head {
                    socket.write_all(&bytes)?
                }
                return Ok(());
            }
        }
        return error(&mut socket, "404 Not Found");
    }
    let audio = src.audio.as_ref().unwrap();
    let size = audio.size;
    let mut ranges = req
        .headers
        .iter()
        .filter(|h| h.name.eq_ignore_ascii_case("range"));
    let (part, status) = if let Some(h) = ranges.next() {
        let Some(r) = std::str::from_utf8(h.value)
            .ok()
            .and_then(|s| range(s, size))
            .filter(|_| ranges.next().is_none())
        else {
            return error(&mut socket, "416 Range Not Satisfiable");
        };
        let status = format!(
            "206 Partial Content\r\nContent-Range: bytes {}-{}/{size}",
            r.start,
            r.end - 1
        );
        (r, status)
    } else {
        (0..size, "200 OK".into())
    };
    let mut pos = part.start;
    while pos < part.end && live.load(Ordering::Acquire) && src.web.active.load(Ordering::Acquire) {
        let end = if pos < audio.first.len() as u64 {
            part.end.min(audio.first.len() as u64).min(pos + BLOCK)
        } else {
            pos.saturating_add(BLOCK).min(part.end)
        };
        let bytes = if head {
            vec![]
        } else if let Ok(b) = audio.block(&src.web, pos, end) {
            b
        } else if pos == part.start {
            return error(&mut socket, "502 Bad Gateway");
        } else {
            break;
        };
        if pos == part.start {
            write!(
                socket,
                "HTTP/1.1 {status}\r\nAccept-Ranges: bytes\r\nContent-Length: {}\r\nContent-Type: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
                part.end - part.start,
                audio.mime
            )?;
        }
        if head {
            break;
        }
        socket.write_all(&bytes)?;
        pos = end;
    }
    Ok(())
}
#[test]
fn bounds() {
    assert_eq!(range("bytes=123-899999", 900000), Some(123..900000));
    assert_eq!(range("bytes=43-", 99), Some(43..99));
    assert_eq!(range("bytes=-9", 99), Some(90..99));
    assert_eq!(range("bytes=0-18446744073709551615", 99), Some(0..99));
    for s in [
        "bytes=-",
        "bytes=-0",
        "bytes=7-2",
        "bytes=99-",
        "bytes=0-3,6-9",
        "bytes=+1-2",
    ] {
        assert!(range(s, 99).is_none())
    }
}
#[test]
fn seek_and_cover() -> Result<()> {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let server = thread::spawn(move || {
        for socket in listener.incoming().take(3) {
            let mut s = socket.unwrap();
            s.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
            let mut input = io::BufReader::new(&s);
            let mut req = String::new();
            while !req.ends_with("\r\n\r\n") {
                assert!(input.read_line(&mut req).unwrap() > 0)
            }
            let req = req.to_ascii_lowercase();
            assert!(req.contains("authorization: test-token"));
            if req.starts_with("get /cover ") {
                s.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: image/jpeg\r\nContent-Length: 3\r\nConnection: close\r\n\r\n\xff\xd8\xff").unwrap();
                continue;
            }
            let r = range(
                req.split("range: ").nth(1).unwrap().lines().next().unwrap(),
                900000,
            )
            .unwrap();
            write!(s,"HTTP/1.1 206 Partial Content\r\nContent-Type: audio/flac\r\nContent-Range: bytes {}-{}/900000\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",r.start,r.end-1,r.end-r.start).unwrap();
            s.write_all(&r.map(|n| n as u8).collect::<Vec<_>>())
                .unwrap();
        }
    });
    let online = Arc::new(AtomicBool::new(true));
    let web = Web::new(
        &base,
        vec![("Authorization", "test-token".into())],
        online.clone(),
    )?;
    let relay = Relay::new()?;
    let out = relay.add(
        web,
        Some(("/audio".into(), "flac", false)),
        vec!["/cover".into()],
    )?;
    assert!(!out.to_string().contains("token"));
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .proxy(None)
        .timeout_global(Some(Duration::from_secs(5)))
        .build()
        .into();
    let mut resp = agent
        .get(text(&out["stream"]))
        .header("Range", "bytes=70000-899999")
        .call()
        .unwrap();
    assert_eq!(resp.status(), 206);
    assert_eq!(
        resp.body_mut()
            .with_config()
            .limit(900001)
            .read_to_vec()
            .unwrap(),
        (70000..900000).map(|v| v as u8).collect::<Vec<_>>()
    );
    let mut cover = agent.get(text(&out["art"])).call().unwrap();
    assert_eq!(cover.body_mut().read_to_vec().unwrap(), [255, 216, 255]);
    server.join().unwrap();
    assert!(
        agent
            .get(format!("{}?x=1", text(&out["stream"])))
            .call()
            .is_err()
    );
    Ok(())
}
