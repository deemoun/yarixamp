use super::*;
use crate::{Panel, View};
use image::RgbImage;
use std::{
    io::Cursor,
    sync::{Arc, OnceLock},
};

#[derive(Clone, Default)]
pub enum Mode {
    #[default]
    Installed,
    Classic,
    Modern(Arc<OnceLock<Vec<Row>>>),
}
impl Mode {
    pub fn online(&self) -> bool {
        !matches!(self, Self::Installed)
    }
}

pub const PAGE: usize = 6;
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

#[derive(Clone)]
pub struct Entry {
    pub name: String,
    pub path: Option<PathBuf>,
    pub id: Option<String>,
    pub wal: Option<Arc<OnceLock<Vec<u8>>>>,
}

impl Entry {
    pub fn removable(&self) -> bool {
        self.id.is_none() && self.path.as_deref().is_some_and(download_name)
    }
    pub fn installed(&self) -> bool {
        self.id.is_none()
            || self
                .path
                .as_ref()
                .is_some_and(|p| !p.is_symlink() && p.is_file())
    }

    pub fn preview(&self) -> Option<RgbImage> {
        if let (Some(id), Some(cache)) = (&self.id, &self.wal) {
            if !self.installed() {
                if let Some(bytes) = cache.get() {
                    return Some(render(Canvas::new(skin::load_wal(bytes)?)));
                }
                let bytes = download::bounded(
                    &format!("https://r2.webampskins.org/skins/{id}.wal"),
                    8 << 20,
                )
                .ok()?;
                let skin = skin::load_wal(&bytes)?;
                cache.set(bytes).ok()?;
                return Some(render(Canvas::new(skin)));
            }
        } else if let Some(id) = &self.id {
            let bytes = download::bounded(
                &format!("https://r2.webampskins.org/screenshots/{id}.png"),
                1 << 20,
            )
            .ok()?;
            return decode_preview(&bytes);
        }
        let base = skin::load_wsz(include_bytes!("../../../../resources/Afterglow.wsz"))?;
        let mut canvas = Canvas::new(base);
        if !canvas.select(self.path.as_deref()) {
            return None;
        }
        Some(render(canvas))
    }
}

fn render(mut canvas: Canvas) -> RgbImage {
    let d = canvas.scale();
    let view = View {
        modern: canvas.modern(),
        ..Default::default()
    };
    let w = view.size(Panel::Main).0;
    let h: usize = crate::view::PANELS
        .into_iter()
        .map(|p| view.size(p).1)
        .sum();
    let mut out = RgbImage::new(w as u32, h as u32);
    let mut top = 0;
    for p in crate::view::PANELS {
        let height = view.size(p).1;
        let frame = canvas.draw(&Default::default(), &view, p);
        for y in 0..height {
            for x in 0..w {
                let [_, r, g, b] = frame[(y * d * w + x) * d].to_be_bytes();
                out.put_pixel(x as u32, (top + y) as u32, image::Rgb([r, g, b]));
            }
        }
        top += height;
    }
    out
}

fn decode_preview(bytes: &[u8]) -> Option<RgbImage> {
    let mut reader = image::ImageReader::with_format(Cursor::new(bytes), image::ImageFormat::Png);
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(550);
    limits.max_image_height = Some(696);
    limits.max_alloc = Some(4 << 20);
    reader.limits(limits);
    Some(reader.decode().ok()?.to_rgb8())
}

#[derive(serde::Deserialize)]
struct Response {
    data: Data,
}
#[derive(serde::Deserialize)]
struct Data {
    search_classic_skins: Vec<Option<Row>>,
}
#[derive(serde::Deserialize)]
pub struct Row {
    md5: String,
    filename: String,
    nsfw: Option<bool>,
}

fn valid_id(id: &str) -> bool {
    id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit())
}

fn parse(dir: &Path, bytes: &[u8]) -> Result<Vec<Entry>> {
    let response: Response =
        serde_json::from_slice(bytes).map_err(|_| "Museum search failed. Try another query.")?;
    let mut entries = vec![];
    for row in response
        .data
        .search_classic_skins
        .into_iter()
        .take(PAGE + 1)
        .flatten()
    {
        if row.nsfw != Some(false) || !valid_id(&row.md5) {
            continue;
        }
        entries.push(entry(dir, &row, false));
    }
    Ok(entries)
}

fn entry(dir: &Path, row: &Row, modern: bool) -> Entry {
    let id = row.md5.to_ascii_lowercase();
    let stem = Path::new(&row.filename)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Skin");
    let name: String = stem
        .chars()
        .take(44)
        .map(|c| {
            if c.is_alphanumeric() || c == '-' {
                c
            } else {
                ' '
            }
        })
        .collect();
    let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
    let name = if name.is_empty() {
        "Skin".to_owned()
    } else {
        name
    };
    let ext = if modern { "wal" } else { "wsz" };
    let path = if !modern && id == CLASSIC {
        dir.join("Classic.wsz")
    } else if modern && id == MODERN {
        dir.join(Path::new(MODERN_FILE).file_name().unwrap())
    } else {
        dir.join(format!("Museum - {name} - {id}.{ext}"))
    };
    Entry {
        name,
        path: Some(path),
        id: Some(id),
        wal: modern.then(Default::default),
    }
}

fn search_url(query: &str, offset: usize) -> String {
    let text = serde_json::to_string(query).unwrap();
    let gql = format!(
        "{{search_classic_skins(first:{},offset:{offset},nsfw:false,query:{text}){{md5 filename nsfw}}}}",
        PAGE + 1
    );
    let mut url = url::Url::parse("https://skins.webamp.org/graphql").unwrap();
    url.query_pairs_mut().append_pair("query", &gql);
    url.into()
}

// Museum full-text search mixes classic and modern results. Filter the WAL index locally.
fn modern_index() -> Result<Vec<Row>> {
    #[derive(serde::Deserialize)]
    struct Batch {
        count: usize,
        nodes: Vec<Option<Row>>,
    }
    #[derive(serde::Deserialize)]
    struct Index {
        data: std::collections::BTreeMap<String, Batch>,
    }
    let mut rows = Vec::new();
    for offset in (0..16000).step_by(4000) {
        let mut gql = String::from("{");
        for i in (offset..offset + 4000).step_by(1000) {
            gql.push_str(&format!(
                "p{i:05}:modern_skins(first:1000,offset:{i}){{count nodes{{md5 filename nsfw}}}} "
            ));
        }
        gql.push('}');
        let mut url = url::Url::parse("https://skins.webamp.org/graphql")?;
        url.query_pairs_mut().append_pair("query", &gql);
        let index: Index = serde_json::from_slice(&download::bounded(url.as_str(), 1 << 20)?)?;
        let count = index.data.values().next().ok_or("Missing WAL index")?.count;
        for batch in index.data.into_values() {
            rows.extend(
                batch
                    .nodes
                    .into_iter()
                    .flatten()
                    .filter(|r| r.nsfw != Some(true) && valid_id(&r.md5)),
            );
        }
        if offset + 4000 >= count {
            return Ok(rows);
        }
    }
    Err("Museum index exceeds the supported size.".into())
}

pub fn page(dir: &Path, mode: &Mode, query: &str, offset: usize) -> Result<Vec<Entry>> {
    if let Mode::Modern(index) = mode {
        if index.get().is_none() {
            let _ = index.set(modern_index()?);
        }
        let query = query.to_lowercase();
        return Ok(index
            .get()
            .unwrap()
            .iter()
            .filter(|r| {
                let filename = r.filename.to_lowercase();
                query.split_whitespace().all(|word| filename.contains(word))
            })
            .skip(offset)
            .take(PAGE + 1)
            .map(|r| entry(dir, r, true))
            .collect());
    }
    if mode.online() {
        return parse(dir, &download::download(&search_url(query, offset))?);
    }
    let query = query.to_lowercase();
    Ok(installed(dir)?
        .into_iter()
        .filter(|e| e.name.to_lowercase().contains(&query))
        .skip(offset)
        .take(PAGE + 1)
        .collect())
}

pub(super) fn download_name(path: &Path) -> bool {
    if path.file_name().is_some_and(|f| f == "Classic.wsz") {
        return true;
    }
    matches!(
        path.extension().and_then(|s| s.to_str()),
        Some("wsz" | "wal")
    ) && path
        .file_stem()
        .and_then(|s| s.to_str())
        .and_then(|s| s.strip_prefix("Museum - "))
        .and_then(|s| s.rsplit_once(" - "))
        .is_some_and(|(name, id)| !name.is_empty() && valid_id(id))
}

pub fn skin_name(path: &Path) -> String {
    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
    stem.strip_prefix("Museum - ")
        .and_then(|s| s.rsplit_once(" - "))
        .filter(|(_, id)| valid_id(id))
        .map_or(stem.as_ref(), |(s, _)| s)
        .to_owned()
}

pub fn installed(dir: &Path) -> Result<Vec<Entry>> {
    let mut entries = vec![Entry {
        name: "Afterglow".into(),
        path: None,
        id: None,
        wal: None,
    }];
    match fs::read_dir(dir) {
        Ok(files) => {
            for file in files {
                let file = file?;
                let path = file.path();
                if !file.file_type()?.is_file() || !crate::is_skin(&path) {
                    continue;
                }
                let name = skin_name(&path);
                entries.push(Entry {
                    name,
                    path: Some(path),
                    id: None,
                    wal: None,
                });
            }
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(e.into()),
    }
    entries[1..].sort_by(|a, b| a.name.cmp(&b.name));
    Ok(entries)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_safe_classic_results_become_local_paths() {
        let dir = Path::new("Skins");
        let response = serde_json::json!({"data":{"search_classic_skins":[
            {"md5":CLASSIC,"filename":"base.wsz","nsfw":false},
            {"md5":"../other","filename":"other.wsz","nsfw":false},
            {"md5":"a".repeat(32),"filename":"../../Aqua?* style.zip","nsfw":false},
            {"md5":"b".repeat(32),"filename":"unknown.wsz","nsfw":null},
            {"md5":"c".repeat(32),"filename":"blocked.wsz","nsfw":true}
        ]}});
        let entries = parse(dir, &serde_json::to_vec(&response).unwrap()).unwrap();
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].path.as_deref(), Some(Path::new(FILE)));
        assert_eq!(entries[1].path.as_ref().unwrap().parent(), Some(dir));
        assert_eq!(entries[1].name, "Aqua style");
        let q = "rock & roll \"海\"";
        let url = url::Url::parse(&search_url(q, 6)).unwrap();
        assert_eq!(url.query_pairs().count(), 1);
        let gql = url.query_pairs().next().unwrap().1;
        assert!(gql.contains("offset:6,nsfw:false"));
        assert!(gql.contains(&serde_json::to_string(q).unwrap()));
        assert!(decode_preview(b"invalid").is_none());
    }

    #[test]
    fn modern_search_uses_cached_names_and_installed_preview_is_offline() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let rows = (0..8)
            .map(|i| Row {
                md5: format!("{i:032x}"),
                filename: format!("../Aqua_Modern_{i}.wal"),
                nsfw: None,
            })
            .collect::<Vec<_>>();
        let mode = Mode::Modern(Arc::new(OnceLock::from(rows)));
        let rows = page(dir, &mode, "modern AQUA", PAGE).unwrap();
        assert_eq!(rows.len(), 2);
        let path = rows[0].path.as_ref().unwrap();
        assert_eq!(path.parent(), Some(dir));
        assert_eq!(path.extension().unwrap(), "wal");
        assert!(!rows[0].installed());
        save(path, b"broken").unwrap();
        assert!(rows[0].installed());
        assert!(rows[0].preview().is_none());
        assert!(save(path, b"replacement").is_err());
        let local = page(dir, &Mode::Installed, "aqua", 0).unwrap();
        assert_eq!(local.len(), 1);
        assert!(local[0].id.is_none());
        assert!(local[0].preview().is_none());
    }

    #[test]
    fn offline_install_and_page() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("Skins");
        let local = page(&dir, &Mode::Installed, "", 0).unwrap();
        assert_eq!(local.len(), 1);
        assert!(local[0].preview().is_some());
        let path = dir.join("Museum - Blue Sky - 0123456789abcdef0123456789abcdef.wsz");
        let serve = crate::download::serve;
        assert!(install(&path, &serve("200 OK", b"not a skin"), None).is_err());
        assert!(!path.exists());
        install(
            &path,
            &serve(
                "200 OK",
                include_bytes!("../../../../resources/Afterglow.wsz"),
            ),
            None,
        )
        .unwrap();
        let blue = page(&dir, &Mode::Installed, "BLUE", 0).unwrap();
        assert_eq!(blue[0].name, "Blue Sky");
        assert!(blue[0].preview().is_some());
        for i in 0..PAGE {
            std::fs::write(dir.join(format!("Skin{i}.wsz")), []).unwrap();
        }
        assert_eq!(page(&dir, &Mode::Installed, "", 0).unwrap().len(), PAGE + 1);
        assert_eq!(page(&dir, &Mode::Installed, "", PAGE).unwrap().len(), 2);
    }
}
