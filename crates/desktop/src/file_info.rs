//! Keep file reads, staged writes and audio verification off the event loop.
use super::*;
use std::{
    ffi::{CStr, CString, c_char, c_void},
    fs::File,
    path::Path,
    sync::Arc,
};
use yarixamp_core::{
    metadata,
    tag_edit::{self, Edit, Fields},
};

const NAMES: [&str; 16] = [
    "Title",
    "Artist",
    "Album",
    "Album artist",
    "Year / date",
    "Track",
    "Tracks",
    "Disc",
    "Discs",
    "Genre",
    "Composer",
    "Comment",
    "Copyright",
    "Encoded by",
    "Orig. artist",
    "URL",
];
unsafe extern "C" {
    fn desktop_info(
        json: *const c_char,
        bytes: *const u8,
        length: usize,
        context: *mut c_void,
        reply: extern "C" fn(*mut c_void, *const c_char),
    );
    fn desktop_valid_image(bytes: *const u8, length: usize) -> bool;
    fn desktop_art_visible() -> bool;
    fn desktop_art(show: bool, bytes: *const u8, length: usize);
}

pub enum Update {
    Art(u64, Vec<u8>),
    Open(Box<Dialog>),
    Saved(PathBuf, String, String),
}

pub struct Dialog {
    path: PathBuf,
    id: Option<u64>,
    edit: Option<Edit>,
    values: Fields,
    details: String,
    cover: Vec<u8>,
    embedded: bool,
}

fn read(path: &Path) -> metadata::Metadata {
    File::open(path)
        .ok()
        .and_then(|f| metadata::read_for_playback(f, true))
        .unwrap_or_default()
}

fn cover(path: &Path, embedded: Vec<u8>) -> Vec<u8> {
    if embedded.is_empty() {
        path.parent()
            .and_then(tag_edit::folder_art)
            .unwrap_or_default()
    } else {
        embedded
    }
}

impl Dialog {
    fn open(path: PathBuf, row: Option<Arc<list::Row>>) -> Self {
        if let Some(row) = &row
            && let Some(media) = &row.remote
        {
            let mut values = Fields::default();
            values[0] = row.track.title.clone();
            values[1] = row.track.artist.clone();
            values[2] = media.album.clone();
            return Self {
                path: "Media Server".into(),
                id: Some(row.id),
                edit: None,
                values,
                details: "Media server · read only".into(),
                cover: media.cover().unwrap_or_default(),
                embedded: false,
            };
        }
        let path = std::path::absolute(&path).unwrap_or(path);
        let m = read(&path);
        let editable = !list::movie(&path)
            && !row.as_ref().is_some_and(|r| r.segment())
            && !matches!(
                m.format.as_str(),
                "MIDI" | "AU PCM" | "AU μ-law" | "AU A-law"
            );
        let edit = editable.then(|| Edit::open(&path).ok()).flatten();
        let mut values = edit.as_ref().map(|e| e.values.clone()).unwrap_or_default();
        if let Some(old) = &m.legacy {
            for (i, value) in [
                (0, &old.title),
                (1, &old.artist),
                (2, &old.album),
                (4, &old.year),
                (11, &old.comment),
            ] {
                if values[i].is_empty() {
                    values[i] = value.clone();
                }
            }
            if values[5].is_empty() && old.track_number > 0 {
                values[5] = old.track_number.to_string();
            }
            if values[9].is_empty() {
                values[9] = m.genre().into();
            }
        }
        if edit.is_none() {
            for (i, key) in [
                "TIT2", "TPE1", "TALB", "TPE2", "TYER", "TRCK", "", "TPOS", "", "TCON", "TCOM",
                "COMM", "TCOP", "TENC", "TOPE", "WXXX",
            ]
            .iter()
            .enumerate()
            {
                if let Some((_, value)) = m.frames.iter().find(|(k, _)| k == key) {
                    values[i] = value.clone();
                }
            }
            if let Some(r) = &row {
                values[0] = r.track.title.clone();
                values[1] = r.track.artist.clone();
            }
        }
        let details = format!(
            "{}   •   {} Hz   •   {} ch   •   {} kbps\n{}:{:02}   •   {:.2} MB{}",
            m.format,
            m.sample_rate,
            m.channels,
            m.bitrate,
            m.duration as u64 / 60,
            m.duration as u64 % 60,
            path.metadata().map_or(0, |s| s.len()) as f64 / 1e6,
            if edit.is_none() {
                "   •   Read only"
            } else {
                ""
            }
        );
        let embedded = !m.cover.is_empty();
        let image = cover(&path, m.cover);
        Self {
            path,
            id: row.map(|r| r.id),
            edit,
            values,
            details,
            cover: image,
            embedded,
        }
    }

    fn show(&mut self) -> Option<u8> {
        type Reply = Option<(u8, Fields)>;
        extern "C" fn reply(context: *mut c_void, json: *const c_char) {
            // AppKit replies synchronously before the modal dialog returns.
            unsafe {
                *context.cast::<Reply>() =
                    serde_json::from_slice(CStr::from_ptr(json).to_bytes()).ok();
            }
        }
        let source = if self.embedded {
            "Embedded artwork"
        } else if self.cover.is_empty() {
            "No album art"
        } else {
            "External artwork"
        };
        let input = serde_json::json!({"file":self.path.to_string_lossy(),"names":NAMES,"values":self.values,
            "details":format!("{}\n{source}",self.details),"embedded":self.embedded,
            "write":self.edit.is_some(),"playlist":self.id.is_some()});
        let json = CString::new(input.to_string()).ok()?;
        let mut result: Reply = None;
        unsafe {
            desktop_info(
                json.as_ptr(),
                self.cover.as_ptr(),
                self.cover.len(),
                (&raw mut result).cast(),
                reply,
            );
        }
        let (code, fields) = result?;
        self.values = fields;
        Some(code)
    }
}

pub(crate) fn verify(path: &Path, tmp: &Path) -> Result<(), Box<dyn Error>> {
    let decode = |p: &Path| {
        yarixamp_core::playback::Track {
            path: p.into(),
            title: String::new(),
            artist: String::new(),
            start: 0.,
            end: None,
        }
        .decode()
    };
    let mut a = decode(path)?;
    let mut b = decode(tmp)?;
    let first = a.next();
    if a.channels() != b.channels()
        || a.sample_rate() != b.sample_rate()
        || first.is_none()
        || first != b.next()
        || !a.eq(b)
    {
        return Err("Audio verification failed. Original file preserved.".into());
    }
    Ok(())
}

fn labels(rows: &mut list::Rows, path: &Path, id: Option<u64>, title: &str, artist: &str) -> bool {
    let matches = |r: &Arc<list::Row>| {
        id.map_or_else(
            || {
                !r.segment()
                    && (r.track.path == path
                        || (r.track.path.is_relative()
                            && std::path::absolute(&r.track.path).is_ok_and(|p| p == path)))
            },
            |id| r.id == id,
        )
    };
    if !rows.iter().any(matches) {
        return false;
    }
    for r in Arc::make_mut(rows) {
        if matches(r) {
            let t = &mut Arc::make_mut(r).track;
            t.title = if title.is_empty() {
                path.file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned()
            } else {
                title.to_owned()
            };
            t.artist = artist.to_owned();
        }
    }
    true
}

impl App {
    fn info_work(&self, work: impl FnOnce() -> Update + Send + 'static) {
        let proxy = self.proxy.clone();
        std::thread::spawn(move || {
            let _ = proxy.send_event(Message::Info(work()));
        });
    }
    pub fn current_info(&mut self) {
        if let Some(row) = self
            .view
            .editor
            .list
            .rows
            .iter()
            .find(|r| r.id == self.state.current)
        {
            self.file_info(row.track.path.clone(), Some(row.clone()));
        } else {
            self.action(editor::Action::Tags);
        }
    }
    pub fn file_info(&self, path: PathBuf, row: Option<Arc<list::Row>>) {
        self.info_work(move || Update::Open(Box::new(Dialog::open(path, row))));
    }
    pub fn album_art(&mut self, toggle: bool) {
        unsafe {
            if toggle || desktop_art_visible() {
                desktop_art(toggle, std::ptr::null(), 0);
            }
            if !desktop_art_visible() {
                return;
            }
        }
        self.art_generation = self.art_generation.wrapping_add(1);
        let generation = self.art_generation;
        if self.state.station.is_none()
            && let Some(r) = self
                .view
                .editor
                .list
                .rows
                .iter()
                .find(|r| r.id == self.state.current)
        {
            if let Some(media) = r.remote.clone() {
                self.info_work(move || Update::Art(generation, media.cover().unwrap_or_default()));
                return;
            }
            let path = r.track.path.clone();
            self.info_work(move || Update::Art(generation, cover(&path, read(&path).cover)));
        }
    }
    pub fn info_update(&mut self, update: Update) {
        match update {
            Update::Art(generation, data) => {
                if generation == self.art_generation {
                    unsafe { desktop_art(false, data.as_ptr(), data.len()) }
                }
            }

            Update::Saved(path, title, artist) => {
                if labels(
                    &mut self.view.editor.list.rows,
                    &path,
                    None,
                    &title,
                    &artist,
                ) {
                    self.changed(false);
                }
                self.refresh_tags(path);
                self.album_art(false);
            }
            Update::Open(mut d) => {
                while let Some(code) = d.show() {
                    match code {
                        1 => {
                            if let Some(path) = rfd::FileDialog::new()
                                .add_filter("Album cover", &["png", "jpg", "jpeg"])
                                .pick_file()
                            {
                                self.info_work(move || {
                                    match tag_edit::image_bytes(&path) {
                                        Ok(bytes)
                                            if unsafe {
                                                desktop_valid_image(bytes.as_ptr(), bytes.len())
                                            } =>
                                        {
                                            d.cover = bytes;
                                            d.embedded = true;
                                            d.edit.as_mut().unwrap().artwork =
                                                Some(d.cover.clone());
                                        }
                                        Ok(_) => d.details = "Cannot decode this picture.".into(),
                                        Err(e) => d.details = e.to_string(),
                                    }
                                    Update::Open(d)
                                });
                                return;
                            }
                        }
                        2 => {
                            d.cover.clear();
                            d.embedded = false;
                            d.edit.as_mut().unwrap().artwork = Some(vec![]);
                        }
                        3 => {
                            let ext = if d.cover.starts_with(b"\x89PNG") {
                                "png"
                            } else {
                                "jpg"
                            };
                            if let Some(path) = rfd::FileDialog::new()
                                .set_file_name(format!("cover.{ext}"))
                                .save_file()
                            {
                                self.info_work(move || {
                                    if let Err(e) = export(&path, &d.cover) {
                                        d.details = e.to_string();
                                    }
                                    Update::Open(d)
                                });
                                return;
                            }
                        }
                        4 => {
                            labels(
                                &mut self.view.editor.list.rows,
                                &d.path,
                                d.id,
                                &d.values[0],
                                &d.values[1],
                            );
                            self.changed(false);
                            return;
                        }
                        5 => {
                            if !profile::confirm(format!(
                                "Write tags and artwork to {}? This updates every copy of the track in this playlist.",
                                d.path.display()
                            )) {
                                continue;
                            }
                            self.info_work(move || {
                                let edit = d.edit.as_mut().unwrap();
                                edit.values = d.values.clone();
                                if let Err(e) = edit.save(|tmp| verify(&d.path, tmp)) {
                                    d.details = e.to_string();
                                    return Update::Open(d);
                                }
                                let (title, artist) = read(&d.path).title_artist();
                                Update::Saved(d.path, title, artist)
                            });
                            return;
                        }
                        _ => return,
                    }
                }
            }
        }
    }
}

fn export(path: &Path, bytes: &[u8]) -> Result<(), Box<dyn Error>> {
    use std::io::Write;
    let mut tmp = tempfile::NamedTempFile::new_in(path.parent().ok_or("Missing folder")?)?;
    tmp.write_all(bytes)?;
    tmp.as_file().sync_all()?;
    tmp.persist_noclobber(path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    fn fixture(ext: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../scripts/fixtures/tone.{ext}"))
    }
    fn png() -> Vec<u8> {
        let mut buf = std::io::Cursor::new(vec![]);
        image::RgbaImage::new(4, 4)
            .write_to(&mut buf, image::ImageFormat::Png)
            .unwrap();
        buf.into_inner()
    }
    #[test]
    fn artwork_and_fields() -> Result<(), Box<dyn Error>> {
        let dir = tempfile::tempdir()?;
        let picture = png();
        let folder = [picture.as_slice(), &[0]].concat();
        fs::write(dir.path().join("Cover.PNG"), &folder)?;
        for ext in ["mp3", "flac", "m4a", "ogg", "opus"] {
            let path = dir.path().join(format!("song.{ext}"));
            fs::copy(fixture(ext), &path)?;
            let mut edit = Edit::open(&path)?;
            for (index, text) in [
                (0, "Весна"),
                (1, "Artist"),
                (2, "Album"),
                (4, "2025"),
                (5, "4"),
                (6, "12"),
                (9, "Rock"),
                (11, "Comment"),
            ] {
                edit.values[index] = text.into();
            }
            edit.artwork = Some(picture.clone());
            edit.save(|tmp| verify(&path, tmp))
                .unwrap_or_else(|e| panic!("{ext}: {e}"));
            let dialog = Dialog::open(path.clone(), None);
            assert_eq!(dialog.values, edit.values, "{ext}");
            assert_eq!(dialog.cover, picture, "{ext}");
            assert!(dialog.embedded);
            let mut next = dialog.edit.unwrap();
            next.values[2] = "Second".into();
            next.save(|tmp| verify(&path, tmp))?;
            assert_eq!(read(&path).cover, picture);
            let mut remove = Edit::open(&path)?;
            remove.artwork = Some(vec![]);
            remove.save(|tmp| verify(&path, tmp))?;
            assert_eq!(Dialog::open(path, None).cover, folder);
        }
        Ok(())
    }
    #[test]
    fn failed_verification_and_conflicts_keep_original() -> Result<(), Box<dyn Error>> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("song.flac");
        fs::copy(fixture("flac"), &path)?;
        let original = fs::read(&path)?;
        let mut edit = Edit::open(&path)?;
        edit.values[0] = "Edited".into();
        assert!(edit.save(|_| Err("Rejected audio".into())).is_err());
        assert_eq!(original, fs::read(&path)?);
        edit.values[5] = "-1".into();
        assert!(edit.save(|_| Ok(())).is_err());
        assert_eq!(original, fs::read(&path)?);
        edit.values[5] = "1".into();
        fs::write(&path, b"changed elsewhere")?;
        assert!(edit.save(|_| Ok(())).is_err());
        assert_eq!(fs::read(&path)?, b"changed elsewhere");
        Ok(())
    }

    #[test]
    fn queue_edits_preserve_ids_and_cue_titles() -> Result<(), Box<dyn Error>> {
        let path = fixture("flac");
        let mut items = list::load(vec![path.clone(), path.clone(), path.clone()])?;
        Arc::make_mut(&mut items[2]).track.start = 1.;
        let mut rows: list::Rows = items.into();
        let original = rows.clone();
        labels(&mut rows, &path, Some(original[0].id), "Private", "One");
        assert_ne!(rows[1].track.title, "Private");
        labels(&mut rows, &path, None, "Shared", "Two");
        assert_eq!(rows[0].label(), rows[1].label());
        assert_eq!(rows[2].track.title, original[2].track.title);
        assert!(rows.iter().zip(original.iter()).all(|(a, b)| a.id == b.id));
        Ok(())
    }
    #[test]
    fn preserve_unknown_id3_frame() -> Result<(), Box<dyn Error>> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("opaque.mp3");
        let original = fs::read(fixture("mp3"))?;
        let start = if original.starts_with(b"ID3") {
            10 + original[6..10]
                .iter()
                .fold(0usize, |a, b| (a << 7) + *b as usize)
        } else {
            0
        };
        let marker = b"XABC\0\0\0\x06\0\0opaque";
        let mut data = b"ID3\x03\0\0\0\0\0\x10".to_vec();
        data.extend(marker);
        data.extend(&original[start..]);
        fs::write(&path, data)?;
        let mut edit = Edit::open(&path)?;
        edit.values[0] = "Test".into();
        edit.save(|tmp| verify(&path, tmp))?;
        assert!(fs::read(path)?.windows(marker.len()).any(|w| w == marker));
        Ok(())
    }
}
