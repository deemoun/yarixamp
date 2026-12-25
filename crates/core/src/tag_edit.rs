//! Local artwork and staged tag edits. Call only on a file worker.
use lofty::{
    file::TaggedFileExt,
    picture::{Picture, PictureType},
    prelude::*,
    tag::{Tag, TagType},
};
use std::{
    fs::{self, File},
    io::{Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
use crate::tags::{Id3v1, placeholder};
pub use lofty::id3::v1::GENRES;

#[derive(serde::Serialize, serde::Deserialize, Clone)]
pub struct Id3Draft {
    pub v1: bool,
    pub v2: bool,
    pub tag: Id3v1,
    pub values: Fields,
}

fn encoded(text: &str) -> std::borrow::Cow<'_, [u8]> {
    let (bytes, _, loss) = encoding_rs::WINDOWS_1251.encode(text);
    if loss || crate::tags::decode(&bytes) != text {
        text.as_bytes().into()
    } else {
        bytes
    }
}

fn fit(text: &str, max: usize) -> String {
    let mut value: String = text.chars().take(max).collect();
    while encoded(&value).len() > max {
        value.pop();
    }
    value
}

impl Id3Draft {
    pub fn copy_to_v1(&mut self) {
        let f = &self.values;
        self.tag = Id3v1 {
            title: fit(&f[0], 30),
            artist: fit(&f[1], 30),
            album: fit(&f[2], 30),
            year: fit(&f[4], 4),
            comment: fit(&f[11], 28),
            track_number: f[5]
                .split('/')
                .next()
                .unwrap_or_default()
                .trim()
                .parse()
                .unwrap_or(0),
            genre_index: GENRES
                .iter()
                .position(|s| s.eq_ignore_ascii_case(f[9].trim()))
                .map_or(255, |n| n as u8),
        };
        self.v1 = true;
    }
    pub fn copy_to_v2(&mut self) {
        let t = &self.tag;
        for (i, text) in [
            (0, &t.title),
            (1, &t.artist),
            (2, &t.album),
            (4, &t.year),
            (11, &t.comment),
        ] {
            if !text.trim().is_empty() && !placeholder(text) {
                self.values[i] = text.clone();
            }
        }
        if t.track_number > 0 {
            self.values[5] = t.track_number.to_string();
        }
        if let Some(genre) = GENRES.get(t.genre_index as usize) {
            self.values[9] = (*genre).into();
        }
        self.v2 = true;
    }
    pub fn reconcile(&mut self) {
        if self.v2 && !self.v1 {
            self.copy_to_v1();
            self.v1 = false;
        } else if self.v1 && !self.v2 {
            self.copy_to_v2();
            self.v2 = false;
        } else if self.v1 {
            for (i, s, n) in [
                (0, &mut self.tag.title, 30),
                (1, &mut self.tag.artist, 30),
                (2, &mut self.tag.album, 30),
                (11, &mut self.tag.comment, 28),
            ] {
                if placeholder(s) && !self.values[i].is_empty() {
                    *s = fit(&self.values[i], n);
                }
            }
        }
    }
}

const LIMIT: usize = 16 << 20;

pub fn folder_art(folder: &Path) -> Option<Vec<u8>> {
    let mut files = Vec::new();
    for entry in fs::read_dir(folder).ok()?.flatten() {
        let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
        let Some((stem, ext)) = name.rsplit_once('.') else {
            continue;
        };
        let Some(i) = [
            "folder",
            "cover",
            "front",
            "album",
            "albumart",
            "albumartsmall",
        ]
        .iter()
        .position(|s| *s == stem) else {
            continue;
        };
        let Some(j) = ["jpg", "jpeg", "png"].iter().position(|s| *s == ext) else {
            continue;
        };
        if entry.file_type().is_ok_and(|t| t.is_file()) {
            files.push((i, j, entry.path()));
        }
    }
    files.sort();
    files
        .into_iter()
        .find_map(|(_, _, path)| image_bytes(&path).ok())
}

pub fn image_bytes(path: &Path) -> Result<Vec<u8>> {
    let meta = fs::symlink_metadata(path)?;
    if !meta.is_file() || meta.len() > LIMIT as u64 {
        return Err("Choose a regular image up to 16 MiB".into());
    }
    let mut bytes = Vec::new();
    File::open(path)?
        .take(LIMIT as u64 + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() > LIMIT
        || !(bytes.starts_with(b"\x89PNG\r\n\x1a\n") || bytes.starts_with(b"\xff\xd8\xff"))
    {
        return Err("Expected JPEG or PNG artwork".into());
    }
    Ok(bytes)
}

use ItemKey::*;
const KEYS: [ItemKey; 16] = [
    TrackTitle,
    TrackArtist,
    AlbumTitle,
    AlbumArtist,
    RecordingDate,
    TrackNumber,
    TrackTotal,
    DiscNumber,
    DiscTotal,
    Genre,
    Composer,
    Comment,
    CopyrightMessage,
    EncodedBy,
    OriginalArtist,
    AudioFileUrl,
];
pub type Fields = [String; 16];
fn fields(tag: &Tag) -> Fields {
    KEYS.map(|key| {
        tag.get_string(key)
            .or_else(|| tag.get_locators(key).next())
            .or_else(|| {
                (key == RecordingDate)
                    .then(|| tag.get_string(Year))
                    .flatten()
            })
            .unwrap_or_default()
            .to_owned()
    })
}

fn stamp(path: &Path) -> Result<(u64, u64, u64, std::time::SystemTime)> {
    let m = fs::symlink_metadata(path)?;
    if !m.is_file() || m.permissions().readonly() {
        return Err("Choose a writable file without links".into());
    }
    #[cfg(unix)]
    let (device, index, links) = {
        use std::os::unix::fs::MetadataExt;
        (m.dev(), m.ino(), m.nlink())
    };
    #[cfg(windows)]
    let (device, index, links) = {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::Storage::FileSystem::{
            BY_HANDLE_FILE_INFORMATION, GetFileInformationByHandle,
        };
        let file = File::open(path)?;
        let mut info = BY_HANDLE_FILE_INFORMATION::default();
        // The file owns the handle for the entire query.
        if unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut info) } == 0 {
            return Err(std::io::Error::last_os_error().into());
        }
        (
            u64::from(info.dwVolumeSerialNumber),
            u64::from(info.nFileIndexHigh) << 32 | u64::from(info.nFileIndexLow),
            info.nNumberOfLinks,
        )
    };
    if links != 1 {
        return Err("Choose a writable file without links".into());
    }
    Ok((device, index, m.len(), m.modified()?))
}

pub struct Edit {
    pub path: PathBuf,
    original: (u64, u64, u64, std::time::SystemTime),
    pub values: Fields,
    pub id3: Option<Id3Draft>,
    /// None keeps the existing pictures. Empty bytes remove the displayed one.
    pub artwork: Option<Vec<u8>>,
}

fn front(tag: &Tag) -> Option<usize> {
    tag.pictures()
        .iter()
        .position(|p| p.pic_type() == PictureType::CoverFront)
        .or_else(|| (!tag.pictures().is_empty()).then_some(0))
}

impl Edit {
    pub fn open(path: &Path) -> Result<Self> {
        let original = stamp(path)?;
        let file = lofty::read_from_path(path)?;
        let values = file.primary_tag().map(fields).unwrap_or_default();
        let id3 = if file.file_type() == lofty::file::FileType::Mpeg {
            let tag = crate::tags::read_id3v1(File::open(path)?)?;
            let mut draft = Id3Draft {
                v1: tag.is_some(),
                v2: file.primary_tag().is_some(),
                tag: tag.unwrap_or(Id3v1 {
                    genre_index: 255,
                    ..Default::default()
                }),
                values: values.clone(),
            };
            draft.reconcile();
            Some(draft)
        } else {
            None
        };
        Ok(Self {
            id3,
            path: path.into(),
            original,
            values,
            artwork: None,
        })
    }

    pub fn save(&self, verify: impl FnOnce(&Path) -> Result<()>) -> Result<()> {
        self.write(None, verify)
    }

    pub fn save_id3(
        &self,
        draft: &Id3Draft,
        verify: impl FnOnce(&Path) -> Result<()>,
    ) -> Result<()> {
        if !draft.v2 && self.artwork.as_ref().is_some_and(|a| !a.is_empty()) {
            return Err("Enable ID3v2 to embed artwork".into());
        }
        let mp3 = Legacy {
            enabled: draft.v2,
            legacy: draft.v1.then(|| draft.tag.clone()),
            values: draft.values.clone(),
        };
        self.write(Some(&mp3), verify)
    }

    fn write(&self, mp3: Option<&Legacy>, verify: impl FnOnce(&Path) -> Result<()>) -> Result<()> {
        let values = mp3.map_or(&self.values, |m| &m.values);
        let path = &self.path;
        if stamp(path)? != self.original {
            return Err("File changed. Reopen File Info.".into());
        }
        let suffix = path
            .extension()
            .and_then(|e| e.to_str())
            .ok_or("Missing file extension")?;
        let tmp = tempfile::Builder::new()
            .suffix(&format!(".{suffix}"))
            .tempfile_in(path.parent().ok_or("Missing folder")?)?;
        fs::copy(path, tmp.path())?;
        let mut file = lofty::read_from(&mut tmp.reopen()?)?;
        if mp3.is_some() && file.file_type() != lofty::file::FileType::Mpeg {
            return Err("Expected MPEG audio".into());
        }
        if mp3.is_some_and(|m| !m.enabled) {
            if file.primary_tag().is_some() {
                TagType::Id3v2.remove_from(&mut tmp.reopen()?, Default::default())?;
            }
        } else if self.artwork.is_some()
            || file.primary_tag().is_none_or(|tag| fields(tag) != *values)
        {
            if file.primary_tag().is_none() {
                file.insert_tag(Tag::new(file.primary_tag_type()));
            }
            let tag = file.primary_tag_mut().ok_or("Unsupported tag format")?;
            let before = fields(tag);
            for (i, &key) in KEYS.iter().enumerate() {
                let text = &values[i];
                if text == &before[i] {
                    continue;
                }
                if text.len() > 65536 || text.contains('\0') {
                    return Err("Invalid tag text".into());
                }
                if !text.is_empty()
                    && (5..=8).contains(&i)
                    && text.parse::<u32>().ok().filter(|v| *v > 0).is_none()
                {
                    return Err("Track and disc numbers must be positive integers".into());
                }
                if key == RecordingDate {
                    if !text.is_empty()
                        && (text.len() < 4 || !text.as_bytes()[..4].iter().all(u8::is_ascii_digit))
                    {
                        return Err("Enter a four-digit year or recording date".into());
                    }
                    tag.remove_key(Year);
                }
                tag.remove_key(key);
                if key == AudioFileUrl && !text.is_empty() {
                    tag.insert(lofty::tag::TagItem::new(
                        key,
                        lofty::tag::ItemValue::Locator(text.clone()),
                    ));
                } else if !text.is_empty() && !tag.insert_text(key, text.clone()) {
                    return Err(format!("Unsupported field: {key:?}").into());
                }
            }
            if let Some(data) = &self.artwork {
                let index = front(tag);
                if data.is_empty() {
                    if let Some(n) = index {
                        tag.remove_picture(n);
                    }
                } else {
                    if data.len() > LIMIT {
                        return Err("Artwork exceeds 16 MiB".into());
                    }
                    let mut picture = Picture::from_reader(&mut std::io::Cursor::new(data))?;
                    picture.set_pic_type(PictureType::CoverFront);
                    if let Some(n) = index {
                        tag.set_picture(n, picture);
                    } else {
                        tag.push_picture(picture);
                    }
                }
            }
            tag.save_to(&mut tmp.reopen()?, Default::default())?;
            let check = lofty::read_from(&mut tmp.reopen()?)?;
            let saved = check.primary_tag().ok_or("Missing tags after write")?;
            let actual = fields(saved);
            for (i, key) in KEYS.iter().enumerate() {
                if actual[i] != values[i] {
                    return Err(format!("Could not verify {key:?}").into());
                }
            }
            if !tag
                .pictures()
                .iter()
                .map(Picture::data)
                .eq(saved.pictures().iter().map(Picture::data))
                || tag
                    .items()
                    .any(|item| !KEYS.contains(&item.key()) && !saved.items().any(|s| s == item))
            {
                return Err("Other metadata changed. Original file preserved.".into());
            }
        }
        if let Some(m) = mp3 {
            if self
                .id3
                .as_ref()
                .is_some_and(|original| original.v1 && m.legacy.as_ref() == Some(&original.tag))
            {
                if crate::tags::read_id3v1(tmp.reopen()?)?
                    != crate::tags::read_id3v1(File::open(path)?)?
                {
                    return Err("ID3v1 changed unexpectedly".into());
                }
            } else {
                m.write_tail(tmp.reopen()?)?;
            }
            if !m.enabled
                && lofty::read_from(&mut tmp.reopen()?)?
                    .primary_tag()
                    .is_some()
            {
                return Err("Could not remove ID3v2".into());
            }
        }
        tmp.as_file().sync_all()?;
        verify(tmp.path())?;
        if stamp(path)? != self.original {
            return Err("File changed during edit".into());
        }
        tmp.persist(path)?;
        Ok(())
    }
}

struct Legacy {
    enabled: bool,
    values: Fields,
    legacy: Option<crate::tags::Id3v1>,
}
impl Legacy {
    fn write_tail(&self, mut file: File) -> Result<()> {
        let mut old = [0; 128];
        let end = file.seek(SeekFrom::End(-128))?;
        file.read_exact(&mut old)?;
        if crate::tags::id3v1(&old) == self.legacy {
            return Ok(());
        }
        if old.starts_with(b"TAG") {
            file.set_len(end)?;
        }
        if let Some(t) = &self.legacy {
            let mut data = [0; 128];
            data[..3].copy_from_slice(b"TAG");
            for (field, range) in [
                (&t.title, 3..33),
                (&t.artist, 33..63),
                (&t.album, 63..93),
                (&t.year, 93..97),
                (&t.comment, 97..if t.track_number == 0 { 127 } else { 125 }),
            ] {
                let source = encoded(field);
                let n = source.len();
                if n > range.len() || field.contains('\0') {
                    return Err(format!(
                        "ID3v1 field exceeds {} bytes or contains NUL",
                        range.len()
                    )
                    .into());
                }
                data[range.start..range.start + n].copy_from_slice(&source[..n]);
            }
            data[126] = t.track_number;
            data[127] = t.genre_index;
            file.seek(SeekFrom::End(0))?;
            file.write_all(&data)?;
            file.seek(SeekFrom::End(-128))?;
            file.read_exact(&mut old)?;
            if crate::tags::id3v1(&old).as_ref() != Some(t) {
                return Err("ID3v1 text did not round-trip. Check trailing spaces.".into());
            }
        }
        Ok(())
    }
}
