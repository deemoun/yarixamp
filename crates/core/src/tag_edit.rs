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
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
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
    if !m.is_file() || m.nlink() != 1 || m.permissions().readonly() {
        return Err("Choose a writable file without links".into());
    }
    Ok((m.dev(), m.ino(), m.len(), m.modified()?))
}

pub struct Edit {
    pub path: PathBuf,
    original: (u64, u64, u64, std::time::SystemTime),
    pub values: Fields,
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
        Ok(Self {
            path: path.into(),
            original,
            values,
            artwork: None,
        })
    }

    pub fn save(&self, verify: impl FnOnce(&Path) -> Result<()>) -> Result<()> {
        self.write(None, verify)
    }

    fn write(&self, mp3: Option<&Legacy>, verify: impl FnOnce(&Path) -> Result<()>) -> Result<()> {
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
            TagType::Id3v2.remove_from(&mut tmp.reopen()?, Default::default())?;
        } else {
            if file.primary_tag().is_none() {
                file.insert_tag(Tag::new(file.primary_tag_type()));
            }
            let tag = file.primary_tag_mut().ok_or("Unsupported tag format")?;
            let before = fields(tag);
            for (i, &key) in KEYS.iter().enumerate() {
                let text = &self.values[i];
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
                if actual[i] != self.values[i] {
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
            m.write_tail(tmp.reopen()?)?;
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

// The fallback has independently switchable ID3v1 and ID3v2 tabs.
#[derive(serde::Deserialize)]
pub(crate) struct Legacy {
    enabled: bool,
    values: Fields,
    legacy: Option<crate::tags::Id3v1>,
    #[serde(skip)]
    pub(crate) artwork: Option<Vec<u8>>,
}
impl Legacy {
    fn write_tail(&self, mut file: File) -> Result<()> {
        let mut old = [0; 128];
        let end = file.seek(SeekFrom::End(-128))?;
        file.read_exact(&mut old)?;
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
                (&t.comment, 97..125),
            ] {
                let (bytes, _, loss) = encoding_rs::WINDOWS_1251.encode(field);
                let source = if loss { field.as_bytes() } else { &bytes };
                let n = source.len().min(range.len());
                data[range.start..range.start + n].copy_from_slice(&source[..n]);
            }
            data[126] = t.track_number;
            data[127] = t.genre_index;
            file.seek(SeekFrom::End(0))?;
            file.write_all(&data)?;
        }
        Ok(())
    }
    pub(crate) fn save(mut self, path: &Path) -> Result<()> {
        let mut edit = Edit::open(path)?;
        std::mem::swap(&mut edit.values, &mut self.values);
        edit.values[3] = self.values[3].clone();
        edit.artwork = self.artwork.take();
        edit.write(Some(&self), |tmp| {
            let mut a = crate::audio::decode(File::open(path)?)?;
            let mut b = crate::audio::decode(File::open(tmp)?)?;
            let first = a.next();
            if first.is_none() || first != b.next() || !a.eq(b) {
                return Err("MP3 audio changed".into());
            }
            Ok(())
        })
    }
}
