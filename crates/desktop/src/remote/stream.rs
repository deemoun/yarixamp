//! Seekable HTTP input and a bounded PCM producer. No requests on the render thread.
use super::*;
use rodio::{ChannelCount, SampleRate, Source};
use std::{
    io::{self, Read, Seek, SeekFrom, Write},
    sync::mpsc,
};

const CHUNK: u64 = 512 * 1024;
const FALLBACK: u64 = 512 * 1024 * 1024;
struct Reader {
    media: Arc<Media>,
    url: Url,
    stop: Arc<AtomicBool>,
    start: u64,
    pos: u64,
    len: u64,
    bytes: Vec<u8>,
}
fn request(media: &Media, url: &Url, start: u64) -> Result<Response> {
    media.connection.check()?;
    media
        .connection
        .agent
        .get(url.as_str())
        .header("Accept-Encoding", "identity")
        .header("Range", format!("bytes={start}-{}", start + CHUNK - 1))
        .call()
        .map_err(|_| "Server audio request failed")
}
fn part(mut response: Response, start: u64) -> Result<(Vec<u8>, u64)> {
    let invalid = "Invalid byte range";
    if response.status() != 206 {
        return Err(invalid);
    }
    let (range, len) = response
        .headers()
        .get("Content-Range")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.strip_prefix("bytes "))
        .and_then(|s| s.split_once('/'))
        .ok_or(invalid)?;
    let (a, b) = range.split_once('-').ok_or(invalid)?;
    let number = |s: &str| s.parse::<u64>().map_err(|_| invalid);
    let (a, b, len) = (number(a)?, number(b)?, number(len)?);
    if start != a || b < a || b >= len || b - a >= CHUNK || len > i64::MAX as u64 {
        return Err(invalid);
    }
    let data = response
        .body_mut()
        .with_config()
        .limit(CHUNK + 1)
        .read_to_vec()
        .map_err(|_| invalid)?;
    if data.len() as u64 != b - a + 1 {
        return Err(invalid);
    }
    Ok((data, len))
}
impl Read for Reader {
    fn read(&mut self, dst: &mut [u8]) -> io::Result<usize> {
        if self.stop.load(Ordering::Relaxed) || !self.media.connected() {
            return Err(io::Error::other("Disconnected"));
        }
        if dst.is_empty() || self.pos >= self.len {
            return Ok(0);
        }
        if !(self.start..self.start + self.bytes.len() as u64).contains(&self.pos) {
            let (data, len) = request(&self.media, &self.url, self.pos)
                .and_then(|r| part(r, self.pos))
                .map_err(io::Error::other)?;
            if len != self.len {
                return Err(io::Error::other("Resource changed"));
            }
            self.start = self.pos;
            self.bytes = data;
        }
        let n = (&self.bytes[(self.pos - self.start) as usize..]).read(dst)?;
        self.pos += n as u64;
        Ok(n)
    }
}
impl Seek for Reader {
    fn seek(&mut self, offset: SeekFrom) -> io::Result<u64> {
        self.pos = match offset {
            SeekFrom::Start(n) => Some(n),
            SeekFrom::Current(n) => self.pos.checked_add_signed(n),
            SeekFrom::End(n) => self.len.checked_add_signed(n),
        }
        .ok_or(io::ErrorKind::InvalidInput)?;
        Ok(self.pos)
    }
}
fn decode(media: Arc<Media>, stop: Arc<AtomicBool>) -> Result<Box<dyn Source + Send>> {
    let url = media.audio()?;
    let mut response = request(&media, &url, 0)?;
    let bad = "Unsupported or incomplete server audio";
    match response.status().as_u16() {
        206 => {
            let (bytes, len) = part(response, 0)?;
            let reader = Reader {
                url,
                media,
                stop,
                start: 0,
                pos: 0,
                len,
                bytes,
            };
            let decoder = rodio::Decoder::builder()
                .with_data(reader)
                .with_byte_len(len)
                .with_seekable(true)
                .build()
                .map_err(|_| bad)?;
            Ok(Box::new(decoder))
        }
        200 => {
            let mut file = tempfile::tempfile().map_err(|_| "Cannot buffer audio")?;
            let mut reader = response.body_mut().with_config().limit(FALLBACK).reader();
            let mut buf = [0; 65536];
            loop {
                media.connection.check()?;
                if stop.load(Ordering::Relaxed) {
                    return Err("Canceled");
                }
                let n = reader
                    .read(&mut buf)
                    .map_err(|_| "Incomplete audio or file exceeds 512 MiB")?;
                if n == 0 {
                    break;
                }
                file.write_all(&buf[..n])
                    .map_err(|_| "Cannot buffer audio")?;
            }
            file.rewind().map_err(|_| bad)?;
            Ok(Box::new(rodio::Decoder::try_from(file).map_err(|_| bad)?))
        }
        _ => Err("Server redirected or rejected playback"),
    }
}

struct Block {
    generation: u64,
    samples: Vec<f32>,
}
#[derive(Default)]
pub struct Buffer {
    waiting: AtomicBool,
}
impl Buffer {
    pub fn stalled(&self) -> bool {
        self.waiting.load(Ordering::Acquire)
    }
}
pub struct Stream {
    pub buffering: Arc<Buffer>,
    channels: ChannelCount,
    rate: SampleRate,
    duration: Option<Duration>,
    blocks: mpsc::Receiver<Block>,
    seek: mpsc::Sender<(u64, Duration)>,
    generation: u64,
    samples: std::vec::IntoIter<f32>,
    stop: Arc<AtomicBool>,
}
impl Drop for Stream {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed)
    }
}
impl Iterator for Stream {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        loop {
            if let Some(x) = self.samples.next() {
                return Some(x);
            }
            // Mark before checking the channel so the producer cannot miss an underrun.
            self.buffering.waiting.store(true, Ordering::Release);
            match self.blocks.try_recv() {
                Ok(b) if b.generation == self.generation => {
                    self.buffering.waiting.store(false, Ordering::Release);
                    if b.samples.is_empty() {
                        return None;
                    }
                    self.samples = b.samples.into_iter()
                }
                Ok(_) => (),
                Err(mpsc::TryRecvError::Empty) => return Some(0.),
                Err(_) => {
                    self.buffering.waiting.store(false, Ordering::Release);
                    return None;
                }
            }
        }
    }
}
impl Source for Stream {
    fn channels(&self) -> ChannelCount {
        self.channels
    }
    fn sample_rate(&self) -> SampleRate {
        self.rate
    }
    fn total_duration(&self) -> Option<Duration> {
        self.duration
    }
    fn current_span_len(&self) -> Option<usize> {
        None
    }
    fn try_seek(&mut self, pos: Duration) -> std::result::Result<(), rodio::source::SeekError> {
        self.generation += 1;
        self.samples = Default::default();
        self.seek
            .send((self.generation, pos))
            .map_err(|_| rodio::source::SeekError::NotSupported {
                underlying_source: "media server",
            })
    }
}
pub struct Pending {
    ready: mpsc::Receiver<Result<Stream>>,
    stop: Arc<AtomicBool>,
}
impl Drop for Pending {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed)
    }
}
impl Pending {
    pub fn start(media: Arc<Media>, seconds: f64) -> Self {
        let (tx, ready) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let flag = stop.clone();
        thread::spawn(move || {
            let mut source = match decode(media.clone(), flag.clone()) {
                Ok(s) => s,
                Err(e) => {
                    let _ = tx.send(Err(e));
                    return;
                }
            };
            let (send, blocks) = mpsc::sync_channel(32);
            let (seek, commands) = mpsc::channel();
            let channels = source.channels();
            let buffering = Arc::new(Buffer::default());
            let mut stream = Some(Stream {
                buffering: buffering.clone(),
                channels,
                rate: source.sample_rate(),
                duration: source
                    .total_duration()
                    .or_else(|| (seconds > 0.).then(|| Duration::from_secs_f64(seconds))),
                blocks,
                seek,
                generation: 0,
                samples: Default::default(),
                stop: flag.clone(),
            });
            let mut generation = 0;
            let count = 2048 * usize::from(channels.get());
            while media.connected() && !flag.load(Ordering::Relaxed) {
                if let Some((g, pos)) = commands.try_iter().last() {
                    generation = g;
                    if source.try_seek(pos).is_err() {
                        break;
                    }
                }
                let samples: Vec<_> = source.by_ref().take(count).collect();
                let end = samples.is_empty();
                if end && stream.is_some() {
                    let _ = tx.send(Err("Empty audio"));
                    return;
                }
                if send
                    .send(Block {
                        generation,
                        samples,
                    })
                    .is_err()
                {
                    break;
                }
                buffering.waiting.store(false, Ordering::Release);
                if let Some(s) = stream.take()
                    && tx.send(Ok(s)).is_err()
                {
                    break;
                }
                if end {
                    let Ok((g, pos)) = commands.recv() else { break };
                    generation = g;
                    if source.try_seek(pos).is_err() {
                        break;
                    }
                }
            }
            drop(send);
            buffering.waiting.store(false, Ordering::Release);
        });
        Self { ready, stop }
    }
    pub fn poll(&mut self) -> Result<Option<Stream>> {
        match self.ready.try_recv() {
            Ok(Ok(stream)) => {
                self.stop = Arc::new(AtomicBool::new(false));
                Ok(Some(stream))
            }
            Ok(Err(e)) => Err(e),
            Err(mpsc::TryRecvError::Empty) => Ok(None),
            Err(_) => Err("Server disconnected"),
        }
    }
}
