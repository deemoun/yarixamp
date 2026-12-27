use super::*;
use yarixamp_core::tag_edit::Edit;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Proposal {
    file: PathBuf,
    fields: [String; 6],
}
impl Proposal {
    fn valid(&self, rows: &crate::list::Rows) -> bool {
        let mut matches = rows
            .iter()
            .filter(|r| r.local() && r.track.path == self.file);
        self.file.is_absolute()
            && self
                .file
                .extension()
                .and_then(|s| s.to_str())
                .is_some_and(|ext| {
                    matches!(ext.to_ascii_lowercase().as_str(), "mp3" | "flac" | "m4a")
                })
            && matches.next().is_some_and(|r| !r.segment())
            && matches.next().is_none()
            && self.fields[..2].iter().all(|s| !s.trim().is_empty())
            && self
                .fields
                .iter()
                .all(|s| s.chars().count() <= 200 && !s.chars().any(char::is_control))
            && self.fields[3..]
                .iter()
                .all(|s| s.is_empty() || s.parse::<u16>().is_ok_and(|n| n > 0))
    }
    fn save(&self) -> Result<()> {
        let mut edit = Edit::open(&self.file)?;
        for (i, v) in [0, 1, 2, 4, 5, 6].into_iter().zip(&self.fields) {
            if !v.is_empty() {
                edit.values[i] = v.clone();
            }
        }
        let verify = |tmp: &Path| crate::file_info::verify(&self.file, tmp);
        if let Some(mut draft) = edit.id3.clone() {
            draft.v2 = true;
            draft.values = edit.values.clone();
            if draft.v1 {
                let old = draft.tag.clone();
                draft.copy_to_v1();
                draft.tag.comment = old.comment;
                draft.tag.genre_index = old.genre_index;
                if self.fields[2].is_empty() {
                    draft.tag.album = old.album;
                }
                if self.fields[3].is_empty() {
                    draft.tag.year = old.year;
                }
                if self.fields[4].is_empty() {
                    draft.tag.track_number = old.track_number;
                }
            }
            edit.save_id3(&draft, verify)
        } else {
            edit.save(verify)
        }
    }
}
impl App {
    pub(crate) fn tag_results(&mut self, id: Uuid, results: Vec<bool>) {
        if let Some(h) = self
            .plugins
            .entries
            .iter_mut()
            .filter_map(|e| e.host.as_mut())
            .find(|h| h.token == id)
        {
            h.post(json!({"event":"tag_results","saved":results}));
        }
    }
    pub(super) fn review_tags(&mut self, id: Uuid, v: &Value) {
        let Some(h) = self
            .plugins
            .entries
            .iter_mut()
            .filter_map(|e| e.host.as_mut())
            .find(|h| h.token == id)
        else {
            return;
        };
        if !h.api.permissions.review
            || !h
                .api
                .apply
                .take()
                .is_some_and(|t| t.elapsed().as_secs() < 5)
        {
            return h.reject(v, "denied");
        }
        let Ok(items) = serde_json::from_value::<Vec<Proposal>>(v["items"].clone()) else {
            return self.tag_results(id, vec![]);
        };
        let mut seen = std::collections::HashSet::new();
        if !(1..=10).contains(&items.len())
            || !items
                .iter()
                .all(|p| p.valid(&self.view.editor.list.rows) && seen.insert(&p.file))
        {
            return self.tag_results(id, vec![]);
        }
        let mut summary = String::from(
            "Write these plug-in suggestions to your audio files? Empty fields keep their existing values.\nTitle · Artist · Album · Year · Track · Total\n",
        );
        for p in &items {
            summary.push_str(&format!(
                "\n{}\n{}\n",
                p.file.display(),
                p.fields.join(" · ")
            ))
        }
        if !profile::confirm(summary) {
            return self.tag_results(id, vec![]);
        }
        std::thread::spawn(move || {
            let results = items
                .into_iter()
                .map(|p| {
                    if p.save().is_err() {
                        return false;
                    }
                    let [title, artist, ..] = p.fields;
                    macos::dispatch(Message::Info(crate::file_info::Update::Saved(
                        p.file, title, artist,
                    )));
                    true
                })
                .collect();
            macos::dispatch(Message::TagResults(id, results));
        });
    }
}

#[test]
fn review_only_unique_local_files() -> Result<()> {
    let dir = tempfile::tempdir()?;
    for ext in ["mp3", "flac", "m4a"] {
        let file = dir.path().join(format!("edited.{ext}"));
        fs::copy(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join(format!("../../scripts/fixtures/tone.{ext}")),
            &file,
        )?;
        let rows = crate::list::load(vec![file.clone()])?;
        let mut p = Proposal {
            file,
            fields: ["Один раз", "Daft Punk", "Discovery", "2001", "1", "14"].map(str::to_string),
        };
        assert!(p.valid(&rows.clone().into()));
        assert!(!p.valid(&[rows.clone(), rows.clone()].concat().into()));
        p.save()?;
        let edited = Edit::open(&p.file)?;
        for (i, expected) in [0, 1, 2, 4, 5, 6].into_iter().zip(&p.fields) {
            assert_eq!(&edited.values[i], expected, "{ext}")
        }
        p.fields[0].push('\n');
        assert!(!p.valid(&rows.into()));
    }
    Ok(())
}
