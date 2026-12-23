use serde::Serialize;
use std::{
    collections::{HashMap, HashSet},
    path::Path,
    sync::Mutex,
    time::UNIX_EPOCH,
};
use walkdir::WalkDir;

fn key(path: &str) -> String {
    // Match Foundation path equality without merging distinct Linux directory entries.
    #[cfg(target_os = "macos")]
    {
        use unicode_normalization::UnicodeNormalization;
        path.nfc().collect()
    }
    #[cfg(not(target_os = "macos"))]
    path.to_owned()
}

pub const BATCH_SIZE: usize = 50;

#[derive(Default)]
pub struct Index(Mutex<HashMap<String, (usize, Option<f64>)>>);

impl Index {
    /// Return the row to replace, or reserve the supplied append position for a new path.
    pub fn upsert(&self, path: &str, modified: Option<f64>, append: usize) -> usize {
        let mut rows = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let row = rows.entry(key(path)).or_insert((append, modified));
        row.1 = modified;
        row.0
    }

    fn changed(&self, path: &str, modified: Option<f64>) -> bool {
        let Some(now) = modified else { return true };
        let rows = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let Some((_, Some(old))) = rows.get(&key(path)) else {
            return true;
        };
        // Foundation and Unix timestamps can differ by a floating-point rounding step.
        (old - now).abs() > 0.0000003
    }
}

#[derive(Serialize, Debug)]
pub struct File {
    pub path: String,
    pub modified: Option<f64>,
    pub changed: bool,
}

pub fn modified(meta: &std::fs::Metadata) -> Option<f64> {
    let time = meta.modified().ok()?;
    let seconds = time
        .duration_since(UNIX_EPOCH)
        .map_or_else(|e| -e.duration().as_secs_f64(), |d| d.as_secs_f64());
    Some(seconds - 978307200.0)
}

fn visible(entry: &walkdir::DirEntry, meta: Option<&std::fs::Metadata>) -> bool {
    if entry.depth() == 0 {
        return true;
    }
    if entry.file_name().as_encoded_bytes().starts_with(b".") {
        return false;
    }
    #[cfg(target_os = "macos")]
    {
        use std::os::macos::fs::MetadataExt;
        if meta.is_some_and(|m| m.st_flags() & 0x8000 != 0) {
            return false;
        }
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if meta.is_some_and(|m| m.file_attributes() & 2 != 0) {
            return false;
        }
    }
    #[cfg(not(any(target_os = "macos", windows)))]
    let _ = meta;
    true
}

/// Skip inaccessible subtrees without dropping previously indexed files.
pub fn scan(
    root: &Path,
    extensions: &HashSet<String>,
    index: &Index,
    cancelled: impl Fn() -> bool,
    mut receive: impl FnMut(&[File]) -> bool,
) -> std::io::Result<()> {
    let mut batch = Vec::with_capacity(BATCH_SIZE);
    let mut walk = WalkDir::new(root).into_iter();
    while let Some(result) = walk.next() {
        if cancelled() {
            return Ok(());
        }
        let entry = match result {
            Ok(entry) => entry,
            Err(e) if e.depth() == 0 => return Err(e.into()),
            Err(_) => continue,
        };
        let meta = entry.metadata().ok();
        if !visible(&entry, meta.as_ref()) {
            if entry.file_type().is_dir() {
                walk.skip_current_dir();
            }
            continue;
        }
        if !entry.file_type().is_file() {
            continue;
        }
        let path = entry.path();
        let Some(ext) = path.extension().and_then(|s| s.to_str()) else {
            continue;
        };
        if !extensions.contains(&ext.to_lowercase()) {
            continue;
        }
        let Some(path) = path.to_str() else { continue };
        let modified = meta.as_ref().and_then(modified);
        batch.push(File {
            path: path.into(),
            modified,
            changed: index.changed(path, modified),
        });
        if batch.len() == BATCH_SIZE {
            if !receive(&batch) {
                return Ok(());
            }
            batch.clear();
        }
    }
    if !batch.is_empty() {
        receive(&batch);
    }
    Ok(())
}

// Permission and I/O errors do not establish that a file is missing.
pub fn missing(path: &Path) -> bool {
    matches!(path.try_exists(), Ok(false))
}
