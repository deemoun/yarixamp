//! Read local containers without decoding audio or opening external resources.
use crate::tags::{self, Id3v1};
use lofty::{
    config::ParseOptions,
    file::{AudioFile, FileType, TaggedFile, TaggedFileExt},
    mp4::{Mp4Codec, Mp4File},
    picture::PictureType,
    probe::Probe,
    tag::{Accessor, ItemKey, Tag, TagType},
};
use serde::Serialize;
use std::{
    fs::File,
    io::{BufRead, BufReader, Read, Seek, SeekFrom},
};

#[derive(Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Metadata {
    pub duration: f64,
    pub sample_rate: u32,
    pub channels: u8,
    pub bitrate: u32,
    pub format: String,
    pub frames: Vec<(String, String)>,
    pub legacy: Option<Id3v1>,
    pub mpeg: Option<Mpeg>,
    pub mime: Option<String>,
    #[serde(skip)]
    pub cover: Vec<u8>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Mpeg {
    pub offset: u64,
    pub samples: u16,
    pub mode: &'static str,
    pub emphasis: &'static str,
    pub crc: bool,
    pub copyrighted: bool,
    pub original: bool,
}

impl Metadata {
    pub fn genre(&self) -> &str {
        use lofty::id3::v1::GENRES;
        if let Some((_, text)) = self
            .frames
            .iter()
            .find(|(k, v)| k == "TCON" && !v.trim().is_empty())
        {
            let text = text.trim();
            return text
                .trim_matches(['(', ')'])
                .parse::<usize>()
                .ok()
                .and_then(|index| GENRES.get(index).copied())
                .unwrap_or(text);
        }
        self.legacy
            .as_ref()
            .and_then(|tag| GENRES.get(tag.genre_index as usize).copied())
            .unwrap_or_default()
    }

    fn add(&mut self, key: &str, text: &str) {
        let text = text.trim();
        if !text.is_empty() && !self.frames.iter().any(|(k, _)| k == key) {
            self.frames.push((key.to_owned(), text.to_owned()));
        }
    }

    fn tag(&mut self, tag: &Tag) {
        use ItemKey::*;
        for (key, frame) in [
            (TrackTitle, "TIT2"),
            (TrackArtist, "TPE1"),
            (AlbumTitle, "TALB"),
            (AlbumArtist, "TPE2"),
            (RecordingDate, "TYER"),
            (Year, "TYER"),
            (Genre, "TCON"),
            (Comment, "COMM"),
            (Composer, "TCOM"),
            (OriginalArtist, "TOPE"),
            (CopyrightMessage, "TCOP"),
            (EncodedBy, "TENC"),
            (EncoderSoftware, "TENC"),
            (AudioFileUrl, "WXXX"),
            (TrackArtistUrl, "WXXX"),
            (CopyrightUrl, "WXXX"),
        ] {
            if let Some(text) = tag.get_string(key).or_else(|| tag.get_locators(key).next()) {
                self.add(frame, text);
            }
        }
        for (key, n, total) in [
            ("TRCK", tag.track(), tag.track_total()),
            ("TPOS", tag.disk(), tag.disk_total()),
        ] {
            if let Some(n) = n {
                let text = match total {
                    Some(total) => format!("{n}/{total}"),
                    None => n.to_string(),
                };
                self.add(key, &text);
            }
        }
    }

    fn mpeg_header(&mut self, file: &mut (impl Read + Seek)) -> Option<()> {
        file.rewind().ok()?;
        let mut header = [0; 10];
        file.read_exact(&mut header).ok()?;
        let start = if header.starts_with(b"ID3") {
            10 + header[6..]
                .iter()
                .try_fold(0u64, |n, &b| (b < 128).then_some(n * 128 + b as u64))?
        } else {
            0
        };
        file.seek(SeekFrom::Start(start)).ok()?;
        let mut buf = [0; 4096];
        let count = file.read(&mut buf).ok()?;
        for (offset, b) in buf[..count].windows(4).enumerate() {
            let version = (b[1] >> 3) & 3;
            let layer = (b[1] >> 1) & 3;
            if b[0] != 255
                || b[1] & 0xe0 != 0xe0
                || version == 1
                || layer == 0
                || b[2] & 0x0c == 0x0c
                || b[2] >> 4 == 15
            {
                continue;
            }
            let name = match version {
                3 => "1.0",
                2 => "2.0",
                _ => "2.5",
            };
            self.format = format!("MPEG {name} layer {}", 4 - layer);
            self.mpeg = Some(Mpeg {
                offset: start + offset as u64,
                samples: match layer {
                    3 => 384,
                    1 if version != 3 => 576,
                    _ => 1152,
                },
                mode: ["Stereo", "Joint Stereo", "Dual Channel", "Mono"][(b[3] >> 6) as usize],
                emphasis: ["None", "50/15 ms", "Reserved", "CCIT J.17"][(b[3] & 3) as usize],
                crc: b[1] & 1 == 0,
                copyrighted: b[3] & 8 != 0,
                original: b[3] & 4 != 0,
            });
            return Some(());
        }
        None
    }

    pub fn text(&self, key: &str) -> String {
        if key == "TCON" {
            return self.genre().into();
        }
        if let Some((_, v)) = self
            .frames
            .iter()
            .find(|(k, v)| k == key && !v.trim().is_empty() && !tags::placeholder(v))
        {
            return tags::repair(v).into_owned();
        }
        let Some(t) = &self.legacy else {
            return String::new();
        };
        let value = match key {
            "TIT2" => &t.title,
            "TPE1" => &t.artist,
            "TALB" => &t.album,
            "TYER" => &t.year,
            "COMM" => &t.comment,
            "TRCK" if t.track_number > 0 => return t.track_number.to_string(),
            _ => return String::new(),
        };
        if tags::placeholder(value) {
            String::new()
        } else {
            value.clone()
        }
    }

    pub fn title_artist(&self) -> (String, String) {
        (self.text("TIT2"), self.text("TPE1"))
    }
}

/// Include the rendered instrument release in playlist and library timing.
pub fn read_for_playback(file: File, artwork: bool) -> Option<Metadata> {
    let info = read(file, artwork)?;
    #[cfg(target_os = "macos")]
    if info.format == "MIDI" {
        return Some(Metadata {
            duration: info.duration + crate::audio::midi::TAIL,
            sample_rate: crate::audio::midi::RATE,
            channels: 2,
            ..info
        });
    }
    Some(info)
}

pub fn read_local(path: &std::path::Path, artwork: bool) -> Option<Metadata> {
    let info = read_for_playback(File::open(path).ok()?, artwork)?;
    #[cfg(target_os = "macos")]
    if matches!(info.format.as_str(), "AAC" | "MPEG-4 AAC")
        && let Some(native) = crate::audio::native::Native::open(path)
    {
        use rodio::Source;
        let rate = native.sample_rate().get();
        let channels = native.channels().get() as u8;
        if rate != info.sample_rate || channels != info.channels || info.format == "AAC" {
            return Some(Metadata {
                sample_rate: rate,
                channels,
                duration: native.total_duration()?.as_secs_f64(),
                ..info
            });
        }
    }
    Some(info)
}

pub fn read(file: File, artwork: bool) -> Option<Metadata> {
    let stat = file.metadata().ok()?;
    if !stat.is_file() {
        return None;
    }
    let mut input = BufReader::new(file);
    let header = input.fill_buf().ok()?;
    // EBML payloads can resemble raw MPEG frames and trigger a full movie scan.
    if header.starts_with(b"\x1a\x45\xdf\xa3") {
        return None;
    }
    if header.starts_with(b".snd") {
        return au(header, stat.len());
    }
    if header.starts_with(b"MThd")
        || (header.starts_with(b"RIFF") && header.get(8..12) == Some(b"RMID"))
    {
        let mut bytes = Vec::new();
        input.take((16 << 20) + 1).read_to_end(&mut bytes).ok()?;
        if bytes.len() > 16 << 20 {
            return None;
        }
        return midi(&bytes);
    }
    let options = ParseOptions::new().read_cover_art(artwork);
    let probe = Probe::new(&mut input)
        .options(options)
        .guess_file_type()
        .ok()?;
    let kind = probe.file_type()?;
    let mut codec = None;
    let tagged: TaggedFile = if kind == FileType::Mp4 {
        let mp4 = Mp4File::read_from(probe.into_inner(), options).ok()?;
        codec = mp4.properties().codec();
        mp4.into()
    } else {
        probe.read().ok()?
    };
    let p = tagged.properties();
    let format = match kind {
        FileType::Mp4 => match codec {
            Some(Mp4Codec::ALAC) => "Apple Lossless (ALAC)",
            Some(Mp4Codec::AAC) => "MPEG-4 AAC",
            Some(Mp4Codec::FLAC) => "FLAC Lossless",
            _ => "MPEG-4",
        },
        FileType::Aac => "AAC",
        FileType::Mpeg => "MPEG Audio",
        FileType::Flac => "FLAC Lossless",
        FileType::Wav | FileType::Aiff => "Linear PCM",
        FileType::Vorbis => "Ogg Vorbis",
        FileType::Opus => "Opus",
        FileType::WavPack => "WavPack",
        FileType::Ape => "Monkey's Audio",
        FileType::Mpc => "Musepack",
        FileType::Dsf | FileType::Dff => "DSD",
        FileType::Speex => "Speex",
        _ => return None,
    };
    let mut result = Metadata {
        duration: p.duration().as_secs_f64(),
        sample_rate: p.sample_rate().unwrap_or_default(),
        channels: p.channels().unwrap_or_default(),
        bitrate: p
            .audio_bitrate()
            .filter(|&v| v > 0)
            .or(p.overall_bitrate())
            .filter(|&v| v > 0)
            .unwrap_or_default(),
        format: format.into(),
        ..Default::default()
    };
    if result.bitrate == 0 && result.duration > 0.0 {
        result.bitrate = (stat.len() as f64 * 0.008 / result.duration).round() as u32;
    }
    if kind == FileType::Mpeg {
        result.mpeg_header(&mut input);
        result.legacy = tags::read_id3v1(&mut input).ok().flatten();
    }
    for tag in tagged
        .primary_tag()
        .into_iter()
        .chain(tagged.tags())
        .filter(|t| t.tag_type() != TagType::Id3v1)
    {
        result.tag(tag);
    }
    if artwork
        && let Some(pic) = tagged
            .tags()
            .iter()
            .flat_map(Tag::pictures)
            .filter(|p| !p.data().is_empty() && p.data().len() <= 16 << 20)
            .min_by_key(|p| p.pic_type() != PictureType::CoverFront)
    {
        result.cover = pic.data().to_vec();
        result.mime = pic.mime_type().map(|m| m.as_str().into());
    }
    Some(result)
}

fn au(header: &[u8], size: u64) -> Option<Metadata> {
    let word = |at: usize| Some(u32::from_be_bytes(header.get(at..at + 4)?.try_into().ok()?));
    let offset = word(4)?;
    if offset < 24 {
        return None;
    }
    let bytes = size.checked_sub(offset as u64)?.min(word(8)? as u64);
    let encoding = word(12)?;
    let bits = match encoding {
        1 | 2 | 27 => 8,
        3 => 16,
        4 => 24,
        5 | 6 => 32,
        7 => 64,
        _ => return None,
    };
    let sample_rate = word(16)?;
    let channels = u8::try_from(word(20)?).ok()?;
    let rate = sample_rate
        .checked_mul(channels as u32)?
        .checked_mul(bits)?;
    if rate == 0 {
        return None;
    }
    let format = match encoding {
        1 => "AU μ-law",
        27 => "AU A-law",
        _ => "AU PCM",
    };
    Some(Metadata {
        duration: bytes as f64 * 8.0 / rate as f64,
        sample_rate,
        channels,
        bitrate: rate / 1000,
        format: format.into(),
        ..Default::default()
    })
}

pub(crate) fn midi_data(mut data: &[u8]) -> Option<&[u8]> {
    if data.starts_with(b"MThd") {
        return Some(data);
    }
    if !data.starts_with(b"RIFF") || data.get(8..12)? != b"RMID" {
        return None;
    }
    data = &data[12..];
    while data.len() >= 8 {
        let len = u32::from_le_bytes(data[4..8].try_into().ok()?) as usize;
        if &data[..4] == b"data" {
            return data.get(8..8 + len);
        }
        data = data.get(8 + len + (len & 1)..)?;
    }
    None
}

// MIDI stores tempo changes in ticks. The renderer adds its own release tail.
pub(crate) fn midi(data: &[u8]) -> Option<Metadata> {
    use midly::{MetaMessage, Timing, TrackEventKind};
    let (header, tracks) = midly::parse(midi_data(data)?).ok()?;
    if header.format == midly::Format::Sequential {
        return None;
    }
    let mut end = 0u64;
    let mut changes = vec![];
    for track in tracks {
        let mut tick = 0u64;
        for event in track.ok()? {
            let event = event.ok()?;
            tick = tick.checked_add(event.delta.as_int() as u64)?;
            if let TrackEventKind::Meta(MetaMessage::Tempo(tempo)) = event.kind {
                changes.push((tick, tempo.as_int()));
            }
        }
        end = end.max(tick);
    }
    let duration = match header.timing {
        Timing::Timecode(fps, subframes) => end as f64 / (fps.as_f32() as f64 * subframes as f64),
        Timing::Metrical(ticks) => {
            changes.sort_by_key(|&(tick, _)| tick);
            let (mut last, mut tempo, mut elapsed) = (0, 500_000, 0.0);
            for (tick, next) in changes.into_iter().chain([(end, 0)]) {
                elapsed += (tick - last) as f64 * tempo as f64;
                tempo = next;
                last = tick;
            }
            elapsed / (ticks.as_int() as f64 * 1_000_000.0)
        }
    };
    (duration.is_finite() && duration > 0.0).then(|| Metadata {
        duration,
        format: "MIDI".into(),
        ..Default::default()
    })
}
