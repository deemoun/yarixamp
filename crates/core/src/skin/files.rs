use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::{BufReader, Read, Seek},
    path::{Path, PathBuf},
};
use zip::ZipArchive;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Kind {
    Classic,
    Modern,
    Description,
}

const MAX_ENTRIES: usize = 4096;
const MAX_ARCHIVE: u64 = 64 << 20;
const MAX_TEXT: u64 = 1 << 20;
const MAX_ASSETS: usize = 96 << 20;
const CONFIG: &[&str] = &["PLEDIT.TXT", "REGION.TXT", "VISCOLOR.TXT", "GENEX.TXT"];

fn walk(dir: &Path, depth: usize, paths: &mut Vec<PathBuf>) -> Option<()> {
    if depth > 16 {
        return None;
    }
    for item in fs::read_dir(dir).ok()? {
        let item = item.ok()?;
        if paths.len() >= MAX_ENTRIES {
            return None;
        }
        if item.file_name().to_string_lossy().starts_with('.') {
            continue;
        }
        let kind = item.file_type().ok()?;
        if kind.is_symlink() {
            continue;
        }
        paths.push(item.path());
        if kind.is_dir() {
            walk(&item.path(), depth + 1, paths)?;
        }
    }
    Some(())
}

pub fn readme(path: &Path) -> Option<Vec<u8>> {
    assets(path, Kind::Description)?.into_values().next()
}

pub(super) fn assets(path: &Path, kind: Kind) -> Option<BTreeMap<String, Vec<u8>>> {
    if path.is_dir() {
        return extract::<File>(Some(path), None, kind);
    }
    let file = File::open(path).ok()?;
    archive(BufReader::new(&file), file.metadata().ok()?.len(), kind)
}

pub(super) fn archive(
    reader: impl Read + Seek,
    size: u64,
    kind: Kind,
) -> Option<BTreeMap<String, Vec<u8>>> {
    if size > MAX_ARCHIVE {
        return None;
    }
    let zip = ZipArchive::new(reader).ok()?;
    if zip.len() > MAX_ENTRIES {
        return None;
    }
    extract(None, Some(zip), kind)
}

fn extract<R: Read + Seek>(
    directory: Option<&Path>,
    mut archive: Option<ZipArchive<R>>,
    kind: Kind,
) -> Option<BTreeMap<String, Vec<u8>>> {
    let description = kind == Kind::Description;
    let modern = kind == Kind::Modern;
    let mut paths = Vec::new();
    if let Some(path) = directory {
        walk(path, 0, &mut paths)?;
    }
    let mut files = Vec::new();
    let mut declared = 0u64;
    for i in 0..archive.as_ref().map_or(paths.len(), ZipArchive::len) {
        let name = if let Some(zip) = &mut archive {
            let file = zip.by_index_data(i).ok()?;
            if file.is_dir() {
                continue;
            }
            if file.is_symlink() || file.enclosed_name().is_none() {
                return None;
            }
            declared = declared.checked_add(file.size())?;
            if declared > MAX_ASSETS as u64 {
                return None;
            }
            file.name().ok()?.replace('\\', "/")
        } else {
            let file = paths.get(i)?;
            if !file.is_file() {
                continue;
            }
            file.strip_prefix(directory?)
                .ok()?
                .to_string_lossy()
                .replace('\\', "/")
        };
        if name.starts_with('/') || name.contains([':', '\0']) || name.split('/').any(|p| p == "..")
        {
            return None;
        }
        if name
            .split('/')
            .any(|p| p.starts_with('.') || p == "__MACOSX")
        {
            continue;
        }
        let (dir, leaf) = name.rsplit_once('/').unwrap_or(("", &name));
        let leaf = leaf.to_ascii_uppercase();
        let Some((stem, ext)) = leaf.rsplit_once('.') else {
            continue;
        };
        let wanted = if modern {
            matches!(ext, "XML" | "PNG" | "BMP")
        } else if description {
            ext == "TXT" && !CONFIG.contains(&leaf.as_str())
        } else {
            match ext {
                "BMP" | "PNG" => super::SHEETS.contains(&stem),
                "TXT" => CONFIG.contains(&leaf.as_str()),
                "CUR" | "ANI" => true,
                _ => false,
            }
        };
        if wanted {
            files.push((dir.to_owned(), leaf, i));
        }
    }
    files.sort();
    let root = files
        .iter()
        .filter(|(_, leaf, _)| {
            matches!(
                leaf.as_str(),
                "MAIN.BMP"
                    | "MAIN.PNG"
                    | "TITLEBAR.BMP"
                    | "TITLEBAR.PNG"
                    | "PLEDIT.BMP"
                    | "PLEDIT.PNG"
                    | "EQMAIN.BMP"
                    | "EQMAIN.PNG"
            )
        })
        .min_by_key(|(dir, leaf, _)| (!dir.is_empty(), !leaf.starts_with("MAIN.")))
        .map_or("", |(dir, _, _)| dir.as_str());
    let mut result = BTreeMap::new();
    let mut remaining = MAX_ASSETS;
    for (dir, leaf, i) in &files {
        if kind == Kind::Classic && dir != root {
            continue;
        }
        let limit = if leaf.ends_with(".TXT") || leaf.ends_with(".XML") {
            MAX_TEXT
        } else {
            32 << 20
        };
        let mut data = Vec::new();
        let amount = if description {
            limit
        } else {
            limit.min(remaining as u64) + 1
        };
        if let Some(zip) = &mut archive {
            let file = zip.by_index(*i).ok()?;
            let expected = file.size();
            file.take(amount).read_to_end(&mut data).ok()?;
            if !description && data.len() as u64 != expected {
                return None;
            }
        } else {
            File::open(&paths[*i])
                .ok()?
                .take(amount)
                .read_to_end(&mut data)
                .ok()?;
        }
        if data.len() as u64 > limit {
            return None;
        }
        remaining = remaining.checked_sub(data.len())?;
        if modern {
            let key = if dir.is_empty() {
                leaf.clone()
            } else {
                format!("{dir}/{leaf}")
            };
            if result.insert(key.to_ascii_lowercase(), data).is_some() {
                return None;
            }
        } else {
            result.entry(leaf.clone()).or_insert(data);
        }
        if description {
            break;
        }
    }
    Some(result)
}
