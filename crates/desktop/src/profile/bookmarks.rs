use super::*;
use crate::list;
use std::{collections::HashSet, io::Read, sync::Arc};
use url::Url;
use uuid::Uuid;
use yarixamp_core::{
    bookmarks::{Bookmark, Candidate, Edit},
    playback, playlist,
};

const LIMIT: u64 = 32 * 1024 * 1024;

fn read<T: serde::de::DeserializeOwned>(path: &Path) -> Result<T> {
    let file = fs::File::open(path)?;
    if !file.metadata()?.is_file() {
        return Err("Expected a regular JSON file".into());
    }
    let mut bytes = Vec::new();
    file.take(LIMIT + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > LIMIT {
        return Err("JSON exceeds 32 MiB".into());
    }
    Ok(serde_json::from_slice(&bytes)?)
}

fn bookmark_row(b: &Bookmark) -> Result<Arc<Row>> {
    let url = Url::parse(&b.url)?;
    if !b.url.starts_with("file:///")
        || b.url.starts_with("file:////")
        || url.query().is_some()
        || url
            .fragment()
            .is_some_and(|f| !f.starts_with("t=") && !f.starts_with("track="))
    {
        return Err("Expected a local track or CUE segment".into());
    }
    let entry = playlist::Entry {
        location: b.url.clone(),
        ..Default::default()
    };
    let (file, start, end) = playback::media_range(&entry)?;
    let path = playback::local_path(file)?;
    if !path.is_absolute()
        || path.as_os_str().as_encoded_bytes().contains(&0)
        || !path.extension().is_some_and(|e| {
            list::extensions()
                .iter()
                .any(|ext| e.eq_ignore_ascii_case(ext))
        })
    {
        return Err("Unsupported local audio file".into());
    }
    let title = if b.title.is_empty() {
        path.file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned()
    } else {
        b.title.clone()
    };
    let duration = end.map_or(0., |to| to - start);
    Ok(Arc::new(Row {
        song: playback::song_number(&b.url)?,
        #[cfg(target_os = "macos")]
        remote: None,
        id: list::next_id(),
        track: playback::Track {
            path,
            title,
            artist: String::new(),
            start,
            end,
        },
        duration: if (0.0..playlist::MAX_SECONDS).contains(&duration) {
            duration
        } else {
            0.
        },
    }))
}

fn candidate(row: &Row, id: String) -> Result<Candidate> {
    Ok(Candidate {
        bookmark: Bookmark {
            id,
            url: row.location()?,
            title: String::new(),
        },
        display: row.label(),
    })
}

pub(crate) fn public_station(value: &str) -> bool {
    value.len() <= 8192
        && Url::parse(value).is_ok_and(|url| {
            matches!(url.scheme(), "http" | "https")
                && url.host().is_some()
                && url.username().is_empty()
                && url.password().is_none()
                && url.query().is_none()
                && url.fragment().is_none()
                && url.as_str() == value
        })
}

fn validate_mark(b: &Bookmark) -> Result<()> {
    if b.url.starts_with("file:") {
        bookmark_row(b)?;
    } else {
        if !public_station(&b.url) {
            return Err(
                "Use a public station URL without credentials, query or fragment for bookmarks."
                    .into(),
            );
        }
    }
    Ok(())
}

impl Profile {
    pub(super) fn bookmarks(&self) -> Result<Vec<Bookmark>> {
        let path = self.dir.join("bookmarks.json");
        if !path.try_exists()? {
            return Ok(vec![]);
        }
        let mut items: Vec<Bookmark> = read(&path)?;
        let mut ids = HashSet::new();
        for b in &mut items {
            if !ids.insert(Uuid::parse_str(&b.id)?) {
                return Err("Duplicate bookmark ID".into());
            }
            if let Some(relative) = b.url.strip_prefix("./") {
                let base = self.base().ok_or("Missing portable root")?;
                let url = Url::from_directory_path(base)
                    .map_err(|_| "Invalid root")?
                    .join(relative)?;
                if !playback::local_path(url.as_str())?.starts_with(base) {
                    return Err("Invalid portable bookmark".into());
                }
                b.url = url.into();
            }
            validate_mark(b)?;
        }
        Ok(items)
    }

    fn edit(&self, current: &[Bookmark], edit: Edit) -> Result<Vec<Bookmark>> {
        if self.bookmarks()? != current {
            return Err("Bookmarks changed on disk. Reopen the player.".into());
        }
        let mut next = current.to_vec();
        edit.apply(&mut next);
        for b in &next {
            validate_mark(b)?;
        }
        let mut stored = next.clone();
        if let Some(base) = self.base() {
            let root = Url::from_directory_path(base).map_err(|_| "Invalid portable root")?;
            for b in &mut stored {
                if let Some(relative) = b.url.strip_prefix(root.as_str()) {
                    b.url = format!("./{relative}");
                }
            }
        }
        let bytes = serde_json::to_vec(&stored)?;
        if bytes.len() as u64 > LIMIT {
            return Err("Bookmarks exceed 32 MiB".into());
        }
        write(&self.dir.join("bookmarks.json"), &bytes)?;
        Ok(next)
    }
}

pub(crate) fn confirm(message: impl Into<String>) -> bool {
    rfd::MessageDialog::new()
        .set_title("YarixAmp")
        .set_description(message)
        .set_buttons(rfd::MessageButtons::YesNo)
        .show()
        == rfd::MessageDialogResult::Yes
}

impl App {
    fn edit_marks(&mut self, edit: Edit) -> Result<()> {
        self.view.bookmarks = self
            .profile
            .as_ref()
            .ok_or("Bookmarks require a writable profile")?
            .edit(&self.view.bookmarks, edit)?;
        Ok(())
    }

    pub fn bookmark(&mut self, selection: bool) -> Result<()> {
        let list = &self.view.editor.list;
        let mut items = vec![];
        if !selection && let Some((url, name)) = &self.state.station {
            let bookmark = Bookmark {
                id: Uuid::new_v4().to_string(),
                title: name.clone(),
                url: url.to_string(),
            };
            validate_mark(&bookmark)?;
            items.push(Candidate {
                bookmark,
                display: String::new(),
            });
        } else {
            for (i, row) in list.rows.iter().enumerate() {
                let include = if selection {
                    list.selected[i] != 0
                } else {
                    row.id == self.state.current
                };
                if include {
                    items.push(candidate(row, Uuid::new_v4().to_string())?);
                }
            }
        }
        if items.is_empty() {
            return Err("Choose a track first.".into());
        }
        let old = self.view.bookmarks.len();
        self.edit_marks(Edit::Add(items))?;
        if old == self.view.bookmarks.len() {
            warn("Already bookmarked.");
        }
        Ok(())
    }

    pub fn play_mark(&mut self, index: usize, play: bool) -> Result<()> {
        if self.view.editor.busy {
            return Err("Wait for the current import.".into());
        }
        let b = &self.view.bookmarks[index];
        if !b.url.starts_with("file:") {
            #[cfg(target_os = "macos")]
            {
                self.open_radio(&b.url);
                return Ok(());
            }
            #[cfg(not(target_os = "macos"))]
            return Err("Radio playback is available on macOS.".into());
        }
        let row = bookmark_row(b)?;
        if !row.track.path.is_file() {
            return Err("The bookmarked file is unavailable.".into());
        }
        let list = &self.view.editor.list;
        if play
            && let Some(i) = list.rows.iter().position(|r| {
                r.song == row.song
                    && r.track.path == row.track.path
                    && r.track.start == row.track.start
                    && r.track.end == row.track.end
            })
        {
            self.send(Command::Select(i));
        } else {
            let i = list.rows.len();
            self.imported(Ok(vec![row]), false);
            if play {
                self.send(Command::Select(i));
            }
        }
        Ok(())
    }

    pub fn rename_mark(&mut self, index: usize, title: String) -> Result<()> {
        let mut b = self.view.bookmarks[index].clone();
        b.title = title;
        self.edit_marks(Edit::Update(b))
    }

    pub fn remove_mark(&mut self, index: usize) -> Result<()> {
        let b = &self.view.bookmarks[index];
        if confirm(format!("Remove bookmark “{}”?", b.title)) {
            self.edit_marks(Edit::Remove([b.id.clone()].into()))?;
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn song_bookmark_round_trip() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("Name#track=3.flac");
        let file = Url::from_file_path(&path).unwrap();
        let mut b = Bookmark {
            id: Uuid::new_v4().to_string(),
            url: format!("{file}#track=2"),
            title: "Second".into(),
        };
        let row = bookmark_row(&b)?;
        assert_eq!(row.song.unwrap().get(), 2);
        assert_eq!(row.track.path, path);
        assert_eq!(candidate(&row, b.id.clone())?.bookmark.url, b.url);
        for n in ["0", "-1", "65536", "1#t=3", "x"] {
            b.url = format!("{file}#track={n}");
            assert!(bookmark_row(&b).is_err())
        }
        Ok(())
    }

    #[test]
    fn local_queue_and_bookmarks_survive_relocation() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let root = dir.path().join("source");
        fs::create_dir(&root)?;
        let profile = Profile::open(&root.join("player"), true)?;
        let url = format!(
            "{}#t=3.5,12",
            Url::from_file_path(root.join("Рок #1.flac")).unwrap()
        );
        let id = Uuid::new_v4().to_string();
        let bookmark = Bookmark {
            id: id.clone(),
            url,
            title: "Рок".into(),
        };
        let items = profile.edit(
            &[],
            Edit::Add(vec![Candidate {
                bookmark,
                display: "Рок".into(),
            }]),
        )?;
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].id, id);
        let row = bookmark_row(&items[0])?;
        assert_eq!((row.track.start, row.duration), (3.5, 8.5));
        assert_eq!(row.track.title, "Рок");
        let mut renamed = items[0].clone();
        renamed.title = "Changed".into();
        profile.edit(&items, Edit::Update(renamed))?;
        drop(profile);
        let moved = dir.path().join("moved");
        fs::rename(root, &moved)?;
        let profile = Profile::open(&moved.join("player"), true)?;
        let items = profile.bookmarks()?;
        assert_eq!(items[0].title, "Changed");
        assert_eq!(
            bookmark_row(&items[0])?.track.path,
            moved.join("Рок #1.flac")
        );
        assert!(profile.edit(&items, Edit::Remove([id].into()))?.is_empty());
        let path = profile.dir.join("bookmarks.json");
        fs::write(&path, "bad")?;
        assert!(profile.edit(&[], Edit::Add(vec![])).is_err());
        assert_eq!(fs::read_to_string(path)?, "bad");
        Ok(())
    }
}
#[test]
fn station_bookmarks_stay_offline() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let profile = Profile::open(&dir.path().join("player"), true)?;
    let listener = std::net::TcpListener::bind("127.0.0.1:0")?;
    listener.set_nonblocking(true)?;
    let url = format!("http://{}/radio", listener.local_addr()?);

    let station = |url| Bookmark {
        id: Uuid::new_v4().to_string(),
        title: "FM".into(),
        url,
    };
    assert!(validate_mark(&station(format!("{url}?token=secret"))).is_err());
    assert!(validate_mark(&station("https://user:pass@example.org/live".into())).is_err());
    let add = vec![Candidate {
        bookmark: station(url.clone()),
        display: "FM".into(),
    }];
    let saved = profile.edit(&[], Edit::Add(add))?;
    assert_eq!(saved, profile.bookmarks()?);
    assert_eq!(saved[0].url, url);
    assert_eq!(
        listener.accept().unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );
    Ok(())
}

#[cfg(target_os = "macos")]
#[derive(serde::Deserialize)]
struct Choice {
    action: u8,
    indices: Vec<usize>,
    title: Option<String>,
    url: Option<String>,
}

#[cfg(target_os = "macos")]
fn updated(items: &[Bookmark], index: usize, title: &str, location: &str) -> Result<Bookmark> {
    let mut b = items[index].clone();
    let location = location.trim();
    if title.trim().is_empty()
        || title.len() > 4096
        || title.contains(char::is_control)
        || location.contains(char::is_control)
    {
        return Err("Enter a title and a valid location.".into());
    }
    b.title = title.trim().into();
    b.url = if location.starts_with('/') {
        Url::from_file_path(playback::local_path(location)?)
            .map_err(|_| "Invalid file path")?
            .into()
    } else {
        Url::parse(location)?.into()
    };
    validate_mark(&b)?;
    if items.iter().any(|x| x.id != b.id && x.url == b.url) {
        return Err("Already bookmarked.".into());
    }
    Ok(b)
}

#[cfg(target_os = "macos")]
impl App {
    pub fn manage_bookmarks(&mut self) {
        self.view.menu = None;
        if let Err(e) = self.choose_marks() {
            warn(e)
        }
        self.redraw();
    }
    fn choose_marks(&mut self) -> Result<()> {
        unsafe extern "C" {
            fn desktop_marks(input: *const std::ffi::c_char) -> *mut std::ffi::c_char;
        }
        let items = &self.view.bookmarks;
        if items.is_empty() {
            return Err("No bookmarks yet. Use Command-B to bookmark the current track.".into());
        }
        let Some(choice): Option<Choice> =
            crate::macos::prompt(&serde_json::to_string(items)?, desktop_marks)?
        else {
            return Ok(());
        };
        let selected = choice
            .indices
            .iter()
            .map(|&i| items.get(i).ok_or("Unknown bookmark"))
            .collect::<std::result::Result<Vec<_>, _>>()?;
        let Some(first) = selected.first() else {
            return Ok(());
        };
        match choice.action {
            0 | 1 => {
                if self.view.editor.busy {
                    return Err("Wait for the current import.".into());
                }
                if selected.iter().any(|b| !b.url.starts_with("file:")) {
                    if selected.len() != 1 || choice.action != 0 {
                        return Err(
                            "Open one radio station at a time. Stations cannot be queued.".into(),
                        );
                    }
                    self.open_radio(&first.url);
                    return Ok(());
                }
                let rows = selected
                    .into_iter()
                    .map(|b| {
                        let row = bookmark_row(b)?;
                        if !row.track.path.is_file() {
                            return Err(format!("Unavailable: {}", b.title).into());
                        }
                        Ok(row)
                    })
                    .collect::<Result<Vec<_>>>()?;
                self.imported(Ok(rows), choice.action == 0)
            }
            2 if selected.len() == 1 => {
                let b = updated(
                    items,
                    choice.indices[0],
                    &choice.title.ok_or("Missing title")?,
                    &choice.url.ok_or("Missing location")?,
                )?;
                self.edit_marks(Edit::Update(b))?
            }
            3 if confirm(format!(
                "Remove {} bookmark(s)? Media files will be kept.",
                selected.len()
            )) =>
            {
                self.edit_marks(Edit::Remove(
                    selected.into_iter().map(|b| b.id.clone()).collect(),
                ))?
            }
            _ => {}
        }
        Ok(())
    }
}

#[cfg(target_os = "macos")]
#[test]
fn edit_location_keeps_identity_and_rejects_private_urls() {
    let items = [
        Bookmark {
            id: "a".into(),
            url: "file:///a.wav".into(),
            title: "A".into(),
        },
        Bookmark {
            id: "b".into(),
            url: "file:///b.wav".into(),
            title: "B".into(),
        },
    ];
    let b = updated(&items, 0, " New ", "/tmp/音 #1.wav").unwrap();
    assert_eq!(b.id, "a");
    assert_eq!(b.title, "New");
    assert!(b.url.contains("%23"));
    for bad in [
        "/b.wav",
        "https://user:secret@example.org/",
        "https://example.org/?token=s",
        "file://other/a.wav",
        "/tmp/no.txt",
    ] {
        assert!(updated(&items, 0, "New", bad).is_err(), "{bad}");
    }
}
