//! Playlist snapshots are shared with the playback worker. Row identity survives edits.
#[cfg(any(test, not(target_os = "macos")))]
use std::fs;
use std::{
    io::Write,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
};
use tempfile::NamedTempFile;
use yarixamp_core::{
    library::scan,
    metadata,
    playback::{self, Track},
    playlist::{self, Entry, Format},
    queue,
};

pub type Rows = Arc<Vec<Arc<Row>>>;
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
pub fn next_id() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

#[derive(Clone)]
pub struct AudioInfo {
    stamp: (u64, std::time::SystemTime),
    pub channels: u8,
    pub bitrate: u32,
    pub rate: u32,
    pub genre: String,
}

fn stamp(stat: &std::fs::Metadata) -> Option<(u64, std::time::SystemTime)> {
    Some((stat.len(), stat.modified().ok()?))
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct Row {
    #[serde(skip)]
    pub audio_info: Option<Box<AudioInfo>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub song: Option<std::num::NonZeroU16>,
    #[cfg(target_os = "macos")]
    #[serde(skip)]
    pub remote: Option<Arc<crate::remote::Media>>,
    #[serde(skip, default = "next_id")]
    pub id: u64,
    pub track: Track,
    pub duration: f64,
}
impl Row {
    pub fn new(mut track: Track) -> Self {
        let stat = track.path.metadata().ok().filter(|s| s.is_file());
        let info = stat
            .as_ref()
            .and_then(|_| metadata::read_local(&track.path, false));
        let audio_info = stat
            .as_ref()
            .and_then(stamp)
            .zip(info.as_ref())
            .map(|(stamp, m)| {
                Box::new(AudioInfo {
                    stamp,
                    channels: m.channels,
                    bitrate: m.bitrate,
                    rate: m.sample_rate / 1000,
                    genre: m.genre().to_owned(),
                })
            });
        let info = info.unwrap_or_default();
        if track.title.is_empty() {
            (track.title, track.artist) = info.title_artist();
            if track.title.is_empty() {
                track.title = track
                    .path
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned();
            }
        }
        let duration = (track.end.unwrap_or(info.duration) - track.start).max(0.);
        Self {
            audio_info,
            song: None,
            #[cfg(target_os = "macos")]
            remote: None,
            id: next_id(),
            track,
            duration,
        }
    }
    pub fn cached_audio_info(&self) -> Option<&AudioInfo> {
        let info = self.audio_info.as_deref()?;
        (stamp(&self.track.path.metadata().ok()?)? == info.stamp).then_some(info)
    }
    pub fn local(&self) -> bool {
        #[cfg(target_os = "macos")]
        if self.remote.is_some() {
            return false;
        }
        true
    }
    pub fn label(&self) -> String {
        // Painting a restored or untagged row must never open a media file.
        if self.track.title.is_empty() {
            return self
                .track
                .path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
        }
        self.track.display_name()
    }
    pub fn segment(&self) -> bool {
        self.song.is_some() || self.track.start != 0. || self.track.end.is_some()
    }
    pub fn location(&self) -> Result<String> {
        if !self.local() {
            return Err("Media server tracks are only available in this session.".into());
        }
        let path = std::path::absolute(&self.track.path)?;
        let mut url = url::Url::from_file_path(path).map_err(|_| "Invalid file path")?;
        if let Some(n) = self.song {
            url.set_fragment(Some(&format!("track={n}")));
        } else if self.segment() {
            let end = self.track.end.map(|n| n.to_string()).unwrap_or_default();
            url.set_fragment(Some(&format!("t={},{}", self.track.start, end)));
        }
        Ok(url.into())
    }
}
#[cfg(target_os = "macos")]
pub fn needs_converter(path: &Path) -> bool {
    path.extension().is_some_and(|ext| {
        VIDEO_EXTENSIONS[3..]
            .iter()
            .any(|s| ext.eq_ignore_ascii_case(s))
    })
}
pub fn can_preload(path: &Path) -> bool {
    #[cfg(target_os = "macos")]
    if crate::plugins::decoder::lookup(path).is_some() {
        return false;
    }
    !movie(path)
}
pub fn movie(path: &Path) -> bool {
    path.extension()
        .is_some_and(|ext| VIDEO_EXTENSIONS.iter().any(|s| ext.eq_ignore_ascii_case(s)))
}
pub(crate) const AUDIO_EXTENSIONS: [&str; 17] = [
    "mp3", "wav", "flac", "ogg", "mp2", "m4a", "aac", "aif", "aiff", "opus", "oga", "au", "snd",
    "mid", "midi", "kar", "rmi",
];
pub(crate) const VIDEO_EXTENSIONS: [&str; 6] = ["mp4", "mov", "m4v", "mkv", "avi", "webm"];
pub fn extensions() -> Vec<String> {
    let items = AUDIO_EXTENSIONS
        .into_iter()
        .chain(VIDEO_EXTENSIONS)
        .map(String::from);
    #[cfg(target_os = "macos")]
    let items = items.chain(crate::plugins::decoder::extensions());
    items.collect()
}
pub fn load(paths: Vec<PathBuf>) -> Result<Vec<Arc<Row>>> {
    let mut tracks = vec![];
    let mut push = |t, song| {
        let mut row = Row::new(t);
        row.song = song;
        tracks.push(Arc::new(row));
    };
    for path in paths {
        let name = path.to_str().ok_or("Invalid path")?;
        let local = playback::local_path(name)?;
        if local.is_dir() {
            let mut files = vec![];
            let extensions = extensions().into_iter().collect();
            scan::scan(
                &local,
                &extensions,
                &Default::default(),
                || false,
                |batch| {
                    files.extend(batch.iter().map(|f| f.path.clone()));
                    true
                },
            )?;
            files.sort();
            for file in files {
                playback::visit(&file, &mut push)?;
            }
        } else {
            playback::visit(name, &mut push)?;
        }
    }
    if tracks.is_empty() {
        return Err("No local tracks found".into());
    }
    #[cfg(target_os = "macos")]
    let tracks = crate::plugins::decoder::expand(tracks, None, &crate::offline::helper())?.0;
    Ok(tracks)
}
pub fn export(rows: &Rows, path: &Path, relative: bool) -> Result<()> {
    if rows.iter().any(|r| !r.local()) {
        return Err("Remove session-only media server tracks before exporting.".into());
    }
    let parent = std::path::absolute(path.parent().ok_or("Invalid destination")?)?;

    let format = path
        .extension()
        .and_then(|e| e.to_str())
        .and_then(Format::from_extension)
        .filter(|f| matches!(f, Format::M3u | Format::Pls))
        .ok_or("Choose .m3u, .m3u8 or .pls")?;
    if rows.is_empty() {
        return Err("The playlist is empty".into());
    }
    let entries = rows
        .iter()
        .map(|r| {
            Ok(Entry {
                location: if relative
                    && !r.segment()
                    && let Ok(local) = std::path::absolute(&r.track.path)?.strip_prefix(&parent)
                    && let Some(name) = local.to_str()
                    && name.trim() == name
                    && !name.contains("#t=")
                    && !name.contains(['%', '\n', '\r'])
                {
                    format!("./{name}")
                } else {
                    r.location()?
                },
                title: r.label(),
                duration: r.duration,
                ..Default::default()
            })
        })
        .collect::<Result<Vec<_>>>()?;
    let text = playlist::export(&entries, format, true).ok_or("Invalid playlist data")?;
    let mut tmp = NamedTempFile::new_in(path.parent().ok_or("Invalid destination")?)?;
    tmp.write_all(text.as_bytes())?;
    tmp.as_file().sync_all()?;
    tmp.persist(path)?;
    Ok(())
}

#[cfg(all(test, target_os = "macos"))]
pub fn write_tags(row: &Row) -> Result<()> {
    if row.segment() || movie(&row.track.path) {
        return Err("Read only".into());
    }
    let path = &row.track.path;
    let mut edit = yarixamp_core::tag_edit::Edit::open(path)?;
    edit.values[0] = row.track.title.clone();
    edit.values[1] = row.track.artist.clone();
    edit.save(|tmp| crate::file_info::verify(path, tmp))
}

#[cfg(not(target_os = "macos"))]
pub fn write_tags(row: &Row) -> Result<()> {
    use lofty::{prelude::*, tag::Tag};
    if row.segment() {
        return Err("Edit segment titles in the playlist only".into());
    }
    let path = &row.track.path;
    if movie(path) {
        return Err("Movie tags are read-only".into());
    }
    let stat = fs::symlink_metadata(path)?;
    if !stat.is_file() || stat.permissions().readonly() {
        return Err("Choose a writable regular file".into());
    }
    #[cfg(unix)]
    if std::os::unix::fs::MetadataExt::nlink(&stat) > 1 {
        return Err("Cannot replace a hard-linked file".into());
    }
    let mut tmp = NamedTempFile::new_in(path.parent().ok_or("Missing parent directory")?)?;
    fs::copy(path, tmp.path())?;
    let mut file = lofty::read_from(&mut tmp.reopen()?)?;
    if file.primary_tag().is_none() {
        file.insert_tag(Tag::new(file.primary_tag_type()));
    }
    let tag = file.primary_tag_mut().ok_or("Unsupported tag format")?;
    tag.set_title(row.track.title.clone());
    if row.track.artist.is_empty() {
        tag.remove_artist()
    } else {
        tag.set_artist(row.track.artist.clone())
    }
    tag.save_to(tmp.as_file_mut(), Default::default())?;
    tmp.as_file().sync_all()?;
    let check = lofty::read_from(&mut tmp.reopen()?)?;
    let tags = check.primary_tag().ok_or("Could not verify tags")?;
    if tags.title().as_deref() != Some(&row.track.title)
        || tags.artist().as_deref().unwrap_or_default() != row.track.artist
    {
        return Err("Tag verification failed".into());
    }
    let now = fs::symlink_metadata(path)?;
    if !now.is_file() || stat.modified()? != now.modified()? || stat.len() != now.len() {
        return Err("File changed during edit".into());
    }
    tmp.persist(path)?;
    Ok(())
}

#[derive(Default)]
pub struct List {
    pub rows: Rows,
    pub selected: Vec<u8>,
    pub focus: usize,
    anchor: usize,
}
impl List {
    pub fn insert(&mut self, rows: Vec<Arc<Row>>, replace: bool) {
        if replace {
            *self = Self::default();
        }
        let start = self.rows.len();
        Arc::make_mut(&mut self.rows).extend(rows);
        self.selected.resize(self.rows.len(), 0);
        self.select(start, false, false);
    }
    pub fn select(&mut self, i: usize, extend: bool, toggle: bool) {
        if i >= self.rows.len() {
            return;
        }
        self.focus = i;
        if !toggle {
            self.selected.fill(0);
        }
        if extend {
            self.selected[self.anchor.min(i)..=self.anchor.max(i)].fill(1);
        } else {
            self.anchor = i;
            self.selected[i] ^= 1;
        }
    }
    pub fn apply(&mut self, order: Vec<usize>) {
        let old = self.focus;
        let rows = order.iter().map(|&i| self.rows[i].clone()).collect();
        self.selected = order.iter().map(|&i| self.selected[i]).collect();
        self.rows = Arc::new(rows);
        self.focus = order
            .iter()
            .position(|&i| i == old)
            .or_else(|| self.selected.iter().position(|&s| s != 0))
            .unwrap_or(old.min(order.len().saturating_sub(1)));
        self.anchor = self.focus;
        if !self.selected.contains(&1) {
            self.select(self.focus, false, false);
        }
    }
    pub fn edit(&mut self, action: queue::Edit) {
        if self.selected.contains(&1)
            && let Some(order) = queue::edit(&self.selected, action)
        {
            self.apply(order);
        }
    }
    pub fn sort(&mut self) {
        let keys: Vec<_> = self.rows.iter().map(|r| r.label().to_lowercase()).collect();
        let mut order = vec![0; keys.len()];
        queue::sort(&mut order, |a, b| keys[a].cmp(&keys[b]));
        self.apply(order);
    }
    pub fn dedup(&mut self, current: u64) {
        let keys: Vec<_> = self
            .rows
            .iter()
            .map(|r| {
                format!(
                    "{}\0{}\0{:?}\0{:?}",
                    r.track.path.display(),
                    r.track.start,
                    r.track.end,
                    r.song
                )
            })
            .collect();
        let mut order = queue::unique(&keys);
        if let Some(i) = self.rows.iter().position(|r| r.id == current)
            && let Some(slot) = order.iter_mut().find(|j| keys[**j] == keys[i])
        {
            *slot = i;
        }
        self.apply(order);
    }
    pub fn find(&self, text: &str, start: usize, reverse: bool) -> Option<usize> {
        let query = text.to_lowercase();
        let mut indices = (0..self.rows.len()).map(|n| (n + start) % self.rows.len());
        let matches = |&i: &usize| {
            let r = &self.rows[i];
            let haystack = format!("{} {}", r.label(), r.track.path.display()).to_lowercase();
            query.split_whitespace().all(|word| haystack.contains(word))
        };
        if reverse {
            indices.rfind(matches)
        } else {
            indices.find(matches)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture(ext: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../scripts/fixtures/tone.{ext}"))
    }
    #[test]
    fn movie_formats_and_original_paths() {
        let dir = tempfile::tempdir().unwrap();
        for name in ["A.MKV", "B.avi", "C.mov"] {
            std::fs::write(dir.path().join(name), []).unwrap();
        }
        let rows = load(vec![dir.path().into()]).unwrap();
        assert_eq!(rows.len(), 3);
        for (i, row) in rows.iter().enumerate() {
            assert!(movie(&row.track.path));
            #[cfg(target_os = "macos")]
            assert_eq!(needs_converter(&row.track.path), i < 2);
            #[cfg(not(target_os = "macos"))]
            assert_eq!(
                row.track.path.file_name().unwrap(),
                ["A.MKV", "B.avi", "C.mov"][i]
            );
            assert!(write_tags(row).is_err());
        }
        let file = dir.path().join("movies.m3u");
        export(&rows.into(), &file, true).unwrap();
        let text = std::fs::read_to_string(file).unwrap();
        assert!(text.contains("A.MKV") && text.contains("B.avi"));
    }

    #[test]
    fn cached_audio_info_expires_when_the_file_changes() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("audio.flac");
        fs::copy(fixture("flac"), &path).unwrap();
        let row = load(vec![path.clone()]).unwrap().pop().unwrap();
        assert!(row.cached_audio_info().unwrap().rate > 0);
        fs::write(path, []).unwrap();
        assert!(row.cached_audio_info().is_none());
    }

    #[test]
    fn selection_move_crop_sort_and_dedup() {
        let mut l = List::default();
        l.insert(
            load(
                ["Z.mp3", "a.wav", "b.flac", "Z.mp3", "c.ogg"]
                    .map(PathBuf::from)
                    .into(),
            )
            .unwrap(),
            true,
        );
        let current = l.rows[3].id;
        l.select(1, false, false);
        l.select(2, true, false);
        l.select(4, false, true);
        l.edit(queue::Edit::Move(0));
        assert_eq!(l.selected, [1, 1, 1, 0, 0]);
        assert_eq!(l.rows[0].label(), "a.wav");
        l.dedup(current);
        assert_eq!(l.rows.len(), 4);
        assert_eq!(l.rows[3].id, current);
        l.sort();
        assert_eq!(l.find("FLAC b", 0, false), Some(1));
        assert_eq!(l.find("", 0, true), Some(3));
        assert_eq!(l.find("FLAC b", 1, true), Some(1));
        assert_eq!(l.find("missing", 0, true), None);
        l.edit(queue::Edit::Crop);
        assert_eq!(l.rows.len(), 3);
        l.edit(queue::Edit::Remove);
        assert!(l.rows.is_empty());
        assert_eq!(l.find("", 0, false), None);
    }
    #[test]
    fn folder_and_segment_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let sub = dir.path().join("Диск 1");
        fs::create_dir(&sub).unwrap();
        let path = sub.join("100% #1.flac");
        fs::copy(fixture("flac"), &path).unwrap();
        fs::write(sub.join("skip.txt"), "").unwrap();
        let mut rows = load(vec![dir.path().into()]).unwrap();
        assert_eq!(rows.len(), 1);
        let mut segment = (*rows[0]).clone();
        segment.track.start = 0.25;
        segment.track.end = Some(0.75);
        segment.track.title = "Тест".into();
        rows.push(Arc::new(segment));
        let mut l = List::default();
        l.insert(rows, true);
        l.dedup(0);
        assert_eq!(l.rows.len(), 2);
        for ext in ["m3u", "m3u8", "pls"] {
            let out = dir.path().join(format!("list.{ext}"));
            export(&l.rows, &out, true).unwrap();
            let imported = load(vec![out]).unwrap();
            assert_eq!(imported[0].track.path, path);
            assert_eq!(imported[1].track.path, path);
            assert_eq!(imported[1].track.start, 0.25);
            assert_eq!(imported[1].track.end, Some(0.75));
            assert_eq!(imported[1].label(), l.rows[1].label());
        }
        let original = fs::read(&path).unwrap();
        assert!(export(&l.rows, &path, false).is_err());
        assert!(write_tags(&l.rows[1]).is_err());
        assert_eq!(original, fs::read(path).unwrap());
    }
    #[test]
    fn relative_playlist_survives_relocation() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("old");
        fs::create_dir(&folder).unwrap();
        let path = folder.join("Track 1.flac");
        fs::copy(fixture("flac"), &path).unwrap();
        let rows = Arc::new(load(vec![path]).unwrap());
        export(&rows, &folder.join("test.m3u"), true).unwrap();
        let moved = dir.path().join("moved");
        fs::rename(folder, &moved).unwrap();
        let items = load(vec![moved.join("test.m3u")]).unwrap();
        assert_eq!(items[0].track.path, moved.join("Track 1.flac"));
    }
    #[test]
    fn local_audio_formats() {
        let dir = tempfile::tempdir().unwrap();
        for (name, target) in [
            ("tone.m4a", "Apple Lossless.M4A"),
            ("surround.opus", "Surround.opus"),
            ("tone.aiff", "Track.aif"),
            ("tone.mp2", "Track.mp2"),
            ("tone.opus", "Voice.OPUS"),
            ("tone.opus", "Voice.ogg"),
            ("tone.opus", "Voice.oga"),
            ("tone.au", "Voice.snd"),
            ("tune.mid", "Song.midi"),
            ("tune.mid", "Song.kar"),
            ("tone.au", "Voice.au"),
            ("tune.mid", "Song.mid"),
            ("tune.rmi", "Song.rmi"),
        ] {
            fs::copy(
                fixture("flac").with_file_name(name),
                dir.path().join(target),
            )
            .unwrap();
        }
        let rows = load(vec![dir.path().into()]).unwrap();
        assert_eq!(rows.len(), 13);
        let original = load(vec![fixture("flac")]).unwrap()[0]
            .track
            .decode()
            .unwrap()
            .collect::<Vec<_>>();
        for row in rows {
            if row.track.path.ends_with("Apple Lossless.M4A")
                || row.track.path.ends_with("Track.aif")
            {
                assert!(row.track.decode().unwrap().eq(original.iter().copied()));
            }
            let track = &row.track;
            assert!(!movie(&track.path));
            #[cfg(target_os = "macos")]
            assert!(!needs_converter(&track.path));

            assert!(row.duration > 0.);
            let mut source = track.decode().unwrap();
            let rate = source.sample_rate().get() as f64 * source.channels().get() as f64;
            let pcm = source.by_ref().collect::<Vec<_>>();
            assert!(
                pcm.iter().all(|v| v.is_finite()) && pcm.iter().any(|v| v.abs() > 0.001),
                "{}",
                track.path.display()
            );
            assert!(
                (pcm.len() as f64 / rate - row.duration).abs() < 0.1,
                "{}: {} samples, expected {} s",
                track.path.display(),
                pcm.len(),
                row.duration
            );
            if track.path.file_stem().unwrap() == "Voice" {
                assert_eq!(pcm.len(), rate as usize);
            }
            source
                .try_seek(std::time::Duration::from_millis(250))
                .unwrap();
            let rest = source.by_ref().count();
            assert!(
                ((pcm.len() as f64 - rest as f64) / rate - 0.25).abs() < 0.05,
                "{}: {} of {}",
                track.path.display(),
                rest,
                pcm.len()
            );
            if track.path.ends_with("Voice.OPUS") || track.path.ends_with("Voice.au") {
                source
                    .try_seek(std::time::Duration::from_millis(290))
                    .unwrap();
                assert_eq!(source.count(), (rate as usize * 71) / 100);
            }
        }
        for (name, size) in [
            ("Track.aif", 120),
            ("Voice.au", 64),
            ("Voice.OPUS", 12),
            ("Song.mid", 8),
            ("Song.rmi", 16),
        ] {
            let truncated = dir.path().join(name);
            std::fs::File::options()
                .write(true)
                .open(&truncated)
                .unwrap()
                .set_len(size)
                .unwrap();
            assert!(
                load(vec![truncated]).unwrap()[0].track.decode().is_err(),
                "{name}"
            );
        }
    }

    #[test]
    fn tags_on_disposable_audio() {
        let dir = tempfile::tempdir().unwrap();
        for ext in [
            "flac",
            "mp3",
            "ogg",
            "wav",
            #[cfg(target_os = "macos")]
            "m4a",
            #[cfg(target_os = "macos")]
            "aiff",
            #[cfg(target_os = "macos")]
            "mp2",
            #[cfg(target_os = "macos")]
            "opus",
        ] {
            let path = dir.path().join(format!("copy.{ext}"));
            if ext == "wav" {
                let mut wav=b"RIFF\x24\x01\x00\x00WAVEfmt \x10\x00\x00\x00\x01\x00\x01\x00\x40\x1f\x00\x00\x80\x3e\x00\x00\x02\x00\x10\x00data\x00\x01\x00\x00".to_vec();
                wav.resize(300, 0);
                fs::write(&path, wav).unwrap();
            } else {
                fs::copy(fixture(ext), &path).unwrap();
            }
            let mut row = (*load(vec![path.clone()]).unwrap()[0]).clone();
            let samples: Vec<_> = row.track.decode().unwrap().collect();
            row.track.title = "Песня".into();
            row.track.artist = "Artist".into();
            write_tags(&row).unwrap();
            let edited = load(vec![path]).unwrap();
            assert_eq!(edited[0].label(), "Artist - Песня", "{ext}");
            let after = row.track.decode().unwrap().collect::<Vec<_>>();
            assert_eq!(after.len(), samples.len(), "{ext}");
            assert!(after == samples, "{ext} PCM changed");
        }
    }
}
