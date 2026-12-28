//! Seekable HTTP media. All requests and decoder seeks run on the stream producer.
use super::*;
use std::io::{Seek, SeekFrom};

pub(super) struct Remote {
    pub url: Url,
    pub updates: Updates,
    pub len: u64,
    pub pos: u64,
    pub retries: usize,
    pub etag: Option<ureq::http::HeaderValue>,
    pub interrupted: Arc<AtomicBool>,
    pub reader: Option<Box<dyn Read + Send + Sync>>,
}

impl Seek for Remote {
    fn seek(&mut self, from: SeekFrom) -> io::Result<u64> {
        let pos = match from {
            SeekFrom::Start(n) => Some(n),
            SeekFrom::End(n) => self.len.checked_add_signed(n),
            SeekFrom::Current(n) => self.pos.checked_add_signed(n),
        }
        .ok_or(io::ErrorKind::InvalidInput)?;
        if self.pos != pos {
            self.reader = None;
            self.pos = pos;
        }
        Ok(pos)
    }
}

impl Read for Remote {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.read_audio(buf)
            .inspect_err(|_| self.interrupted.store(true, Ordering::Release))
    }
}
impl Remote {
    fn read_audio(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        check(&self.updates)?;
        if self.pos >= self.len || buf.is_empty() {
            return Ok(0);
        }
        loop {
            if self.reader.is_none() {
                let range = self.pos..self.len;
                let (_, response) =
                    match request(self.url.clone(), &self.updates, false, Some(&range)) {
                        Err(TRANSIENT) if backoff(&self.updates, self.retries) => {
                            self.retries += 1;
                            continue;
                        }
                        result => result.map_err(io::Error::other)?,
                    };
                if let (Some(original), Some(current)) =
                    (&self.etag, response.headers().get("etag"))
                    && current != original
                {
                    return Err(io::Error::other("Podcast changed during playback"));
                }
                let expected = format!("bytes {}-{}/{}", self.pos, self.len - 1, self.len);
                if response.headers().contains_key("content-encoding")
                    || response.headers().contains_key("icy-metaint")
                {
                    return Err(io::Error::other("Unexpected podcast encoding"));
                }
                let full = response.status() == 200
                    && response
                        .headers()
                        .get("content-length")
                        .and_then(|v| v.to_str().ok())
                        .and_then(|s| s.parse::<u64>().ok())
                        == Some(self.len);
                if !full
                    && (response.status() != 206
                        || response
                            .headers()
                            .get("content-range")
                            .and_then(|v| v.to_str().ok())
                            != Some(&expected))
                {
                    return Err(io::Error::other("Incorrect podcast byte range"));
                }
                let mut reader = response.into_body().into_reader();
                if full {
                    let mut remaining = self.pos;
                    let mut buffer = [0; 16384];
                    while remaining > 0 {
                        check(&self.updates)?;
                        let n = remaining.min(buffer.len() as u64) as usize;
                        reader.read_exact(&mut buffer[..n])?;
                        remaining -= n as u64;
                    }
                }
                self.reader = Some(Box::new(reader));
            }
            let limit = (self.len - self.pos).min(buf.len() as u64) as usize;
            match self.reader.as_mut().unwrap().read(&mut buf[..limit]) {
                Ok(n) if n > 0 => {
                    self.pos += n as u64;
                    return Ok(n);
                }
                result => {
                    self.reader = None;
                    if !backoff(&self.updates, self.retries) {
                        return Err(result
                            .err()
                            .unwrap_or_else(|| io::ErrorKind::UnexpectedEof.into()));
                    }
                    self.retries += 1;
                }
            }
        }
    }
}

pub(super) fn mp3_kbps([a, b, c]: [u8; 3]) -> u32 {
    if a != 255 || b & 0xe6 != 0xe2 || b & 0x18 == 8 || c & 12 == 12 {
        return 0;
    }
    let table = if b & 0x18 == 0x18 {
        [
            0, 32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320, 0,
        ]
    } else {
        [
            0, 8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160, 0,
        ]
    };
    table[(c >> 4) as usize]
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{io::Write, net::TcpListener};

    #[test]
    fn interrupted_body_resumes_at_exact_byte_and_rejects_changed_episode() {
        for changed in [false, true] {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let url = Url::parse(&format!(
                "http://{}/episode",
                listener.local_addr().unwrap()
            ))
            .unwrap();
            let server = thread::spawn(move || {
                let (mut peer, _) = listener.accept().unwrap();
                let mut buf = [0; 4096];
                let n = peer.read(&mut buf).unwrap();
                assert!(
                    String::from_utf8_lossy(&buf[..n])
                        .to_ascii_lowercase()
                        .contains("range: bytes=3-5")
                );
                let tag = if changed { "new" } else { "orig" };
                write!(peer,"HTTP/1.1 206 Partial Content\r\nETag: \"{tag}\"\r\nContent-Length: 3\r\nContent-Range: bytes 3-5/6\r\nConnection: close\r\n\r\ndef").unwrap();
            });
            let info = Arc::new(Mutex::new(Info::default()));
            let mut remote = Remote {
                url,
                updates: Some(Arc::downgrade(&info)),
                len: 6,
                pos: 0,
                retries: 0,
                etag: Some("\"orig\"".parse().unwrap()),
                interrupted: Default::default(),
                reader: Some(Box::new(io::Cursor::new(b"abc"))),
            };
            let mut data = Vec::new();
            assert_eq!(remote.read_to_end(&mut data).is_err(), changed);
            assert_eq!(remote.interrupted.load(Ordering::Acquire), changed);
            assert_eq!(data, if changed { &b"abc"[..] } else { &b"abcdef"[..] });
            server.join().unwrap();
        }
    }

    #[test]
    fn http_episode_seeks_and_checks_content_range() {
        for (ranges, bad) in [(true, false), (false, false), (true, true)] {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let url = format!("http://{}/test.wav", listener.local_addr().unwrap());
            let worker = thread::spawn(move || {
                let mut bytes = b"RIFF".to_vec();
                bytes.extend(320036u32.to_le_bytes());
                bytes.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0");
                bytes.extend(8000u32.to_le_bytes());
                bytes.extend(16000u32.to_le_bytes());
                bytes.extend(b"\x02\0\x10\0data");
                bytes.extend(320000u32.to_le_bytes());
                bytes.resize(160044, 0);
                bytes.resize(320044, 64);
                for part in 0..=usize::from(ranges) {
                    let (mut peer, _) = listener.accept().unwrap();
                    let mut request = Vec::new();
                    while !request.ends_with(b"\r\n\r\n") {
                        let mut b = [0];
                        peer.read_exact(&mut b).unwrap();
                        request.push(b[0]);
                    }
                    let request = String::from_utf8(request).unwrap().to_lowercase();
                    let start = if part == 0 {
                        write!(
                            peer,
                            "HTTP/1.1 200 OK\r\nAccept-Ranges: {}\r\n",
                            if ranges { "bytes" } else { "none" }
                        )
                        .unwrap();
                        0
                    } else {
                        let start: usize = request
                            .split_once("range: bytes=")
                            .unwrap()
                            .1
                            .split('-')
                            .next()
                            .unwrap()
                            .parse()
                            .unwrap();
                        assert!(start >= 160044);
                        write!(peer,"HTTP/1.1 206 Partial Content\r\nContent-Range: bytes {}-320043/320044\r\n",start+usize::from(bad)).unwrap();
                        start
                    };
                    write!(peer,"Content-Type: audio/wav\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",bytes.len()-start).unwrap();
                    let _ = peer.write_all(&bytes[start..]);
                }
            });
            let mut tuner = Tuner::desktop(&url, 15.);
            let mut audio = loop {
                match tuner.poll() {
                    Ok(None) => thread::sleep(Duration::from_millis(5)),
                    result => break result,
                }
            };
            if bad {
                assert!(audio.is_err());
            } else {
                assert_eq!(tuner.info().bitrate, 128);
                let t = tuner.timeline().unwrap();
                assert_eq!((t.position, t.duration, t.live), (15., 20., false));
                assert!(audio.as_mut().unwrap().as_mut().unwrap().next().unwrap() > 0.4);
            }
            worker.join().unwrap();
        }
    }

    #[test]
    fn mp3_frame_bitrate() {
        assert_eq!(mp3_kbps([255, 251, 144]), 128);
        assert_eq!(mp3_kbps([255, 243, 128]), 64);
        assert_eq!(mp3_kbps([255, 241, 128]), 0);
    }
}

#[test]
fn mp3_episode_reads_title_and_length_without_icy() {
    use std::{io::Write, net::TcpListener};
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/play?key=private", listener.local_addr().unwrap());
    let server = thread::spawn(move || {
        let (mut peer, _) = listener.accept().unwrap();
        let mut request = [0; 4096];
        let _ = peer.read(&mut request).unwrap();
        let bytes = include_bytes!("../../../../scripts/fixtures/tone.mp3");
        write!(peer,"HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",bytes.len()).unwrap();
        peer.write_all(bytes).unwrap();
    });
    let info = Arc::new(Mutex::new(Info::default()));
    let mut playback = Playback {
        desktop: true,
        ..Default::default()
    };
    let audio = connect(&url, Some(Arc::downgrade(&info)), &mut playback).unwrap();
    assert!(audio.take(16000).any(|s| s.abs() > 0.0001));
    let info = info.lock().unwrap();
    assert_eq!(info.station, "MacAmp - Test Tone");
    assert!((0.9..1.2).contains(&playback.duration));
    assert!(info.bitrate > 0);
    server.join().unwrap();
}
