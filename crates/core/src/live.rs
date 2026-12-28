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
            if let Some(info) = self.updates.as_ref().and_then(Weak::upgrade)
                && let Some(title) = crate::tags::icy_title(data)
            {
                info.lock().unwrap().title = title;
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

const TRANSIENT: &str = "Temporary network failure";
const RETRIES: usize = 3;

fn network_error(error: ureq::Error) -> &'static str {
    match error {
        ureq::Error::Io(_)
        | ureq::Error::Timeout(_)
        | ureq::Error::ConnectionFailed
        | ureq::Error::HostNotFound
        | ureq::Error::StatusCode(408 | 500 | 502 | 503 | 504) => TRANSIENT,
        ureq::Error::StatusCode(401 | 403) => "Stream access denied",
        ureq::Error::StatusCode(404 | 410) => "Stream not found",
        ureq::Error::BodyExceedsLimit(_) => "Oversized radio response",
        _ => "Could not open HTTP audio stream",
    }
}

fn backoff(updates: &Updates, attempt: usize) -> bool {
    if attempt >= RETRIES || updates.is_none() {
        return false;
    }
    for _ in 0..(10 << attempt) {
        if check(updates).is_err() {
            return false;
        }
        thread::sleep(Duration::from_millis(50));
    }
    check(updates).is_ok()
}

fn retry<T>(
    updates: &Updates,
    mut op: impl FnMut() -> Result<T, &'static str>,
) -> Result<T, &'static str> {
    let mut attempt = 0;
    loop {
        match op() {
            Err(TRANSIENT) if backoff(updates, attempt) => attempt += 1,
            result => return result,
        }
    }
}

type Response = ureq::http::Response<ureq::Body>;
fn request(
    mut url: Url,
    updates: &Updates,
    icy: bool,
    range: Option<&std::ops::Range<u64>>,
) -> Result<(Url, Response), &'static str> {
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
        let mut req = agent
            .get(url.as_str())
            .header(
                "User-Agent",
                concat!("YarixAmp/", env!("CARGO_PKG_VERSION")),
            )
            .header("Icy-MetaData", if icy { "1" } else { "0" });
        if let Some(r) = range {
            req = req
                .header("Range", format!("bytes={}-{}", r.start, r.end - 1))
                .header("Accept-Encoding", "identity");
        }
        let response = req.call().map_err(network_error)?;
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
        .map_err(network_error)
}

pub fn fetch_directory(
    provider: &str,
    custom: &str,
    limit: usize,
) -> Result<Vec<crate::directory::Station>, &'static str> {
    for source in crate::directory::urls(provider, custom, limit) {
        if let Ok((url, response)) = request(source, &None, false, None)
            && response.status() == 200
            && let Ok(data) = bounded(response, 32 << 20)
            && let Some(rows) = crate::directory::parse(provider, &url, &data, limit)
        {
            return Ok(rows);
        }
    }
    Err("Could not load stations. Previous list kept.")
}

mod aac;
pub const AAC_UNAVAILABLE: &str = aac::UNAVAILABLE;
mod episode;
pub mod podcast;
mod segments;
struct Segments {
    cache: segments::Cache,
    url: Url,
    list: crate::hls::Playlist,
    next: usize,
    buffer: io::Cursor<Vec<u8>>,
    updates: Updates,
    desktop: bool,
    interrupted: Arc<AtomicBool>,
}
impl Read for Segments {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.read_part(buf)
            .inspect_err(|_| self.interrupted.store(true, Ordering::Release))
    }
}
impl Segments {
    fn read_part(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let recovery = if self.desktop { &self.updates } else { &None };
        let mut unchanged = 0;
        loop {
            check(&self.updates)?;
            let n = self.buffer.read(buf)?;
            if n != 0 || buf.is_empty() {
                return Ok(n);
            }
            let index = self.next.saturating_sub(self.list.media_sequence);
            if let Some(segment) = self.list.segments.get(index) {
                let audio = retry(recovery, || {
                    self.cache.audio(
                        segment,
                        &self.list.parts[index],
                        self.list.media_sequence + index,
                        &self.updates,
                    )
                })
                .map_err(io::Error::other)?;
                self.buffer = io::Cursor::new(audio);
                self.next = self.list.media_sequence + index + 1;
            } else {
                if self.list.is_ended {
                    return Ok(0);
                }
                if self.desktop && unchanged >= 6 {
                    return Err(io::Error::new(
                        io::ErrorKind::TimedOut,
                        "HLS playlist stopped advancing",
                    ));
                }
                unchanged += 1;
                for _ in 0..(self.list.target_duration * 5.).max(10.) as usize {
                    check(&self.updates)?;
                    thread::sleep(Duration::from_millis(100));
                }
                let (url, bytes) = retry(recovery, || {
                    let (url, response) = request(self.url.clone(), &self.updates, false, None)?;
                    Ok((url, bounded(response, 1 << 20)?))
                })
                .map_err(io::Error::other)?;
                self.list = std::str::from_utf8(&bytes)
                    .ok()
                    .filter(|s| s.contains("#EXT-X-"))
                    .and_then(|s| crate::hls::parse(s, &url, Some(self.next)))
                    .ok_or_else(|| io::Error::other("invalid HLS reload"))?;
            }
        }
    }
}

fn icy(response: Response, updates: Updates) -> Result<Icy<impl Read + Send + Sync>, &'static str> {
    if let Some(info) = updates.as_ref().and_then(Weak::upgrade) {
        let header = |key: &str| {
            response
                .headers()
                .get(key)
                .map(|v| crate::tags::radio_text(v.as_bytes()))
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
    Ok(Icy {
        reader: response.into_body().into_reader(),
        interval,
        left: interval,
        updates,
    })
}

/// A recording is one direct encoded stream. Never save a playlist as audio.
pub fn recording(
    raw: &str,
    owner: Weak<Mutex<Info>>,
) -> Result<(impl Read, &'static str, bool), &'static str> {
    let updates = Some(owner);
    let (url, response) = request(address(raw)?, &updates, true, None)?;
    let mime = response
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default()
        .to_ascii_lowercase();
    let path = url.path().to_ascii_lowercase();
    let extension = path.rsplit('.').next().unwrap_or_default();
    if ["mpegurl", "scpls", "x-mpequrl", "text/", "json", "html"]
        .iter()
        .any(|s| mime.contains(s))
        || matches!(extension, "m3u" | "m3u8" | "pls")
    {
        return Err("Playlist recording is unsupported");
    }
    let kind = match mime.split(';').next().unwrap_or_default().trim() {
        "audio/aac" | "audio/aacp" | "audio/x-aac" => "aac",
        "audio/ogg" | "application/ogg" => "ogg",
        "audio/opus" => "opus",
        "audio/flac" => "flac",
        "audio/mp3" | "audio/mpeg" => "mp3",
        _ => match extension {
            "aac" => "aac",
            "ogg" => "ogg",
            "opus" => "opus",
            "flac" => "flac",
            _ => "mp3",
        },
    };
    let stream = icy(response, updates)?;
    let metadata = stream.interval > 0;
    Ok((stream, kind, metadata))
}

#[derive(Default)]
struct Playback {
    desktop: bool,
    direct_live: bool,
    interrupted: Arc<AtomicBool>,
    offset: f64,
    duration: f64,
}

fn connect(
    raw: &str,
    updates: Updates,
    playback: &mut Playback,
) -> Result<Box<dyn Source>, &'static str> {
    playback.direct_live = false;
    let mut target = address(raw)?;
    let mut skip = 0.;
    let mut file = None;
    let mut depth = 0;
    let reader: Box<dyn Read + Send + Sync> = loop {
        if depth > 4 {
            return Err("too many nested playlists");
        }
        let (url, response) = request(target, &updates, updates.is_some(), None)?;
        let mime = response
            .headers()
            .get("content-type")
            .and_then(|v| v.to_str().ok())
            .unwrap_or_default()
            .to_lowercase();
        let path = url.path().to_lowercase();
        if mime.contains("mpegurl")
            || mime.contains("scpls")
            || [".m3u8", ".m3u", ".pls"]
                .iter()
                .any(|ext| path.ends_with(ext))
        {
            let bytes = bounded(response, 1 << 20)?;
            let text = String::from_utf8_lossy(&bytes);
            if text.contains("#EXT-X-") {
                let list = crate::hls::parse(&text, &url, None).ok_or("invalid HLS playlist")?;
                if let Some(variant) = list.preferred_variant {
                    target = variant;
                } else {
                    if list.segments.is_empty() {
                        return Err("no HLS audio segments");
                    }
                    let mut index = list.start_index;
                    if playback.desktop && list.is_ended && list.durations.iter().all(|d| *d > 0.) {
                        playback.duration = list.durations.iter().sum();
                        playback.offset = playback.offset.min((playback.duration - 0.1).max(0.));
                        skip = playback.offset;
                        while index + 1 < list.segments.len() && skip >= list.durations[index] {
                            skip -= list.durations[index];
                            index += 1;
                        }
                    }
                    let next = list.media_sequence + index;
                    break Box::new(Segments {
                        desktop: playback.desktop,
                        interrupted: playback.interrupted.clone(),
                        url,
                        list,
                        next,
                        cache: Default::default(),
                        buffer: io::Cursor::default(),
                        updates: updates.clone(),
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
        let headers = response.headers();
        let len = headers
            .get("content-length")
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.parse::<u64>().ok())
            .filter(|n| (1..=1 << 40).contains(n));
        // A finite file (including a chunked episode URL) must not loop at EOF.
        playback.direct_live = playback.desktop
            && response.status() == 200
            && !headers.contains_key("content-length")
            && (headers.keys().any(|k| k.as_str().starts_with("icy-"))
                || (!headers.contains_key("content-disposition")
                    && ![".mp3", ".aac", ".m4a", ".flac", ".wav", ".ogg", ".opus"]
                        .iter()
                        .any(|ext| path.ends_with(ext))));
        if playback.desktop
            && response.status() == 200
            && !headers.contains_key("icy-metaint")
            && !headers.contains_key("content-encoding")
            && let Some(len) = len
        {
            let ranges = !headers
                .get("accept-ranges")
                .is_some_and(|v| v.as_bytes().eq_ignore_ascii_case(b"none"));
            file = Some((url, len, ranges, headers.get("etag").cloned()));
        }
        break Box::new(icy(response, updates.clone())?);
    };
    let mut reader = io::BufReader::new(reader);
    let mut start = [0; 3];
    // ICY headers are often wrong. Identify ADTS after any leading ID3 tag.
    let mut prefix = Vec::new();
    let mut skipped = 0;
    loop {
        reader
            .read_exact(&mut start)
            .map_err(|err| match err.kind() {
                io::ErrorKind::TimedOut
                | io::ErrorKind::ConnectionReset
                | io::ErrorKind::ConnectionAborted => TRANSIENT,
                io::ErrorKind::UnexpectedEof if playback.direct_live => TRANSIENT,
                _ => "Could not read the audio stream",
            })?;
        if &start != b"ID3" {
            break;
        }
        let mut tag = [0; 7];
        reader
            .read_exact(&mut tag)
            .map_err(|_| "Incomplete stream metadata")?;
        let size = tag[3..]
            .iter()
            .fold(0usize, |n, b| (n << 7) | usize::from(b & 127))
            + if tag[2] & 16 != 0 { 10 } else { 0 };
        skipped += size + 10;
        if skipped > 1 << 20 {
            return Err("Stream metadata too large");
        }
        if file.is_some() {
            prefix.extend(start);
            prefix.extend(tag);
            let before = prefix.len();
            prefix.resize(skipped, 0);
            reader
                .read_exact(&mut prefix[before..])
                .map_err(|_| "Incomplete stream metadata")?;
        } else {
            io::copy(&mut reader.by_ref().take(size as u64), &mut io::sink())
                .map_err(|_| "Incomplete stream metadata")?;
        }
    }
    if let Some(info) = updates.as_ref().and_then(Weak::upgrade) {
        let mut info = info.lock().unwrap();
        if info.bitrate == 0 {
            info.bitrate = episode::mp3_kbps(start);
        }
    }
    let adts = start[0] == 255 && start[1] & 0xf6 == 0xf0;
    if !adts && let Some((url, len, ranges, etag)) = file {
        if let Some(info) = updates.as_ref().and_then(Weak::upgrade)
            && let Some(tags) = crate::tags::id3v2(prefix.as_slice())
            && let Some((_, title)) = tags.iter().find(|(k, _)| k == "TIT2")
        {
            let artist = tags.iter().find(|(k, _)| k == "TPE1").map(|v| v.1.as_str());
            let label = artist.map_or_else(|| title.clone(), |a| format!("{a} - {title}"));
            info.lock().unwrap().station = label
                .chars()
                .filter(|c| !c.is_control())
                .take(512)
                .collect();
        }
        prefix.extend(start);
        let reader = io::Cursor::new(prefix).chain(reader);
        let input = episode::Remote {
            url,
            updates: updates.clone(),
            len,
            pos: 0,
            reader: Some(Box::new(reader)),
            retries: 0,
            interrupted: playback.interrupted.clone(),
            etag,
        };
        let mut decoder = Decoder::builder()
            .with_data(input)
            .with_byte_len(len)
            .with_coarse_seek(true)
            .with_gapless(false)
            .build()
            .map_err(|_| "Unsupported podcast audio")?;
        playback.duration = decoder.total_duration().unwrap_or_default().as_secs_f64();
        if playback.duration > 0. {
            playback.offset = playback.offset.min((playback.duration - 0.1).max(0.));
            if let Some(info) = updates.as_ref().and_then(Weak::upgrade) {
                let mut info = info.lock().unwrap();
                info.bitrate = (len.saturating_sub(skipped as u64) as f64 * 0.008
                    / playback.duration)
                    .round() as u32;
            }
            if playback.offset > 0. {
                if ranges {
                    decoder
                        .try_seek(Duration::from_secs_f64(playback.offset))
                        .map_err(|_| "Podcast seek failed")?;
                } else {
                    discard(&mut decoder, playback.offset, &updates)?;
                }
            }
        }
        return Ok(Box::new(decoder));
    }

    let reader = io::Cursor::new(start).chain(reader);
    if adts {
        let mut audio = aac::Aac::new(reader)?;
        if let Some(info) = updates.as_ref().and_then(Weak::upgrade) {
            let mut info = info.lock().unwrap();
            if info.bitrate == 0 {
                info.bitrate = audio.bitrate();
            }
        }
        discard(&mut audio, skip, &updates)?;
        return Ok(Box::new(audio));
    }
    let mut decoder = Decoder::builder()
        .with_data(ReadOnlySource::new(reader))
        .with_seekable(false)
        .with_gapless(false)
        .build()
        .map_err(|_| "Unsupported stream. Open a direct audio or HLS URL.")?;
    discard(&mut decoder, skip, &updates)?;
    Ok(Box::new(decoder))
}

fn discard(decoder: &mut dyn Source, seconds: f64, updates: &Updates) -> Result<(), &'static str> {
    let frames = (seconds * decoder.sample_rate().get() as f64) as usize;
    let count = frames.saturating_mul(decoder.channels().get() as usize);
    for i in 0..count {
        if i % 4096 == 0 {
            check(updates).map_err(|_| "stream canceled")?;
        }
        decoder.next().ok_or("Podcast ended during seek")?;
    }
    Ok(())
}

struct Window {
    pcm: Weak<Radio>,
    playback: Playback,
    reconnecting: bool,
    buffering: Arc<AtomicBool>,
}

struct Live {
    window: Arc<Mutex<Window>>,
    pcm: Arc<Radio>,
    done: Arc<AtomicBool>,
    buffering: Arc<AtomicBool>,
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
            // After starvation, collect enough audio to avoid playing each packet in isolation.
            let refill = !done
                && (count == 0
                    || (self.buffering.load(Ordering::Relaxed)
                        && self.pcm.queued() < u64::from(self.rate.get()) * 3 / 2));
            self.buffering.store(refill, Ordering::Relaxed);
            let n = if refill { 512 } else { count };
            let [l, r] = &mut self.block;
            if refill {
                l.fill(0.);
                r.fill(0.);
            } else {
                self.pcm.pull(&mut l[..n], &mut r[..n]);
            }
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
fn spawn(address: &str, updates: Updates, playback: Playback) -> mpsc::Receiver<Reply> {
    let (tx, rx) = mpsc::sync_channel(1);
    let address = address.to_owned();
    thread::spawn(move || {
        if let Err(error) = produce(&address, &tx, updates, playback) {
            let _ = tx.send(Err(error));
        }
    });
    rx
}

/// The seek bar is relative to the oldest available sample.
pub struct Timeline {
    pub position: f64,
    pub duration: f64,
    pub live: bool,
    pub start: f64,
}

/// Dropping the tuner cancels pending work and further reads on this station.
pub struct Tuner {
    window: Option<Arc<Mutex<Window>>>,
    info: Arc<Mutex<Info>>,
    pending: Option<mpsc::Receiver<Reply>>,
    started: Instant,
}
impl Tuner {
    pub fn start(url: &str) -> Self {
        Self::open(url, Playback::default())
    }
    pub fn desktop(url: &str, offset: f64) -> Self {
        Self::open(
            url,
            Playback {
                desktop: true,
                offset: offset.max(0.),
                ..Default::default()
            },
        )
    }
    fn open(url: &str, playback: Playback) -> Self {
        let info = Arc::new(Mutex::new(Info::default()));
        let pending = Some(spawn(url, Some(Arc::downgrade(&info)), playback));
        Self {
            info,
            pending,
            window: None,
            started: Instant::now(),
        }
    }
    pub fn timeline(&self) -> Option<Timeline> {
        let window = self.window.as_ref()?.lock().unwrap();
        let pcm = window.pcm.upgrade()?;
        let (pos, len) = pcm.window();
        let p = &window.playback;
        let elapsed = pcm.elapsed();
        Some(if p.duration > 0. {
            Timeline {
                position: (p.offset + elapsed).min(p.duration),
                duration: p.duration,
                live: false,
                start: 0.,
            }
        } else {
            Timeline {
                position: pos,
                duration: len,
                live: true,
                start: (elapsed - pos).max(0.),
            }
        })
    }
    pub fn timeshift(&self, fraction: f64) {
        if let Some(window) = &self.window {
            let w = window.lock().unwrap();
            if w.playback.duration == 0.
                && let Some(pcm) = w.pcm.upgrade()
            {
                pcm.rewind_to(fraction);
            }
        }
    }
    pub fn interrupted(&self) -> bool {
        self.window.as_ref().is_some_and(|w| {
            w.lock()
                .unwrap()
                .playback
                .interrupted
                .load(Ordering::Acquire)
        })
    }
    pub fn waiting_status(&self) -> Option<&'static str> {
        let w = self.window.as_ref()?.lock().unwrap();
        if w.reconnecting {
            Some("Reconnecting...")
        } else if w.buffering.load(Ordering::Relaxed) {
            Some("Buffering...")
        } else {
            None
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
        self.window = Some(live.window.clone());
        live.pcm.play();
        Ok(Some(Box::new(live)))
    }
}

pub fn open(address: &str) -> Result<Box<dyn Source + Send>, &'static str> {
    let rx = spawn(address, None, Playback::default());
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
    mut playback: Playback,
) -> Result<(), &'static str> {
    let mut decoder = retry(if playback.desktop { &updates } else { &None }, || {
        connect(address, updates.clone(), &mut playback)
    })?;
    let direct_live = playback.direct_live;
    let rate = decoder.sample_rate();
    let channels = decoder.channels();
    if channels.get() > 2 || !(8000..=192000).contains(&rate.get()) {
        return Err("unsupported stream format");
    }
    let sliding = playback.desktop && playback.duration == 0.;
    let capacity = if sliding {
        (rate.get() as usize * 90).min(4 << 20)
    } else {
        rate.get() as usize * 3
    };
    let pcm = Arc::new(Radio::new(rate.get(), capacity));
    let buffering = Arc::new(AtomicBool::new(false));
    let window = Arc::new(Mutex::new(Window {
        buffering: buffering.clone(),
        reconnecting: false,
        pcm: Arc::downgrade(&pcm),
        playback,
    }));
    let done = Arc::new(AtomicBool::new(false));
    let mut waiting = Some(Live {
        window: window.clone(),
        pcm: pcm.clone(),
        done: done.clone(),
        buffering,
        rate,
        block: [[0.; 512]; 2],
        index: 0,
        end: 0,
    });
    let mut left = [0.; 1024];
    let mut right = [0.; 1024];
    let mut attempts = 0;
    let mut frames = 0u64;
    let mut connected_at = Instant::now();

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
        if decoder.channels() != channels || decoder.sample_rate() != rate {
            break;
        }
        if n == 0 {
            if !direct_live || waiting.is_some() {
                break;
            }
            // A server returning a short burst at disk speed must not reset the retry budget.
            if frames >= u64::from(rate.get()) * 30
                && connected_at.elapsed() >= Duration::from_secs(30)
            {
                attempts = 0;
            }
            window.lock().unwrap().reconnecting = true;
            let mut recovered = false;
            while backoff(&updates, attempts) {
                attempts += 1;
                let mut next = Playback {
                    desktop: true,
                    ..Default::default()
                };
                match connect(address, updates.clone(), &mut next) {
                    Ok(source)
                        if next.direct_live
                            && source.sample_rate() == rate
                            && source.channels() == channels =>
                    {
                        decoder = source;
                        recovered = true;
                        connected_at = Instant::now();
                        frames = 0;
                        break;
                    }
                    Err(TRANSIENT) => continue,
                    _ => break,
                }
            }
            window.lock().unwrap().reconnecting = false;
            if !recovered {
                break;
            }
            continue;
        }
        frames += n as u64;
        if sliding {
            // Serialize backward seeks with eviction. The render callback never takes this lock.
            let _guard = window.lock().unwrap();
            pcm.slide(n);
            pcm.push(&left[..n], &right[..n]);
        } else {
            while !pcm.push(&left[..n], &right[..n]) {
                if Arc::strong_count(&pcm) == 1 || check(&updates).is_err() {
                    return Ok(());
                }
                thread::sleep(Duration::from_millis(10));
            }
        }
        if crate::audio::stream::ready(&pcm)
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
    fn underrun_waits_for_preroll_and_drains_short_tail() {
        let pcm = Arc::new(Radio::new(8000, 24000));
        let buffering = Arc::new(AtomicBool::new(false));
        let mut live = Live {
            window: Arc::new(Mutex::new(Window {
                pcm: Arc::downgrade(&pcm),
                playback: Playback::default(),
                reconnecting: false,
                buffering: buffering.clone(),
            })),
            pcm: pcm.clone(),
            done: Arc::new(AtomicBool::new(false)),
            buffering: buffering.clone(),
            rate: 8000.try_into().unwrap(),
            block: [[0.; 512]; 2],
            index: 0,
            end: 0,
        };
        pcm.play();
        assert!(live.by_ref().take(1024).all(|x| x == 0.));
        assert!(buffering.load(Ordering::Relaxed));
        assert!(pcm.push(&[0.5; 2000], &[0.5; 2000]));
        assert!(live.by_ref().take(1024).all(|x| x == 0.));
        assert_eq!(pcm.elapsed(), 0.);
        assert!(pcm.push(&[0.5; 10000], &[0.5; 10000]));
        assert!(live.by_ref().take(24000).all(|x| x == 0.5));
        assert!(!buffering.load(Ordering::Relaxed));
        assert!(live.by_ref().take(1024).all(|x| x == 0.));
        assert!(pcm.push(&[0.25; 50], &[0.25; 50]));
        live.done.store(true, Ordering::Release);
        assert_eq!(live.collect::<Vec<_>>(), vec![0.25; 100]);
    }

    #[test]
    fn reconnect_preserves_timeshift_and_stop_cancels_retry() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/live", listener.local_addr().unwrap());
        let server = thread::spawn(move || {
            for name in ["First", "", "Second"] {
                let (mut peer, _) = listener.accept().unwrap();
                let mut req = [0; 4096];
                let n = peer.read(&mut req).unwrap();
                assert!(req[..n].starts_with(b"GET /live "));
                if name.is_empty() {
                    peer.write_all(b"HTTP/1.1 503 Service Unavailable\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").unwrap();
                } else {
                    write!(peer,"HTTP/1.1 200 OK\r\nContent-Type: audio/mpeg\r\nicy-name: {name}\r\nConnection: close\r\n\r\n").unwrap();
                    peer.write_all(include_bytes!("../../../scripts/fixtures/demo.mp3"))
                        .unwrap();
                }
            }
            listener
        });
        let mut tuner = Tuner::desktop(&url, 0.);
        let deadline = Instant::now() + Duration::from_secs(10);
        let _audio = loop {
            if let Some(source) = tuner.poll().unwrap() {
                break source;
            }
            assert!(Instant::now() < deadline);
            thread::sleep(Duration::from_millis(10));
        };
        let mut saw_retry = false;
        loop {
            if tuner.waiting_status() == Some("Reconnecting...") {
                saw_retry = true;
            }
            if tuner.info().station == "Second" && tuner.timeline().unwrap().duration > 9. {
                break;
            }
            assert!(Instant::now() < deadline, "{:?}", tuner.info());
            thread::sleep(Duration::from_millis(10));
        }
        assert!(saw_retry);
        let listener = server.join().unwrap();
        listener.set_nonblocking(true).unwrap();
        drop(tuner);
        thread::sleep(Duration::from_millis(2100));
        assert_eq!(
            listener.accept().unwrap_err().kind(),
            io::ErrorKind::WouldBlock
        );
    }

    #[test]
    fn chunked_episode_eof_does_not_reconnect() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/episode.mp3", listener.local_addr().unwrap());
        let worker = thread::spawn(move || {
            let (mut peer, _) = listener.accept().unwrap();
            let mut req = [0; 4096];
            let _ = peer.read(&mut req).unwrap();
            let bytes = include_bytes!("../../../scripts/fixtures/demo.mp3");
            write!(peer,"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n{:x}\r\n",bytes.len()).unwrap();
            peer.write_all(bytes).unwrap();
            peer.write_all(b"\r\n0\r\n\r\n").unwrap();
            listener
        });
        let info = Arc::new(Mutex::new(Info::default()));
        let playback = Playback {
            desktop: true,
            ..Default::default()
        };
        let rx = spawn(&url, Some(Arc::downgrade(&info)), playback);
        let source = rx.recv_timeout(Duration::from_secs(5)).unwrap().unwrap();
        assert!(matches!(
            rx.recv_timeout(Duration::from_secs(2)),
            Err(mpsc::RecvTimeoutError::Disconnected)
        ));
        assert!(source.pcm.queued() > 0);
        let listener = worker.join().unwrap();
        listener.set_nonblocking(true).unwrap();
        assert_eq!(
            listener.accept().unwrap_err().kind(),
            io::ErrorKind::WouldBlock
        );
    }

    #[test]
    fn retry_is_bounded_and_skips_permanent_errors() {
        let info = Arc::new(Mutex::new(Info::default()));
        let owner = Some(Arc::downgrade(&info));
        assert!(!backoff(&owner, RETRIES));
        let mut calls = 0;
        let err = network_error(ureq::Error::StatusCode(403));
        assert_eq!(
            retry(&owner, || {
                calls += 1;
                Err::<(), _>(err)
            }),
            Err(err)
        );
        assert_eq!(calls, 1);
        drop(info);
        assert!(!backoff(&owner, 0));
        assert!(!backoff(&None, 0));
    }

    #[test]
    fn recorder_strips_metadata_rejects_playlists_and_stops_on_revocation() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/live", listener.local_addr().unwrap());
        let server = thread::spawn(move || {
            for mime in ["audio/mpeg", "application/vnd.apple.mpegurl"] {
                let (mut peer, _) = listener.accept().unwrap();
                let mut req = vec![];
                while !req.ends_with(b"\r\n\r\n") {
                    let mut byte = [0];
                    peer.read_exact(&mut byte).unwrap();
                    req.push(byte[0]);
                }
                assert!(
                    String::from_utf8(req)
                        .unwrap()
                        .to_lowercase()
                        .contains("icy-metadata: 1")
                );
                write!(peer,"HTTP/1.1 200 OK\r\nContent-Type: {mime}\r\nicy-metaint: 3\r\nConnection: close\r\n\r\nabc\x01StreamTitle='X';def").unwrap();
            }
        });
        let owner = Arc::new(Mutex::new(Info::default()));
        let (mut stream, kind, meta) = recording(&url, Arc::downgrade(&owner)).unwrap();
        assert!(meta && kind == "mp3");
        let mut audio = [0; 6];
        stream.read_exact(&mut audio).unwrap();
        assert_eq!(&audio, b"abcdef");
        assert_eq!(owner.lock().unwrap().title, "X");
        assert!(recording(&url, Arc::downgrade(&owner)).is_err());
        drop(owner);
        assert!(stream.read(&mut audio).is_err());
        server.join().unwrap();
    }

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
            interrupted: Default::default(),
            desktop: true,
            url,
            list,
            next: 5,
            cache: Default::default(),
            buffer: io::Cursor::default(),
            updates: Some(Arc::downgrade(&info)),
        };
        reader.list.target_duration = 1.;
        let server = thread::spawn(move || {
            for (path, body) in [
                ("list", &b"#EXT-X-MEDIA-SEQUENCE:4\nold\nnew"[..]),
                ("new", b"\xff\xfb\x90"),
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
                    b"#EXTM3U\n#EXT-X-TARGETDURATION:3\n#EXTINF:2.5,\nskipped\n#EXTINF:3,\nsegment\n#EXT-X-ENDLIST"
                        .to_vec(),
                ),
                ("segment",Vec::new()),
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
                if body.is_empty(){
                    stream.write_all(b"HTTP/1.1 502 Bad Gateway\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").unwrap();
                    continue;
                }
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
        let mut playback = Playback {
            desktop: true,
            offset: 2.5,
            ..Default::default()
        };
        let audio = connect(
            &rows[0].url_resolved,
            Some(Arc::downgrade(&info)),
            &mut playback,
        )
        .unwrap();
        assert_eq!(playback.duration, 5.5);
        assert!(audio.take(16000).any(|s| s.abs() > 0.0001));
        server.join().unwrap();
    }

    #[test]
    fn malformed_aac_is_not_reported_as_a_missing_codec() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/?key=private", listener.local_addr().unwrap());
        let server = thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            let mut request = vec![];
            while !request.ends_with(b"\r\n\r\n") && request.len() < 8192 {
                let mut b = [0];
                socket.read_exact(&mut b).unwrap();
                request.push(b[0]);
            }
            socket.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: audio/aac\r\nContent-Length: 7\r\n\r\n\xff\xf1\x7c\x40\x19\x5f\xfc").unwrap();
        });
        assert!(matches!(
            open(&url),
            Err("Invalid or incomplete AAC stream.")
        ));
        server.join().unwrap();
    }

    #[test]
    fn station_headers_and_direct_audio() {
        station(include_bytes!("../../../scripts/fixtures/tone.mp3"), false);
    }

    #[test]
    fn aac_radio_with_icy_and_incorrect_mime() {
        station(include_bytes!("../../../scripts/fixtures/tone.aac"), true);
    }

    fn station(bytes: &'static [u8], aac: bool) {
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
                for chunk in bytes.repeat(16).chunks(137) {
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
            match tuner.poll() {
                Ok(Some(source)) => break source,
                Ok(None) => {}
                Err(AAC_UNAVAILABLE) if aac && aac::optional() => {
                    eprintln!("System AAC decoder unavailable. Verified the missing-codec error.");
                    server.join().unwrap();
                    return;
                }
                Err(e) => panic!("{e}"),
            }
            thread::sleep(Duration::from_millis(10));
        };
        if aac {
            assert!(matches!(audio.sample_rate().get(), 44100 | 48000));
        } else {
            assert_eq!(audio.sample_rate().get(), 8000);
        }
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
