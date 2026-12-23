use serde::Serialize;
use std::borrow::Cow;

/// Prefer UTF-8. Only treat accented Latin-1 as Windows-1251 when Cyrillic words dominate.
pub fn decode(data: &[u8]) -> Cow<'_, str> {
    if let Ok(text) = std::str::from_utf8(data) {
        return Cow::Borrowed(text.strip_prefix('\u{feff}').unwrap_or(text));
    }
    cyrillic(data).unwrap_or_else(|| Cow::Owned(data.iter().copied().map(char::from).collect()))
}

pub fn repair(text: &str) -> Cow<'_, str> {
    if !text.is_ascii()
        && let Some(bytes) = text
            .chars()
            .map(|c| u8::try_from(c).ok())
            .collect::<Option<Vec<_>>>()
        && let Some(decoded) = cyrillic(&bytes)
    {
        return Cow::Owned(decoded.into_owned());
    }
    Cow::Borrowed(text)
}

fn cyrillic(data: &[u8]) -> Option<Cow<'_, str>> {
    let (mut likely, mut accented) = (0, 0);
    for word in data.split(|b| !b.is_ascii_alphabetic() && *b < 0xc0) {
        let high = word.iter().filter(|&&b| b >= 0xc0).count();
        if high > 0 {
            if high * 2 >= word.len() {
                likely += 1
            } else {
                accented += 1
            }
        }
    }
    if likely > 0 && likely >= accented {
        let (text, bad) = encoding_rs::WINDOWS_1251.decode_without_bom_handling(data);
        let (mut cyrillic, mut other) = (0, 0);
        for c in text.chars().filter(|c| !c.is_ascii() && c.is_alphabetic()) {
            if ('\u{400}'..='\u{4ff}').contains(&c) {
                cyrillic += 1
            } else {
                other += 1
            }
        }
        if !bad && cyrillic > 0 && cyrillic >= other * 4 {
            return Some(text);
        }
    }
    None
}

#[cfg(any(feature = "playback", test))]
pub(crate) fn radio_text(bytes: &[u8]) -> String {
    let text = match std::str::from_utf8(bytes) {
        Ok(s) => Cow::Borrowed(s.trim_start_matches('\u{feff}')),
        Err(_) => cyrillic(bytes).unwrap_or_else(|| {
            encoding_rs::WINDOWS_1252
                .decode_without_bom_handling(bytes)
                .0
        }),
    };
    text.trim()
        .chars()
        .filter(|c| !c.is_control())
        .take(256)
        .collect()
}

#[cfg(any(feature = "playback", test))]
pub(crate) fn icy_title(data: &[u8]) -> Option<String> {
    let prefix = b"StreamTitle='";
    let i = data
        .windows(prefix.len())
        .position(|s| s.eq_ignore_ascii_case(prefix))?;
    let rest = &data[i + prefix.len()..];
    let end = rest.windows(2).position(|s| s == b"';")?;
    let line = rest[..end].split(|b| matches!(b, b'\r' | b'\n')).next()?;
    // Some stations replace a song with a JSON status reply and a chunk trailer.
    if let Some(open) = line.iter().position(|&b| b == b'{')
        && serde_json::from_slice::<serde_json::Map<String, serde_json::Value>>(&line[open..])
            .is_ok()
    {
        return None;
    }
    Some(radio_text(line))
}

#[test]
fn legacy_text_and_icy() {
    assert_eq!(repair("Êèíî"), "Кино");
    for text in ["Кино", "Björk", "Sigur Rós", ""] {
        assert_eq!(repair(text), text);
    }
    assert_eq!(
        icy_title(b"streamtitle='\xca\xe8\xed\xee\r\n0';").as_deref(),
        Some("Кино")
    );
    assert_eq!(
        icy_title(b"StreamTitle='Band - {Live}';").as_deref(),
        Some("Band - {Live}")
    );
    assert_eq!(
        icy_title(b"StreamTitle='Station - {\"status\":1}\r\n0';"),
        None
    );
    assert_eq!(icy_title(b"StreamTitle='unfinished"), None);
    assert_eq!(radio_text(b"Rock \x96 Pop"), "Rock – Pop");
}

#[derive(Debug, Default, Clone, PartialEq, Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Id3v1 {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub year: String,
    pub comment: String,
    pub track_number: u8,
    pub genre_index: u8,
}

pub fn placeholder(text: &str) -> bool {
    text.contains('?')
        && text
            .chars()
            .all(|c| c.is_whitespace() || c.is_ascii_punctuation() || "…—–«»".contains(c))
}

pub fn read_id3v1(mut file: impl std::io::Read + std::io::Seek) -> std::io::Result<Option<Id3v1>> {
    if file.seek(std::io::SeekFrom::End(0))? < 128 {
        return Ok(None);
    }
    file.seek(std::io::SeekFrom::End(-128))?;
    let mut tail = [0; 128];
    file.read_exact(&mut tail)?;
    Ok(id3v1(&tail))
}

pub fn id3v1(tag: &[u8]) -> Option<Id3v1> {
    if tag.len() != 128 || !tag.starts_with(b"TAG") {
        return None;
    }
    let field = |range: std::ops::Range<usize>| {
        let bytes = &tag[range];
        let len = bytes
            .iter()
            .rposition(|b| *b != 0 && *b != 32)
            .map_or(0, |i| i + 1);
        decode(&bytes[..len]).into_owned()
    };
    let track_number = if tag[125] == 0 { tag[126] } else { 0 };
    Some(Id3v1 {
        title: field(3..33),
        artist: field(33..63),
        album: field(63..93),
        year: field(93..97),
        comment: field(97..if track_number > 0 { 125 } else { 127 }),
        track_number,
        genre_index: tag[127],
    })
}

fn synchsafe(bytes: &[u8]) -> Option<usize> {
    bytes.iter().try_fold(0usize, |sum, &b| {
        (b < 128).then_some(sum * 128 + b as usize)
    })
}

// Symphonia allocates frame payloads before reading them. Reject sizes beyond the tag first.
fn check_frames(version: u8, mut body: &[u8]) -> Option<()> {
    let width = if version == 2 { 6 } else { 10 };
    while body.len() >= width && body[0] != 0 {
        let size = match version {
            2 => u32::from_be_bytes([0, body[3], body[4], body[5]]) as usize,
            3 => u32::from_be_bytes(body[4..8].try_into().ok()?) as usize,
            _ => synchsafe(&body[4..8])?,
        };
        body = body.get(width + size..)?;
    }
    Some(())
}

/// Read only the declared ID3v2 block, leaving audio decoding to the player.
pub fn id3v2(mut file: impl std::io::Read) -> Option<Vec<(String, String)>> {
    use symphonia_core::{
        io::BufReader,
        meta::{MetadataBuilder, Value},
    };
    let mut header = [0; 10];
    file.read_exact(&mut header).ok()?;
    if &header[..3] != b"ID3"
        || !(2..=4).contains(&header[3])
        // Leave extended headers and whole-tag unsynchronisation to the platform fallback.
        || header[5] & 0xc0 != 0
    {
        return None;
    }
    let size = synchsafe(&header[6..])?;
    if size > 16 << 20 {
        return None;
    }
    let mut bytes = vec![0; 10 + size];
    bytes[..10].copy_from_slice(&header);
    file.read_exact(&mut bytes[10..]).ok()?;
    check_frames(header[3], &bytes[10..])?;
    let mut builder = MetadataBuilder::new();
    symphonia_metadata::id3v2::read_id3v2(&mut BufReader::new(&bytes), &mut builder).ok()?;
    let metadata = builder.metadata();
    let mut frames = Vec::new();
    for tag in metadata.tags() {
        let key = match tag.key.split('!').next()? {
            "TT2" | "TIT2" => "TIT2",
            "TP1" | "TPE1" => "TPE1",
            "TAL" | "TALB" => "TALB",
            "TYE" | "TYER" | "TDRC" => "TYER",
            "TRK" | "TRCK" => "TRCK",
            "TPA" | "TPOS" => "TPOS",
            "TCO" | "TCON" => "TCON",
            "TCM" | "TCOM" => "TCOM",
            "TOA" | "TOPE" => "TOPE",
            "TCR" | "TCOP" => "TCOP",
            "TEN" | "TENC" => "TENC",
            "COM" | "COMM" => "COMM",
            _ => continue,
        };
        if let Value::String(value) = &tag.value
            && !value.trim().is_empty()
        {
            frames.push((key.to_owned(), value.clone()));
        }
    }
    Some(frames)
}
