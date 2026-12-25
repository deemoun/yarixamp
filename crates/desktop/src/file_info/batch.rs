//! Capture the selection before opening the dialog. Keep each file's own tags and stamp.
use super::*;
use std::collections::HashSet;

pub(super) struct Batch {
    edits: Vec<Edit>,
    pub(super) checked: [bool; 16],
    report: Report,
}

#[derive(Default)]
pub struct Report {
    saved: HashSet<PathBuf>,
    title: Option<String>,
    artist: Option<String>,
    skipped: usize,
    failed: usize,
    errors: Vec<String>,
}

impl Report {
    fn error(&mut self, path: &Path, error: impl std::fmt::Display) {
        self.failed += 1;
        if self.errors.len() < 5 {
            self.errors.push(format!("{}: {error}", path.display()));
        }
    }

    fn summary(&self) -> String {
        format!(
            "Updated {} files. Skipped {}. Failed {}.\n{}",
            self.saved.len(),
            self.skipped,
            self.failed,
            self.errors.join("\n")
        )
    }
}

impl Batch {
    fn open(paths: Vec<Option<PathBuf>>) -> Update {
        let mut seen = HashSet::new();
        let mut report = Report::default();
        let mut edits = Vec::new();
        for path in paths {
            let Some(path) = path else {
                report.skipped += 1;
                continue;
            };
            let path = match std::path::absolute(&path) {
                Ok(p) => p,
                Err(e) => {
                    report.error(&path, e);
                    continue;
                }
            };
            if list::movie(&path) || !seen.insert(path.clone()) {
                report.skipped += 1;
                continue;
            }
            match Edit::open(&path) {
                Ok(edit) => edits.push(edit),
                Err(e) => report.error(&path, e),
            }
        }
        if edits.is_empty() {
            return Update::BatchDone(report);
        }
        let details = format!(
            "Only checked fields change. Check an empty field to clear it.\nSkipped {} entries. Could not open {} files.",
            report.skipped, report.failed
        );
        Update::Open(Box::new(Dialog {
            path: format!("Edit tags for {} files", edits.len()).into(),
            batch: Some(Self {
                edits,
                checked: [false; 16],
                report,
            }),
            edit: None,
            id: None,
            #[cfg(target_os = "macos")]
            id3: None,
            values: Fields::default(),
            details,
            cover: vec![],
            embedded: false,
        }))
    }

    fn save(self, values: Fields) -> Report {
        let mut report = self.report;
        report.title = self.checked[0].then(|| values[0].clone());
        report.artist = self.checked[1].then(|| values[1].clone());
        for mut edit in self.edits {
            if let Some(draft) = &edit.id3
                && draft.v1
                && !draft.v2
            {
                edit.values = draft.values.clone();
            }
            let mut changed = false;
            for (i, value) in values.iter().enumerate() {
                if self.checked[i] && edit.values[i] != *value {
                    edit.values[i].clone_from(value);
                    changed = true;
                }
            }
            if !changed {
                report.skipped += 1;
                continue;
            }
            match edit.save(|temp| verify(&edit.path, temp)) {
                Ok(()) => {
                    report.saved.insert(edit.path);
                }
                Err(e) => report.error(&edit.path, e),
            }
        }
        report
    }
}

impl Dialog {
    pub(super) fn confirmed_batch(
        &mut self,
    ) -> Option<impl FnOnce() -> Update + Send + 'static + use<>> {
        let batch = self.batch.as_ref()?;
        let mut changes = vec![];
        for (i, name) in NAMES.iter().enumerate() {
            if batch.checked[i] {
                let value = &self.values[i];
                changes.push(if value.is_empty() {
                    format!("Clear {name}")
                } else {
                    format!("{name}: {}", value.chars().take(64).collect::<String>())
                });
            }
        }
        if changes.is_empty() {
            profile::warn("Select at least one field to change.");
            return None;
        }
        if !profile::confirm(format!(
            "Apply to {} files? Each verified file is saved separately.\n\n{}",
            batch.edits.len(),
            changes.join("\n")
        )) {
            return None;
        }
        let batch = self.batch.take()?;
        let values = std::mem::take(&mut self.values);
        Some(move || Update::BatchDone(batch.save(values)))
    }
}

impl App {
    pub(crate) fn batch_info(&mut self, paths: Vec<Option<PathBuf>>) {
        if self.info_available() {
            self.info_work(move || Batch::open(paths));
        }
    }

    pub(super) fn batch_done(&mut self, report: Report) {
        let summary = report.summary();
        if !report.saved.is_empty() {
            let rows = &mut self.view.editor.list.rows;
            let mut changed = false;
            for row in Arc::make_mut(rows) {
                if !row.local() || row.segment() {
                    continue;
                }
                let Ok(path) = std::path::absolute(&row.track.path) else {
                    continue;
                };
                if report.saved.contains(&path) {
                    let row = Arc::make_mut(row);
                    row.audio_info = None;
                    if let Some(title) = &report.title {
                        row.track.title = if title.is_empty() {
                            path.file_name()
                                .unwrap_or_default()
                                .to_string_lossy()
                                .into_owned()
                        } else {
                            title.clone()
                        };
                    }
                    if let Some(artist) = &report.artist {
                        row.track.artist.clone_from(artist);
                    }
                    changed = true;
                }
            }
            if changed {
                self.changed(false);
            }
            for path in report.saved {
                self.refresh_tags(path);
            }
        }
        profile::warn(summary);
    }
}

#[test]
fn batch_changes_checked_fields_once_and_preserves_conflicts() -> Result<(), Box<dyn Error>> {
    use std::fs;
    let dir = tempfile::tempdir()?;
    let mut paths = vec![];
    for (i, ext) in ["flac", "mp3", "flac"].into_iter().enumerate() {
        let path = dir.path().join(format!("{i}.{ext}"));
        fs::copy(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join(format!("../../scripts/fixtures/tone.{ext}")),
            &path,
        )?;
        let mut edit = Edit::open(&path)?;
        edit.values[0] = format!("Song {i}");
        edit.values[5] = (i + 1).to_string();
        edit.values[11] = "Delete me".into();
        edit.save(|tmp| verify(&path, tmp))?;
        paths.push(path);
    }
    let mut items: Vec<_> = paths.iter().cloned().map(Some).collect();
    items.extend([
        Some(paths[0].clone()),
        None,
        Some(dir.path().join("video.mkv")),
    ]);
    let Update::Open(mut d) = Batch::open(items) else {
        panic!("expected batch")
    };
    fs::write(&paths[2], b"modified by another program")?;
    let mut batch = d.batch.take().unwrap();
    batch.checked[2] = true;
    batch.checked[11] = true;
    d.values[2] = "Альбом".into();
    d.values[0] = "Unchecked".into();
    let report = batch.save(d.values);
    assert_eq!(
        (report.saved.len(), report.failed, report.skipped),
        (2, 1, 3),
        "{}",
        report.summary()
    );
    for (i, path) in paths[..2].iter().enumerate() {
        let edit = Edit::open(path)?;
        assert_eq!(edit.values[0], format!("Song {i}"));
        assert_eq!(edit.values[5], (i + 1).to_string());
        assert_eq!(edit.values[2], "Альбом");
        assert!(edit.values[11].is_empty());
    }
    assert_eq!(fs::read(&paths[2])?, b"modified by another program");
    Ok(())
}
