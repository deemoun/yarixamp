//! HLS radio playlist decisions and compressed audio extraction shared by both clients.
use serde::Serialize;
use std::{ops::Range, sync::Arc};
use url::Url;

pub struct Key {
    pub url: Url,
    pub iv: Option<[u8; 16]>,
}
pub struct Init {
    pub url: Url,
    pub range: Option<Range<u64>>,
    pub key: Option<Arc<Key>>,
}
pub struct Part {
    pub range: Option<Range<u64>>,
    pub key: Option<Arc<Key>>,
    pub init: Option<Arc<Init>>,
}

fn byte_range(value: &str, previous: Option<u64>) -> Option<Range<u64>> {
    let (len, start) = match value.split_once('@') {
        Some((len, offset)) => (len, offset.parse().ok()?),
        None => (value, previous?),
    };
    let len: u64 = len.parse().ok()?;
    (1..=16 << 20)
        .contains(&len)
        .then_some(start..start.checked_add(len)?)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Playlist {
    pub variants: Vec<Url>,
    pub audio_renditions: Vec<Url>,
    pub preferred_variant: Option<Url>,
    #[serde(skip)]
    pub parts: Vec<Part>,
    #[serde(skip)]
    pub durations: Vec<f64>,
    pub segments: Vec<Url>,
    pub media_sequence: usize,
    pub target_duration: f64,
    pub is_ended: bool,
    pub is_encrypted: bool,
    pub has_init_section: bool,
    pub start_index: usize,
}

fn attr<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    let mut quoted = false;
    line.split(|c| {
        if c == '"' {
            quoted = !quoted;
        }
        c == ',' && !quoted
    })
    .filter_map(|pair| pair.trim().split_once('='))
    .find(|(k, _)| *k == key)
    .map(|(_, v)| v.trim_matches('"'))
}

pub fn parse(text: &str, base: &Url, next: Option<usize>) -> Option<Playlist> {
    if text.len() > 1 << 20 {
        return None;
    }
    let mut p = Playlist {
        variants: vec![],
        audio_renditions: vec![],
        preferred_variant: None,
        durations: vec![],
        segments: vec![],
        parts: vec![],
        media_sequence: 0,
        target_duration: 6.,
        is_ended: false,
        is_encrypted: false,
        has_init_section: false,
        start_index: 0,
    };
    let mut key: Option<Arc<Key>> = None;
    let mut init = None;
    let mut range = None;
    let mut pending = None;
    let mut best = None;
    let mut duration = None;
    let resolve = |s: &str| {
        if s.trim().is_empty() {
            return None;
        }
        let url = base.join(s).ok()?;
        (crate::directory::web(&url) && !(base.scheme() == "https" && url.scheme() == "http"))
            .then_some(url)
    };
    for line in text
        .trim_start_matches('\u{feff}')
        .lines()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        if p.segments.len() + p.variants.len() + p.audio_renditions.len() > 4096 {
            return None;
        }
        let (tag, args) = line.split_once(':').unwrap_or((line, ""));
        match tag {
            "#EXT-X-MEDIA" if attr(args, "TYPE") == Some("AUDIO") => {
                if let Some(url) = attr(args, "URI").and_then(resolve) {
                    p.audio_renditions.push(url);
                }
            }
            "#EXT-X-STREAM-INF" => {
                let rate = attr(args, "BANDWIDTH")
                    .and_then(|s| s.parse::<u64>().ok())
                    .unwrap_or(0);
                let codec = attr(args, "CODECS").unwrap_or("").to_ascii_lowercase();
                let audio = !codec.is_empty()
                    && !["avc", "hvc", "hev", "vp0", "av01"]
                        .iter()
                        .any(|s| codec.contains(s));
                pending = Some((audio, if audio { rate } else { u64::MAX - rate }));
            }
            "#EXT-X-MEDIA-SEQUENCE" => {
                p.media_sequence = args
                    .parse::<usize>()
                    .unwrap_or(0)
                    .min(isize::MAX as usize / 2)
            }
            "#EXT-X-TARGETDURATION" => {
                if let Ok(t) = args.parse::<f64>()
                    && t.is_finite()
                {
                    p.target_duration = t.clamp(0., 3600.);
                }
            }
            "#EXTINF" => {
                duration = args
                    .split(',')
                    .next()?
                    .trim()
                    .parse::<f64>()
                    .ok()
                    .filter(|d| *d > 0. && *d <= 86400.)
            }
            "#EXT-X-ENDLIST" => p.is_ended = true,
            "#EXT-X-KEY" => match attr(args, "METHOD")? {
                "NONE" => key = None,
                "AES-128" if attr(args, "KEYFORMAT").unwrap_or("identity") == "identity" => {
                    let iv = match attr(args, "IV") {
                        Some(hex) => {
                            let digits =
                                hex.strip_prefix("0x").or_else(|| hex.strip_prefix("0X"))?;
                            if digits.len() > 32 || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
                                return None;
                            }
                            Some(u128::from_str_radix(digits, 16).ok()?.to_be_bytes())
                        }
                        None => None,
                    };
                    key = Some(Arc::new(Key {
                        url: resolve(attr(args, "URI")?)?,
                        iv,
                    }));
                    p.is_encrypted = true;
                }
                _ => return None,
            },
            "#EXT-X-MAP" => {
                if key.as_ref().is_some_and(|k| k.iv.is_none()) {
                    return None;
                }
                let range = match attr(args, "BYTERANGE") {
                    Some(r) => Some(byte_range(r, None)?),
                    None => None,
                };
                init = Some(Arc::new(Init {
                    url: resolve(attr(args, "URI")?)?,
                    range,
                    key: key.clone(),
                }));
                p.has_init_section = true;
            }
            "#EXT-X-BYTERANGE" => {
                if range.replace(args).is_some() {
                    return None;
                }
                p.has_init_section = true;
            }
            _ if !line.starts_with('#') => {
                let variant = pending.take();
                let Some(url) = resolve(line) else {
                    if key.is_some() || range.is_some() {
                        return None;
                    }
                    continue;
                };
                if let Some(rank) = variant {
                    if best.is_none_or(|old| rank > old) {
                        best = Some(rank);
                        p.preferred_variant = Some(url.clone());
                    }
                    p.variants.push(url);
                } else {
                    let range = match range.take() {
                        Some(value) => {
                            let previous = p
                                .parts
                                .last()
                                .and_then(|part| part.range.as_ref())
                                .filter(|_| p.segments.last() == Some(&url))
                                .map(|r| r.end);
                            Some(byte_range(value, previous)?)
                        }
                        None => None,
                    };
                    p.parts.push(Part {
                        range,
                        key: key.clone(),
                        init: init.clone(),
                    });
                    p.durations.push(duration.take().unwrap_or_default());
                    p.segments.push(url);
                }
            }
            _ => {}
        }
    }
    if let Some(first) = p.audio_renditions.first() {
        p.preferred_variant = Some(first.clone());
    }
    p.start_index = match next {
        Some(n) => n.saturating_sub(p.media_sequence).min(p.segments.len()),
        None if !p.is_ended => p.segments.len().saturating_sub(3),
        _ => 0,
    };
    Some(p)
}

pub fn audio(mut data: &[u8]) -> Option<(bool, Vec<u8>)> {
    if data.len() > 16 << 20 {
        return None;
    }
    if data.first() == Some(&0x47) {
        return demux(data);
    }
    while data.len() >= 10 && data.starts_with(b"ID3") {
        let size = data[6..10]
            .iter()
            .fold(0usize, |n, b| (n << 7) | usize::from(b & 127));
        let footer = if data[5] & 16 != 0 { 10 } else { 0 };
        data = data.get(10 + size + footer..)?;
    }
    (data.len() > 2 && data[0] == 255 && data[1] & 224 == 224)
        .then(|| (data[1] & 6 == 0, data.to_vec()))
}

fn field(data: &[u8], offset: usize) -> usize {
    u16::from_be_bytes([data[offset], data[offset + 1]]) as usize
}

// PAT -> PMT -> audio PID. Strip adaptation fields and PES headers.
fn demux(bytes: &[u8]) -> Option<(bool, Vec<u8>)> {
    let (mut pmt, mut audio, mut aac) = (None, None, false);
    let mut out = Vec::new();
    for packet in bytes.as_chunks::<188>().0 {
        if packet[0] != 0x47 || packet[1] & 128 != 0 || packet[3] & 16 == 0 {
            continue;
        }
        let pid = field(packet, 1) & 8191;
        let start = packet[1] & 64 != 0;
        let off = if packet[3] & 32 != 0 {
            5 + packet[4] as usize
        } else {
            4
        };
        let Some(mut body) = packet.get(off..).filter(|s| !s.is_empty()) else {
            continue;
        };
        if start && (pid == 0 || Some(pid) == pmt) {
            let Some(table) = body.get(1 + body[0] as usize..).filter(|s| s.len() >= 12) else {
                continue;
            };
            if pid == 0 {
                for program in table[8..].as_chunks::<4>().0 {
                    if field(program, 0) != 0 {
                        pmt = Some(field(program, 2) & 8191);
                        break;
                    }
                }
                continue;
            }
            let end = table
                .len()
                .min((3 + (field(table, 1) & 4095)).saturating_sub(4));
            let mut pos = 12 + (field(table, 10) & 4095);
            while pos + 5 <= end {
                if matches!(table[pos], 3 | 4 | 15) {
                    audio = Some(field(table, pos + 1) & 8191);
                    aac = table[pos] == 15;
                    break;
                }
                pos += 5 + (field(table, pos + 3) & 4095);
            }
        } else if Some(pid) == audio {
            if start {
                if body.len() < 9 || !body.starts_with(&[0, 0, 1]) {
                    return None;
                }
                body = body.get(9 + body[8] as usize..)?;
            }
            out.extend_from_slice(body);
        }
    }
    (!out.is_empty()).then_some((aac, out))
}

#[test]
fn variants_and_sliding_window() {
    let url = Url::parse("https://radio.invalid/live/list.m3u8").unwrap();
    let master=parse("#EXT-X-STREAM-INF:BANDWIDTH=9,CODECS=\"avc1,mp4a\"\nv\n#EXT-X-STREAM-INF:BANDWIDTH=4,CODECS=\"mp4a\"\na",&url,None).unwrap();
    assert_eq!(master.preferred_variant.unwrap().path(), "/live/a");
    let media = "#EXT-X-MEDIA-SEQUENCE:8\nfile:///a\nhttp://bad/x\na\nb\nc\nd";
    assert_eq!(parse(media, &url, None).unwrap().start_index, 1);
    assert_eq!(parse(media, &url, Some(11)).unwrap().start_index, 3);
    assert!(
        parse("#EXT-X-KEY:METHOD=AES-128,URI=k", &url, None)
            .unwrap()
            .is_encrypted
    );
    assert!(audio(&[0x47; 188]).is_none());
    assert!(audio(b"ID3\x04\0\0\0\0\0\0\xff\xf1\x00").unwrap().0);
}

#[test]
fn reject_unsafe_segment_descriptors() {
    let url = Url::parse("https://radio.example/list").unwrap();
    for tag in [
        "KEY:METHOD=SAMPLE-AES,URI=k",
        "KEY:METHOD=AES-128,URI=http://radio.example/key",
        "KEY:METHOD=AES-128,URI=k,IV=0xZZ",
        "MAP:URI=file:///init",
        "BYTERANGE:12",
        "BYTERANGE:0@1",
        "BYTERANGE:12@18446744073709551615",
        "BYTERANGE:12@1\na\n#EXT-X-BYTERANGE:12",
    ] {
        assert!(
            parse(&format!("#EXT-X-{tag}\nb"), &url, None).is_none(),
            "{tag}"
        );
    }
}
