use super::{Updates, bounded, request};
use crate::hls::{Init, Key, Part};
use cbc::cipher::{BlockDecryptMut, KeyIvInit, block_padding::Pkcs7};
use std::{io::Cursor, ops::Range, sync::Arc};
use symphonia_core::{codecs::CODEC_TYPE_AAC, errors::Error, io::MediaSourceStream};
use url::Url;

#[derive(Default)]
pub(super) struct Cache {
    key: Option<(Arc<Key>, [u8; 16])>,
    init: Option<(Arc<Init>, Vec<u8>)>,
}

fn fetch(
    url: &Url,
    range: Option<&Range<u64>>,
    limit: u64,
    updates: &Updates,
) -> Result<Vec<u8>, &'static str> {
    if range.is_some_and(|r| r.end - r.start > limit) {
        return Err("oversized HLS range");
    }
    let (_, response) = request(url.clone(), updates, false, range)?;
    if let Some(r) = range {
        let expected = format!("bytes {}-{}", r.start, r.end - 1);
        if response.status() != 206
            || response
                .headers()
                .get("content-range")
                .and_then(|v| v.to_str().ok())
                .and_then(|s| s.split_once('/'))
                .map(|p| p.0)
                != Some(expected.as_str())
        {
            return Err("incorrect HLS range");
        }
    } else if response.status() != 200 {
        return Err("incomplete HLS response");
    }
    let bytes = bounded(response, limit)?;
    if range.is_some_and(|r| r.end - r.start != bytes.len() as u64) {
        return Err("short HLS range");
    }
    Ok(bytes)
}

impl Cache {
    fn decrypt(
        &mut self,
        bytes: &mut Vec<u8>,
        key: Option<&Arc<Key>>,
        seq: usize,
        updates: &Updates,
    ) -> Result<(), &'static str> {
        let Some(key) = key else { return Ok(()) };
        if self
            .key
            .as_ref()
            .is_none_or(|(old, _)| !Arc::ptr_eq(old, key))
        {
            let data = fetch(&key.url, None, 16, updates)?
                .try_into()
                .map_err(|_| "invalid HLS key")?;
            self.key = Some((key.clone(), data));
        }
        let iv = key.iv.unwrap_or((seq as u128).to_be_bytes());
        let len = cbc::Decryptor::<aes::Aes128>::new(
            (&self.key.as_ref().unwrap().1).into(),
            (&iv).into(),
        )
        .decrypt_padded_mut::<Pkcs7>(bytes)
        .map_err(|_| "invalid encrypted HLS segment")?
        .len();
        bytes.truncate(len);
        Ok(())
    }

    pub(super) fn audio(
        &mut self,
        url: &Url,
        part: &Part,
        seq: usize,
        updates: &Updates,
    ) -> Result<Vec<u8>, &'static str> {
        if let Some(init) = &part.init
            && self
                .init
                .as_ref()
                .is_none_or(|(old, _)| !Arc::ptr_eq(old, init))
        {
            let mut data = fetch(&init.url, init.range.as_ref(), 2 << 20, updates)?;
            self.decrypt(&mut data, init.key.as_ref(), seq, updates)?;
            self.init = Some((init.clone(), data));
        }
        let mut data = fetch(url, part.range.as_ref(), 16 << 20, updates)?;
        self.decrypt(&mut data, part.key.as_ref(), seq, updates)?;
        if part.init.is_some() {
            let mut bytes = self.init.as_ref().unwrap().1.clone();
            bytes.extend_from_slice(&data);
            return fragmented(bytes).ok_or("invalid fragmented HLS audio");
        }
        crate::hls::audio(&data)
            .map(|(_, audio)| audio)
            .ok_or("invalid HLS audio")
    }
}

// Keep one continuous ADTS decoder across fragment boundaries.
fn fragmented(bytes: Vec<u8>) -> Option<Vec<u8>> {
    let input = MediaSourceStream::new(Box::new(Cursor::new(bytes)), Default::default());
    let mut reader = symphonia::default::get_probe()
        .format(
            &Default::default(),
            input,
            &Default::default(),
            &Default::default(),
        )
        .ok()?
        .format;
    let track = reader
        .tracks()
        .iter()
        .find(|t| t.codec_params.codec == CODEC_TYPE_AAC)?;
    let id = track.id;
    let config = u16::from_be_bytes(
        track
            .codec_params
            .extra_data
            .as_ref()?
            .get(..2)?
            .try_into()
            .ok()?,
    );
    let object = config >> 11;
    let rate = (config >> 7) & 15;
    let channels = (config >> 3) & 15;
    if !(1..=4).contains(&object) || rate > 12 || !(1..=7).contains(&channels) {
        return None;
    }
    let format = (((object - 1) << 6) | (rate << 2) | (channels >> 2)) as u8;
    let mut out = Vec::new();
    loop {
        let packet = match reader.next_packet() {
            Ok(p) => p,
            Err(Error::IoError(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => break,
            Err(_) => return None,
        };
        if packet.track_id() != id {
            continue;
        }
        let len = packet.data.len() + 7;
        if !(8..8192).contains(&len) || out.len() + len > 16 << 20 {
            return None;
        }
        out.extend_from_slice(&[
            0xff,
            0xf1,
            format,
            ((channels as u8) << 6) | ((len >> 11) as u8),
            (len >> 3) as u8,
            ((len << 5) as u8) | 31,
            0xfc,
        ]);
        out.extend_from_slice(&packet.data);
    }
    (!out.is_empty()).then_some(out)
}

#[test]
fn fragments() {
    let bytes = include_bytes!("../../../../scripts/fixtures/pack.m4s");
    for r in [762..4370, 4370..8268, 8268..bytes.len()] {
        assert!(
            fragmented([&bytes[..762], &bytes[r]].concat())
                .unwrap()
                .len()
                > 900
        );
    }
}

#[test]
fn ranged_mp3_and_encrypted_audio() {
    use cbc::cipher::BlockEncryptMut;
    use std::{
        io::{Read, Write},
        net::TcpListener,
        thread,
    };
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/radio.m3u8", listener.local_addr().unwrap());
    let server = thread::spawn(move || {
        let bytes = include_bytes!("../../../../scripts/fixtures/tone.mp3");
        let key = [42; 16];
        let mut encrypted = bytes.to_vec();
        let len = encrypted.len();
        encrypted.resize(len + 16, 0);
        let block =
            cbc::Encryptor::<aes::Aes128>::new((&key).into(), (&17u128.to_be_bytes()).into())
                .encrypt_padded_mut::<Pkcs7>(&mut encrypted, len)
                .unwrap();
        let list=b"#EXTM3U\n#EXT-X-MEDIA-SEQUENCE:16\n#EXT-X-BYTERANGE:5213@0\npack\n#EXT-X-KEY:METHOD=AES-128,URI=\"key\"\nenc\n#EXT-X-KEY:METHOD=NONE\n#EXT-X-BYTERANGE:5213@0\npack\n#EXT-X-ENDLIST";
        for (path, range, body) in [
            ("radio.m3u8", "", &list[..]),
            ("pack", "0-5212", &bytes[..]),
            ("enc", "", block),
            ("key", "", &key),
            ("pack", "0-5212", &bytes[..]),
        ] {
            let (mut socket, _) = listener.accept().unwrap();
            let mut header = Vec::new();
            while !header.ends_with(b"\r\n\r\n") {
                let mut byte = [0];
                socket.read_exact(&mut byte).unwrap();
                header.push(byte[0]);
            }
            let header = String::from_utf8(header).unwrap().to_ascii_lowercase();
            assert!(header.starts_with(&format!("get /{path} ")));
            if range.is_empty() {
                write!(socket, "HTTP/1.1 200 OK\r\n").unwrap();
            } else {
                assert!(header.contains(&format!("range: bytes={range}\r\n")));
                write!(
                    socket,
                    "HTTP/1.1 206 Partial Content\r\nContent-Range: bytes {range}/{}\r\n",
                    bytes.len()
                )
                .unwrap();
            }
            write!(
                socket,
                "Content-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            )
            .unwrap();
            socket.write_all(body).unwrap();
        }
    });
    let audio = super::connect(&url, None, &mut super::Playback::default()).unwrap();
    use rodio::Source;
    let hz = audio.sample_rate().get() as usize;
    let channels = audio.channels().get() as usize;
    let samples = audio.collect::<Vec<_>>();
    assert!(samples.len() > hz * channels * 14 / 10, "{}", samples.len());
    assert!(samples.iter().any(|s| s.abs() > 0.001));
    server.join().unwrap();
}

#[cfg(not(target_os = "android"))]
#[test]
fn ranged_aac_and_encrypted_audio() {
    if super::aac::optional()
        && matches!(
            super::aac::Aac::new(&include_bytes!("../../../../scripts/fixtures/tone.aac")[..]),
            Err(super::AAC_UNAVAILABLE)
        )
    {
        eprintln!("Skipping encrypted AAC playback without a system decoder.");
        return;
    }
    use cbc::cipher::BlockEncryptMut;
    use std::{
        io::{Read, Write},
        net::TcpListener,
        thread,
    };
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/radio.m3u8", listener.local_addr().unwrap());
    let server = thread::spawn(move || {
        let bytes = include_bytes!("../../../../scripts/fixtures/pack.m4s");
        let key = [42; 16];
        let mut encrypted = bytes[4370..8268].to_vec();
        let len = encrypted.len();
        encrypted.resize(len + 16, 0);
        let block =
            cbc::Encryptor::<aes::Aes128>::new((&key).into(), (&18u128.to_be_bytes()).into())
                .encrypt_padded_mut::<Pkcs7>(&mut encrypted, len)
                .unwrap();
        let list=b"#EXTM3U\n#EXT-X-MEDIA-SEQUENCE:16\n#EXT-X-MAP:URI=\"pack\",BYTERANGE=\"762@0\"\n#EXT-X-BYTERANGE:3608@762\npack\n#EXT-X-BYTERANGE:3898\npack\n#EXT-X-KEY:METHOD=AES-128,URI=\"key\"\nenc\n#EXT-X-KEY:METHOD=NONE\n#EXT-X-BYTERANGE:1450@8268\npack\n#EXT-X-ENDLIST";
        for (path, range, body) in [
            ("radio.m3u8", "", &list[..]),
            ("pack", "0-761", &bytes[..762]),
            ("pack", "762-4369", &bytes[762..4370]),
            ("pack", "4370-8267", &bytes[4370..8268]),
            ("enc", "", block),
            ("key", "", &key),
            ("pack", "8268-9717", &bytes[8268..]),
        ] {
            let (mut socket, _) = listener.accept().unwrap();
            let mut header = Vec::new();
            while !header.ends_with(b"\r\n\r\n") {
                let mut byte = [0];
                socket.read_exact(&mut byte).unwrap();
                header.push(byte[0]);
            }
            let header = String::from_utf8(header).unwrap().to_ascii_lowercase();
            assert!(header.starts_with(&format!("get /{path} ")));
            if range.is_empty() {
                write!(socket, "HTTP/1.1 200 OK\r\n").unwrap();
            } else {
                assert!(header.contains(&format!("range: bytes={range}\r\n")));
                write!(
                    socket,
                    "HTTP/1.1 206 Partial Content\r\nContent-Range: bytes {range}/{}\r\n",
                    bytes.len()
                )
                .unwrap();
            }
            write!(
                socket,
                "Content-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            )
            .unwrap();
            socket.write_all(body).unwrap();
        }
    });
    let audio = super::connect(&url, None, &mut super::Playback::default()).unwrap();
    use rodio::Source;
    let hz = audio.sample_rate().get() as usize;
    let channels = audio.channels().get() as usize;
    let samples = audio.collect::<Vec<_>>();
    assert!(samples.len() > hz * channels * 14 / 10, "{}", samples.len());
    assert!(samples.iter().any(|s| s.abs() > 0.001));
    server.join().unwrap();
}
