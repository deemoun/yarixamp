use crate::tags::decode;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, fmt::Write};

pub const MAX_SECONDS: f64 = 1_000_000_000.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    M3u,
    Pls,
    Xspf,
    Cue,
}

impl Format {
    pub fn from_extension(ext: &str) -> Option<Self> {
        match ext.to_ascii_lowercase().as_str() {
            "m3u" | "m3u8" => Some(Self::M3u),
            "pls" => Some(Self::Pls),
            "xspf" => Some(Self::Xspf),
            "cue" => Some(Self::Cue),
            _ => None,
        }
    }
}

#[derive(Default, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Entry {
    pub location: String,
    pub title: String,
    pub artist: String,
    pub duration: f64,
    pub start: Option<f64>,
    pub end: Option<f64>,
}

#[derive(Default, Debug, Serialize)]
pub struct Playlist {
    pub entries: Vec<Entry>,
    pub files: Vec<String>,
}

fn duration(value: f64) -> f64 {
    if (0.0..MAX_SECONDS).contains(&value) {
        value
    } else {
        0.0
    }
}

pub fn parse_extinf(line: &str) -> Option<(f64, &str)> {
    let info = line.trim().strip_prefix("#EXTINF:")?;
    let (seconds, title) = info.split_once(',').unwrap_or((info, ""));
    Some((
        duration(seconds.trim().parse().unwrap_or_default()),
        title.trim(),
    ))
}

pub fn parse(data: &[u8], format: Format) -> Playlist {
    let text = decode(data);
    let lines = text
        .split(['\r', '\n', '\u{85}', '\u{2028}', '\u{2029}'])
        .map(str::trim);
    let mut entries = Vec::new();
    match format {
        Format::M3u => {
            let mut info = (0.0, "");
            for line in lines {
                if let Some(meta) = parse_extinf(line) {
                    info = meta;
                } else if !line.is_empty() && !line.starts_with('#') {
                    entries.push(Entry {
                        location: line.into(),
                        title: info.1.into(),
                        duration: info.0,
                        ..Entry::default()
                    });
                    info = (0.0, "");
                }
            }
        }
        Format::Pls => {
            let mut map = BTreeMap::<i64, Entry>::new();
            for line in lines {
                let Some((key, value)) = line.split_once('=') else {
                    continue;
                };
                let key = key.trim().to_ascii_lowercase();
                let Some(index) = key.find(|c: char| !c.is_ascii_alphabetic()) else {
                    continue;
                };
                let (field, number) = key.split_at(index);
                let Ok(number) = number.parse() else { continue };
                let value = value.trim();
                if value.is_empty() {
                    continue;
                }
                match field {
                    "file" => map.entry(number).or_default().location = value.into(),
                    "title" => map.entry(number).or_default().title = value.into(),
                    "length" => {
                        if let Ok(seconds) = value.parse() {
                            map.entry(number).or_default().duration = duration(seconds);
                        }
                    }
                    _ => {}
                }
            }
            entries.extend(map.into_values().filter(|e| !e.location.is_empty()));
        }
        Format::Xspf => {
            let options = roxmltree::ParsingOptions {
                allow_dtd: false,
                nodes_limit: 1_000_000,
                ..Default::default()
            };
            let Ok(doc) = roxmltree::Document::parse_with_options(&text, options) else {
                return Playlist::default();
            };
            for track in doc.descendants().filter(|n| n.has_tag_name("track")) {
                let field = |name: &str| {
                    track
                        .children()
                        .filter(|n| n.has_tag_name(name))
                        .filter_map(|n| n.text())
                        .map(str::trim)
                        .find(|s| !s.is_empty())
                        .unwrap_or("")
                };
                let location = field("location");
                if location.is_empty() {
                    continue;
                }
                let title = field("title");
                let artist = field("creator");
                let title = if title.is_empty() || artist.is_empty() {
                    title.to_owned()
                } else {
                    format!("{artist} - {title}")
                };
                let seconds = field("duration").parse::<f64>().unwrap_or_default() / 1000.0;
                entries.push(Entry {
                    location: location.into(),
                    title,
                    duration: duration(seconds),
                    ..Entry::default()
                });
            }
        }
        Format::Cue => return cue(lines),
    }
    Playlist {
        entries,
        files: Vec::new(),
    }
}

pub fn cue_seconds(value: &str) -> Option<f64> {
    let mut fields = value.split(':');
    let mut number = || fields.next()?.parse::<u64>().ok();
    let (m, s, f) = (number()?, number()?, number()?);
    let seconds = m as f64 * 60.0 + s as f64 + f as f64 / 75.0;
    (fields.next().is_none() && s < 60 && f < 75 && seconds < MAX_SECONDS).then_some(seconds)
}

fn cue<'a>(lines: impl Iterator<Item = &'a str>) -> Playlist {
    fn unquote(value: &str) -> &str {
        value
            .strip_prefix('"')
            .and_then(|s| s.split_once('"'))
            .map_or(value, |(s, _)| s)
    }
    let mut playlist = Playlist::default();
    let mut performer = "";
    let mut file = "";
    let mut current = false;
    // Bound repeated FILE and PERFORMER fields in malformed sheets.
    let mut remaining = 64usize << 20;
    for line in lines {
        let Some((command, rest)) = line.split_once(char::is_whitespace) else {
            continue;
        };
        let rest = rest.trim();
        match command.to_ascii_uppercase().as_str() {
            "FILE" => {
                current = false;
                file = if rest.starts_with('"') {
                    unquote(rest)
                } else {
                    rest.rsplit_once(char::is_whitespace)
                        .map_or(rest, |(s, _)| s.trim_end())
                };
                if !file.is_empty() {
                    playlist.files.push(file.into());
                }
            }
            "TRACK" => {
                current = false;
                if !file.is_empty()
                    && rest
                        .split_whitespace()
                        .next_back()
                        .is_some_and(|s| s.eq_ignore_ascii_case("AUDIO"))
                {
                    let size = file.len() + performer.len();
                    if size > remaining {
                        return Playlist::default();
                    }
                    remaining -= size;
                    playlist.entries.push(Entry {
                        location: file.into(),
                        artist: performer.into(),
                        ..Entry::default()
                    });
                    current = true;
                }
            }
            "PERFORMER" if !current => performer = unquote(rest),
            key if current => {
                let Some(track) = playlist.entries.last_mut() else {
                    continue;
                };
                match key {
                    "TITLE" => track.title = unquote(rest).into(),
                    "PERFORMER" => track.artist = unquote(rest).into(),
                    "INDEX" => {
                        if let Some(("01", time)) = rest.split_once(char::is_whitespace) {
                            track.start = cue_seconds(time.trim());
                        }
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }
    playlist.entries.retain(|e| e.start.is_some());
    let tracks = &mut playlist.entries;
    for i in 0..tracks.len() {
        let end = tracks
            .get(i + 1)
            .filter(|n| n.location == tracks[i].location && n.start > tracks[i].start)
            .and_then(|n| n.start);
        let entry = &mut tracks[i];
        entry.end = end;
        if let (Some(start), Some(end)) = (entry.start, end) {
            entry.duration = end - start;
        }
        if entry.title.is_empty() {
            entry.title = format!("Track {:02}", i + 1);
        }
    }
    playlist
}

pub fn export(entries: &[Entry], format: Format, extended: bool) -> Option<String> {
    let mut output = match format {
        Format::M3u if extended => String::from("#EXTM3U\n"),
        Format::M3u => String::new(),
        Format::Pls => String::from("[playlist]\n"),
        _ => return None,
    };
    for (i, track) in entries.iter().enumerate() {
        if track
            .location
            .contains(['\r', '\n', '\0', '\u{85}', '\u{2028}', '\u{2029}'])
        {
            return None;
        }
        let title = track
            .title
            .replace(['\r', '\n', '\0', '\u{85}', '\u{2028}', '\u{2029}'], " ");
        let seconds = if duration(track.duration) > 0.0 {
            track.duration as i64
        } else {
            -1
        };
        let n = i + 1;
        let path = &track.location;
        if format == Format::Pls {
            writeln!(
                output,
                "File{n}={path}\nTitle{n}={title}\nLength{n}={seconds}"
            )
            .ok()?;
        } else {
            if extended {
                writeln!(output, "#EXTINF:{seconds},{title}").ok()?;
            }
            writeln!(output, "{path}").ok()?;
        }
    }
    if format == Format::Pls {
        writeln!(output, "NumberOfEntries={}\nVersion=2", entries.len()).ok()?;
    }
    Some(output)
}
