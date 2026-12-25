//! Keep file reads, staged writes and audio verification off the event loop.
use super::*;
mod batch;
#[cfg(not(target_os = "macos"))]
mod portable;
#[cfg(not(target_os = "macos"))]
pub use portable::PanelState;
#[cfg(target_os = "macos")]
use std::ffi::{CStr, CString, c_char, c_void};
use std::{path::Path, sync::Arc};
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
#[cfg(target_os = "macos")]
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
    BatchDone(batch::Report),
    #[cfg(target_os = "macos")]
    Art(u64, Vec<u8>),
    Open(Box<Dialog>),
    #[cfg(not(target_os = "macos"))]
    Failed(Box<Edit>, String),
    Saved(PathBuf, String, String),
}

pub struct Dialog {
    batch: Option<batch::Batch>,
    path: PathBuf,
    id: Option<u64>,
    edit: Option<Edit>,
    #[cfg(target_os = "macos")]
    id3: Option<tag_edit::Id3Draft>,
    values: Fields,
    details: String,
    cover: Vec<u8>,
    embedded: bool,
}

fn read(path: &Path) -> metadata::Metadata {
    metadata::read_local(path, true).unwrap_or_default()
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
        #[cfg(target_os = "macos")]
        if let Some(row) = &row
            && let Some(media) = &row.remote
        {
            let mut values = Fields::default();
            values[0] = row.track.title.clone();
            values[1] = row.track.artist.clone();
            values[2] = media.album.clone();
            let mut details = vec!["Media server · read only".to_owned()];
            if let Some(v) = media.plugin_info() {
                for (i, key) in [
                    (0, "title"),
                    (1, "artist"),
                    (2, "album"),
                    (4, "year"),
                    (5, "track"),
                    (7, "disc"),
                    (9, "genre"),
                ] {
                    if let Some(s) = v[key].as_str() {
                        values[i] = s.chars().take(500).collect()
                    } else if let Some(n) = v[key].as_u64() {
                        values[i] = n.to_string()
                    }
                }
                if let Some(format) = v["format"].as_str() {
                    details.push(format.chars().take(64).collect())
                }
                for (key, unit) in [
                    ("bitrate", "kbps"),
                    ("sampleRate", "Hz"),
                    ("channels", "channels"),
                    ("size", "bytes"),
                ] {
                    if let Some(n) = v[key].as_u64() {
                        details.push(format!("{n} {unit}"))
                    }
                }
                if let Some(d) = v["duration"].as_f64() {
                    details.push(format!("{d:.1} s"))
                }
                if let Some(path) = v["path"]
                    .as_str()
                    .filter(|s| !s.contains(['?', '#']) && !s.contains("://"))
                {
                    details.push(path.chars().take(500).collect())
                }
            }
            return Self {
                batch: None,
                path: "Media Server".into(),
                id: Some(row.id),
                edit: None,
                id3: None,
                values,
                details: details.join(" · "),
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
        let id3 = edit.as_ref().and_then(|e| e.id3.clone());
        if let Some(draft) = &id3 {
            values = draft.values.clone();
        }
        if edit.is_none() {
            for (i, key) in [
                "TIT2", "TPE1", "TALB", "TPE2", "TYER", "TRCK", "", "TPOS", "", "TCON", "TCOM",
                "COMM", "TCOP", "TENC", "TOPE", "WXXX",
            ]
            .iter()
            .enumerate()
            {
                if key.is_empty() {
                    continue;
                }
                let value = m.text(key);
                if matches!(i, 5 | 7)
                    && let Some((n, total)) = value.split_once('/')
                {
                    values[i] = n.into();
                    values[i + 1] = total.into();
                } else {
                    values[i] = value;
                }
            }
            if let Some(r) = &row {
                values[0] = r.track.title.clone();
                values[1] = r.track.artist.clone();
            }
        }
        let mut details = format!(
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
        if let Some(h) = &m.mpeg {
            details.push_str(&format!(
                "\n{} · {} samples/frame · offset {} · CRC {} · {} · {}",
                h.mode,
                h.samples,
                h.offset,
                if h.crc { "yes" } else { "no" },
                if h.original { "original" } else { "copy" },
                h.emphasis
            ));
        }
        let embedded = !m.cover.is_empty();
        let image = cover(&path, m.cover);
        Self {
            batch: None,
            path,
            id: row.map(|r| r.id),
            edit,
            #[cfg(target_os = "macos")]
            id3,
            values,
            details,
            cover: image,
            embedded,
        }
    }

    #[cfg(target_os = "macos")]
    fn show(&mut self) -> Option<u8> {
        type Reply = Option<(u8, Fields, Option<tag_edit::Id3Draft>, Option<[bool; 16]>)>;
        extern "C" fn reply(context: *mut c_void, json: *const c_char) {
            // AppKit replies synchronously before the modal dialog returns.
            unsafe {
                *context.cast::<Reply>() =
                    serde_json::from_slice(CStr::from_ptr(json).to_bytes()).ok();
            }
        }
        let mut details = self.details.clone();
        if self.embedded {
            details.push_str("\nEmbedded artwork");
        } else if !self.cover.is_empty() {
            details.push_str("\nExternal artwork");
        }
        let input = serde_json::json!({"file":self.path.to_string_lossy(),"names":NAMES,"values":self.values,
            "details":details,"embedded":self.embedded,
            "batch":self.batch.as_ref().map(|b|b.checked),"write":self.edit.is_some() || self.batch.is_some(),"playlist":self.id.is_some(),"id3":self.id3,"genres":self.id3.as_ref().map(|_|&tag_edit::GENRES[..])});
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
        let (code, fields, draft, checked) = result?;
        if let Some(b) = &mut self.batch {
            if code != 5 {
                return None;
            }
            b.checked = checked?;
        }
        if self.id3.is_some() != draft.is_some() {
            return None;
        }
        self.id3 = draft;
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
    fn info_available(&mut self) -> bool {
        #[cfg(not(target_os = "macos"))]
        if let Some(panel) = &self.tags.window {
            panel.display.window.set_minimized(false);
            panel.display.window.focus_window();
            return false;
        }
        #[cfg(not(target_os = "macos"))]
        {
            if self.tags.busy {
                return false;
            }
            self.tags.busy = true;
        }
        true
    }
    pub fn file_info(&mut self, path: PathBuf, row: Option<Arc<list::Row>>) {
        if self.info_available() {
            self.info_work(move || Update::Open(Box::new(Dialog::open(path, row))));
        }
    }
    #[cfg(target_os = "macos")]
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
    #[cfg(target_os = "macos")]
    pub fn info_update(&mut self, update: Update) {
        match update {
            Update::BatchDone(report) => self.batch_done(report),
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
                        6 | 7 => {
                            let Some(tag) = d.id3.as_mut() else { return };
                            if code == 6 {
                                tag.copy_to_v1()
                            } else {
                                tag.copy_to_v2()
                            }
                            d.values = tag.values.clone();
                        }
                        8 => {
                            self.file_info(
                                d.path.clone(),
                                self.view
                                    .editor
                                    .list
                                    .rows
                                    .iter()
                                    .find(|r| Some(r.id) == d.id)
                                    .cloned(),
                            );
                            return;
                        }
                        5 if d.batch.is_some() => {
                            if let Some(work) = d.confirmed_batch() {
                                self.info_work(work);
                                return;
                            }
                        }
                        5 => {
                            let mut removal = String::new();
                            if let Some(tag) = &d.id3
                                && let Some(old) = d.edit.as_ref().and_then(|e| e.id3.as_ref())
                            {
                                if old.v1 && !tag.v1 {
                                    removal.push_str("Remove ID3v1. ");
                                }
                                if old.v2 && !tag.v2 {
                                    removal.push_str("Remove ID3v2 including embedded artwork and all other frames. ");
                                }
                            }
                            if !profile::confirm(format!(
                                "{removal}Write tags and artwork to {}? This updates every copy of the track in this playlist.",
                                d.path.display()
                            )) {
                                continue;
                            }
                            self.info_work(move || {
                                let edit = d.edit.as_mut().unwrap();
                                edit.values = d.values.clone();
                                let check = |tmp: &Path| verify(&d.path, tmp);
                                let saved = match &d.id3 {
                                    Some(tag) => edit.save_id3(tag, check),
                                    None => edit.save(check),
                                };
                                if let Err(e) = saved {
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

#[cfg(target_os = "macos")]
fn export(path: &Path, bytes: &[u8]) -> Result<(), Box<dyn Error>> {
    use std::io::Write;
    let mut tmp = tempfile::NamedTempFile::new_in(path.parent().ok_or("Missing folder")?)?;
    tmp.write_all(bytes)?;
    tmp.as_file().sync_all()?;
    tmp.persist_noclobber(path)?;
    Ok(())
}

#[cfg(test)]
mod tests;
