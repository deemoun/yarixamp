//! Explicit CLI and desktop streams. Only the producer touches the HTTP reader and decoder.
use crate::audio::stream::Radio;
use rodio::{Decoder, Source};
use std::{
    io::{self, Read},
    sync::{
        Arc, Mutex, Weak,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};
use symphonia_core::io::ReadOnlySource;
use url::Url;

#[derive(Clone, Default, Debug, PartialEq)]
pub struct Info {
    pub station: String,
    pub title: String,
    pub genre: String,
    pub bitrate: u32,
}

type Updates = Option<Weak<Mutex<Info>>>;

fn clean(bytes: &[u8]) -> String {
    let decoded = String::from_utf8_lossy(bytes);
    let text = if matches!(decoded, std::borrow::Cow::Owned(_)) {
        encoding_rs::WINDOWS_1252
            .decode_without_bom_handling(bytes)
            .0
    } else {
        decoded
    };
    text.trim()
        .chars()
        .filter(|c| !c.is_control())
        .take(256)
        .collect()
}

fn check(updates: &Updates) -> io::Result<()> {
    if updates.as_ref().is_some_and(|u| u.strong_count() == 0) {
        return Err(io::Error::other("stream canceled"));
    }
    Ok(())
}

struct Icy<R> {
    reader: R,
    interval: usize,
    left: usize,
    updates: Updates,
}
impl<R: Read> Read for Icy<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        check(&self.updates)?;
        if self.interval == 0 || buf.is_empty() {
            return self.reader.read(buf);
        }
        if self.left == 0 {
            let mut size = [0];
            self.reader.read_exact(&mut size)?;
            let mut block = [0; 4080];
            let data = &mut block[..size[0] as usize * 16];
            self.reader.read_exact(data)?;
            if !data.is_empty()
                && let Some(info) = self.updates.as_ref().and_then(Weak::upgrade)
            {
                let prefix = b"StreamTitle='";
                if let Some(i) = data
                    .windows(prefix.len())
                    .position(|s| s.eq_ignore_ascii_case(prefix))
                {
                    let rest = &data[i + prefix.len()..];
                    if let Some(end) = rest.windows(2).position(|s| s == b"';") {
                        info.lock().unwrap().title = clean(&rest[..end]);
                    }
                }
            }
            self.left = self.interval;
        }
        let n = buf.len().min(self.left);
        let got = self.reader.read(&mut buf[..n])?;
        self.left -= got;
        Ok(got)
    }
}

pub fn address(address: &str) -> Result<Url, &'static str> {
    let url = Url::parse(address).map_err(|_| "invalid stream address")?;
    if !crate::directory::web(&url) {
        return Err("expected an HTTP(S) audio URL without credentials");
    }
    Ok(url)
}

type Response = ureq::http::Response<ureq::Body>;
fn request(mut url: Url, updates: &Updates, icy: bool) -> Result<(Url, Response), &'static str> {
    let timeout = Some(Duration::from_secs(12));
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .https_only(url.scheme() == "https")
        .timeout_resolve(timeout)
        .timeout_connect(timeout)
        .timeout_recv_response(timeout)
        .timeout_per_read(timeout)
        .max_redirects(0)
        .build()
        .into();
    let mut redirects = 0;
    let response = loop {
        check(updates).map_err(|_| "stream canceled")?;
        let response = agent
            .get(url.as_str())
            .header(
                "User-Agent",
                concat!("YarixAmp/", env!("CARGO_PKG_VERSION")),
            )
            .header("Icy-MetaData", if icy { "1" } else { "0" })
            .call()
            .map_err(|_| "could not open HTTP audio stream")?;
        if response.status().is_success() {
            break response;
        }
        if !response.status().is_redirection() || redirects >= 4 {
            return Err("stream redirect failed");
        }
        let next = response
            .headers()
            .get("location")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| url.join(v).ok())
            .ok_or("invalid stream redirect")?;
        if url.scheme() == "https" && next.scheme() != "https" {
            return Err("insecure stream redirect");
        }
        url = address(next.as_str())?;
        redirects += 1;
    };
    Ok((url, response))
}

fn bounded(mut response: Response, limit: u64) -> Result<Vec<u8>, &'static str> {
    response
        .body_mut()
        .with_config()
        .limit(limit)
        .read_to_vec()
        .map_err(|_| "invalid or oversized radio response")
}

pub fn fetch_directory(
    provider: &str,
    custom: &str,
    limit: usize,
) -> Result<Vec<crate::library::Station>, &'static str> {
    for source in crate::directory::urls(provider, custom, limit) {
        if let Ok((url, response)) = request(source, &None, false)
            && response.status() == 200
            && let Ok(data) = bounded(response, 32 << 20)
            && let Some(rows) = crate::directory::parse(provider, &url, &data, limit)
        {
            return Ok(rows);
        }
    }
    Err("Could not load stations. Previous list kept.")
}

struct Segments {
    url: Url,
    list: crate::hls::Playlist,
    next: usize,
    buffer: io::Cursor<Vec<u8>>,
    updates: Updates,
}
impl Read for Segments {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        loop {
            check(&self.updates)?;
            let n = self.buffer.read(buf)?;
            if n != 0 || buf.is_empty() {
                return Ok(n);
            }
            if self.list.is_encrypted || self.list.has_init_section {
                return Err(io::Error::other("unsupported HLS format"));
            }
            let index = self.next.saturating_sub(self.list.media_sequence);
            if let Some(segment) = self.list.segments.get(index) {
                let (_, response) =
                    request(segment.clone(), &self.updates, false).map_err(io::Error::other)?;
                let bytes = bounded(response, 16 << 20).map_err(io::Error::other)?;
                let (_, audio) = crate::hls::audio(&bytes)
                    .ok_or_else(|| io::Error::other("invalid HLS audio"))?;
                self.buffer = io::Cursor::new(audio);
                self.next = self.list.media_sequence + index + 1;
            } else {
                if self.list.is_ended {
                    return Ok(0);
                }
                for _ in 0..(self.list.target_duration * 5.).max(10.) as usize {
                    check(&self.updates)?;
                    thread::sleep(Duration::from_millis(100));
                }
                let (url, response) =
                    request(self.url.clone(), &self.updates, false).map_err(io::Error::other)?;
                let bytes = bounded(response, 1 << 20).map_err(io::Error::other)?;
                self.list = std::str::from_utf8(&bytes)
                    .ok()
                    .filter(|s| s.contains("#EXT-X-"))
                    .and_then(|s| crate::hls::parse(s, &url, Some(self.next)))
                    .ok_or_else(|| io::Error::other("invalid HLS reload"))?;
            }
        }
    }
}

fn connect(raw: &str, updates: Updates) -> Result<impl Source + Send + 'static, &'static str> {
    let mut target = address(raw)?;
    let mut depth = 0;
    let reader: Box<dyn Read + Send + Sync> = loop {
        if depth > 4 {
            return Err("too many nested playlists");
        }
        let (url, response) = request(target, &updates, updates.is_some())?;
        let mime = response
            .headers()
            .get("content-type")
            .and_then(|v| v.to_str().ok())
            .unwrap_or_default()
            .to_lowercase();
        let path = url.path().to_lowercase();
        if updates.is_some()
            && (mime.contains("mpegurl")
                || mime.contains("scpls")
                || [".m3u8", ".m3u", ".pls"]
                    .iter()
                    .any(|ext| path.ends_with(ext)))
        {
            let bytes = bounded(response, 1 << 20)?;
            let text = String::from_utf8_lossy(&bytes);
            if text.contains("#EXT-X-") {
                let list = crate::hls::parse(&text, &url, None).ok_or("invalid HLS playlist")?;
                if list.is_encrypted || list.has_init_section {
                    return Err("Encrypted or fragmented HLS requires the Swift player");
                }
                if let Some(variant) = list.preferred_variant {
                    target = variant;
                } else {
                    if list.segments.is_empty() {
                        return Err("no HLS audio segments");
                    }
                    let next = list.media_sequence + list.start_index;
                    break Box::new(Segments {
                        url,
                        list,
                        next,
                        buffer: io::Cursor::default(),
                        updates,
                    });
                }
            } else {
                let rows = crate::directory::parse("custom", &url, &bytes, 1)
                    .ok_or("no web stream in playlist")?;
                target = address(&rows[0].url_resolved)?;
                if url.scheme() == "https" && target.scheme() == "http" {
                    return Err("insecure playlist redirect");
                }
            }
            depth += 1;
            continue;
        }
        if let Some(info) = updates.as_ref().and_then(Weak::upgrade) {
            let header = |key: &str| {
                response
                    .headers()
                    .get(key)
                    .map(|v| clean(v.as_bytes()))
                    .unwrap_or_default()
            };
            *info.lock().unwrap() = Info {
                station: header("icy-name"),
                genre: header("icy-genre"),
                bitrate: header("icy-br").parse().unwrap_or_default(),
                title: String::new(),
            };
        }
        let interval = match response.headers().get("icy-metaint") {
            None => 0,
            Some(v) => v
                .to_str()
                .ok()
                .and_then(|s| s.parse::<usize>().ok())
                .ok_or("invalid ICY interval")?,
        };
        break Box::new(Icy {
            reader: response.into_body().into_reader(),
            interval,
            left: interval,
            updates,
        });
    };
    Decoder::builder()
        .with_data(ReadOnlySource::new(reader))
        .with_seekable(false)
        .with_gapless(false)
        .build()
        .map_err(|_| "unsupported or invalid stream (use a direct audio URL)")
}

struct Live {
    pcm: Arc<Radio>,
    done: Arc<AtomicBool>,
    rate: rodio::SampleRate,
    block: [[f32; 512]; 2],
    index: usize,
    end: usize,
}

impl Iterator for Live {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        if self.index == self.end {
            let done = self.done.load(Ordering::Acquire);
            let count = self.pcm.queued().min(512) as usize;
            if done && count == 0 {
                return None;
            }
            let n = if count == 0 { 512 } else { count };
            let [l, r] = &mut self.block;
            self.pcm.pull(&mut l[..n], &mut r[..n]);
            self.index = 0;
            self.end = 2 * n;
        }
        let i = self.index;
        self.index += 1;
        Some(self.block[i % 2][i / 2])
    }
}
impl Source for Live {
    fn current_span_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> rodio::ChannelCount {
        2.try_into().unwrap()
    }
    fn sample_rate(&self) -> rodio::SampleRate {
        self.rate
    }
    fn total_duration(&self) -> Option<Duration> {
        None
    }
}

type Reply = Result<Live, &'static str>;
fn spawn(address: &str, updates: Updates) -> mpsc::Receiver<Reply> {
    let (tx, rx) = mpsc::sync_channel(1);
    let address = address.to_owned();
    thread::spawn(move || {
        if let Err(error) = produce(&address, &tx, updates) {
            let _ = tx.send(Err(error));
        }
    });
    rx
}

/// Dropping the tuner cancels pending work and further reads on this station.
pub struct Tuner {
    info: Arc<Mutex<Info>>,
    pending: Option<mpsc::Receiver<Reply>>,
    started: Instant,
}
impl Tuner {
    pub fn start(url: &str) -> Self {
        let info = Arc::new(Mutex::new(Info::default()));
        let pending = Some(spawn(url, Some(Arc::downgrade(&info))));
        Self {
            info,
            pending,
            started: Instant::now(),
        }
    }
    pub fn connecting(&self) -> bool {
        self.pending.is_some()
    }
    pub fn info(&self) -> Info {
        self.info.lock().unwrap().clone()
    }
    pub fn poll(&mut self) -> Result<Option<Box<dyn Source + Send>>, &'static str> {
        let Some(rx) = &self.pending else {
            return Ok(None);
        };
        let reply = rx.try_recv();
        if matches!(reply, Err(mpsc::TryRecvError::Empty))
            && self.started.elapsed() < Duration::from_secs(20)
        {
            return Ok(None);
        }
        self.pending = None;
        let live = reply.map_err(|_| "no playable stream data")??;
        live.pcm.play();
        Ok(Some(Box::new(live)))
    }
}

pub fn open(address: &str) -> Result<Box<dyn Source + Send>, &'static str> {
    let rx = spawn(address, None);
    let live = rx
        .recv_timeout(Duration::from_secs(20))
        .map_err(|_| "no playable stream data")??;
    live.pcm.play();
    Ok(Box::new(live))
}

fn produce(
    address: &str,
    tx: &mpsc::SyncSender<Reply>,
    updates: Updates,
) -> Result<(), &'static str> {
    let mut decoder = connect(address, updates.clone())?;
    let rate = decoder.sample_rate();
    let channels = decoder.channels();
    if channels.get() > 2 || !(8000..=192000).contains(&rate.get()) {
        return Err("unsupported stream format");
    }
    let pcm = Arc::new(Radio::new(rate.get(), rate.get() as usize * 3));
    let done = Arc::new(AtomicBool::new(false));
    let mut waiting = Some(Live {
        pcm: pcm.clone(),
        done: done.clone(),
        rate,
        block: [[0.; 512]; 2],
        index: 0,
        end: 0,
    });
    let mut left = [0.; 1024];
    let mut right = [0.; 1024];

    loop {
        if Arc::strong_count(&pcm) == 1 || check(&updates).is_err() {
            return Ok(());
        }
        let mut n = 0;
        while n < left.len() {
            let Some(l) = decoder.next() else { break };
            let r = if channels.get() == 1 {
                l
            } else {
                let Some(r) = decoder.next() else { break };
                r
            };
            left[n] = l;
            right[n] = r;
            n += 1;
        }
        if n == 0 || decoder.channels() != channels || decoder.sample_rate() != rate {
            break;
        }
        while !pcm.push(&left[..n], &right[..n]) {
            if Arc::strong_count(&pcm) == 1 || check(&updates).is_err() {
                return Ok(());
            }
            thread::sleep(Duration::from_millis(10));
        }
        if pcm.queued() >= u64::from(rate.get()) * 3 / 4
            && let Some(live) = waiting.take()
            && tx.send(Ok(live)).is_err()
        {
            return Ok(());
        }
    }
    done.store(true, Ordering::Release);
    if let Some(live) = waiting {
        if pcm.queued() == 0 {
            return Err("empty audio stream");
        }
        let _ = tx.send(Ok(live));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{io::Write, net::TcpListener};

    #[test]
    fn fragmented_titles_preserve_audio_and_cancel() {
        let info = Arc::new(Mutex::new(Info::default()));
        let mut bytes = Vec::new();
        for title in ["Björk - Jóga", "Группа - Трек", ""] {
            bytes.extend(b"pcm");
            let mut tag = format!("StreamTitle='{title}';").into_bytes();
            tag.resize(tag.len().div_ceil(16) * 16, 0);
            bytes.push((tag.len() / 16) as u8);
            bytes.extend(tag);
        }
        bytes.extend(b"pcm");
        let mut icy = Icy {
            reader: bytes.as_slice(),
            interval: 3,
            left: 3,
            updates: Some(Arc::downgrade(&info)),
        };
        for expected in ["", "Björk - Jóga", "Группа - Трек", ""] {
            for byte in b"pcm" {
                let mut single = [0];
                icy.read_exact(&mut single).unwrap();
                assert_eq!(*byte, single[0]);
            }
            assert_eq!(info.lock().unwrap().title, expected);
        }
        drop(info);
        assert!(icy.read(&mut [0]).is_err());
    }

    #[test]
    fn reload_skips_old_segments_and_stops_on_cancel() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = Url::parse(&format!("http://{}/list", listener.local_addr().unwrap())).unwrap();
        let info = Arc::new(Mutex::new(Info::default()));
        let list = crate::hls::parse("#EXT-X-MEDIA-SEQUENCE:4\nold", &url, None).unwrap();
        let mut reader = Segments {
            url,
            list,
            next: 5,
            buffer: io::Cursor::default(),
            updates: Some(Arc::downgrade(&info)),
        };
        reader.list.target_duration = 1.;
        let server = thread::spawn(move || {
            for (path, body) in [
                ("list", &b"#EXT-X-MEDIA-SEQUENCE:4\nold\nnew"[..]),
                ("new", b"\xff\xf1\x01"),
            ] {
                let (mut stream, _) = listener.accept().unwrap();
                let mut buf = [0; 4096];
                let n = stream.read(&mut buf).unwrap();
                assert!(buf[..n].starts_with(format!("GET /{path} ").as_bytes()));
                write!(
                    stream,
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                )
                .unwrap();
                stream.write_all(body).unwrap();
            }
        });
        let mut buf = [0; 3];
        reader.read_exact(&mut buf).unwrap();
        assert_eq!(reader.next, 6);
        drop(info);
        assert_eq!(
            reader.read(&mut buf).unwrap_err().to_string(),
            "stream canceled"
        );
        server.join().unwrap();
    }

    #[test]
    fn directory_to_hls_audio() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let directory = format!("#EXTM3U\n#EXTINF:-1,Local\n{base}/master.m3u8\n");
        let server = thread::spawn(move || {
            for (path, body) in [
                ("list", directory.into_bytes()),
                (
                    "master.m3u8",
                    b"#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=128000\nmedia.m3u8".to_vec(),
                ),
                (
                    "media.m3u8",
                    b"#EXTM3U\n#EXT-X-TARGETDURATION:3\n#EXTINF:3,\nsegment\n#EXT-X-ENDLIST"
                        .to_vec(),
                ),
                (
                    "segment",
                    std::env::var_os("YARIXAMP_TEST_HLS_SEGMENT")
                        .map(|path| std::fs::read(path).unwrap())
                        .unwrap_or_else(|| {
                            include_bytes!("../../../scripts/fixtures/tone.mp3").repeat(16)
                        }),
                ),
            ] {
                let (mut stream, _) = listener.accept().unwrap();
                let mut request = Vec::new();
                while !request.ends_with(b"\r\n\r\n") {
                    let mut b = [0];
                    stream.read_exact(&mut b).unwrap();
                    request.push(b[0]);
                }
                assert!(request.starts_with(format!("GET /{path} ").as_bytes()));
                write!(
                    stream,
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                )
                .unwrap();
                let _ = stream.write_all(&body);
            }
        });
        let rows = fetch_directory("custom", &format!("{base}/list"), 5).unwrap();
        let info = Arc::new(Mutex::new(Info::default()));
        let audio = connect(&rows[0].url_resolved, Some(Arc::downgrade(&info))).unwrap();
        assert!(audio.take(16000).any(|s| s.abs() > 0.0001));
        server.join().unwrap();
    }

    #[test]
    fn station_headers_and_direct_audio() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/start", listener.local_addr().unwrap());
        let server = thread::spawn(move || {
            for redirect in [true, false] {
                let (mut client, _) = listener.accept().unwrap();
                let mut req = Vec::new();
                while !req.ends_with(b"\r\n\r\n") && req.len() < 8192 {
                    let mut b = [0];
                    client.read_exact(&mut b).unwrap();
                    req.push(b[0]);
                }
                assert!(
                    String::from_utf8_lossy(&req)
                        .to_ascii_lowercase()
                        .contains("icy-metadata: 1")
                );
                if redirect {
                    client
                        .write_all(
                            b"HTTP/1.1 302 Found\r\nLocation: /stream\r\nConnection: close\r\n\r\n",
                        )
                        .unwrap();
                    continue;
                }
                client.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: audio/mpeg\r\nicy-name: Test FM\r\nicy-genre: Rock\r\nicy-br: 128\r\nicy-metaint: 137\r\nConnection: close\r\n\r\n").unwrap();
                let mut body = vec![];
                for chunk in include_bytes!("../../../scripts/fixtures/tone.mp3")
                    .repeat(16)
                    .chunks(137)
                {
                    body.extend_from_slice(chunk);
                    if chunk.len() == 137 {
                        body.push(1);
                        body.extend_from_slice(b"StreamTitle='X';");
                    }
                }
                let _ = client.write_all(&body);
            }
        });
        let mut tuner = Tuner::start(&url);
        let mut audio = loop {
            if let Some(source) = tuner.poll().unwrap() {
                break source;
            }
            thread::sleep(Duration::from_millis(10));
        };
        assert_eq!(audio.sample_rate().get(), 8000);
        assert!(audio.by_ref().take(16000).any(|s| s.abs() > 0.0001));
        assert_eq!(
            tuner.info(),
            Info {
                station: "Test FM".into(),
                title: "X".into(),
                genre: "Rock".into(),
                bitrate: 128
            }
        );
        server.join().unwrap();
    }
}
