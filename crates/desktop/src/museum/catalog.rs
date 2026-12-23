use super::*;
use crate::{Panel, View};
use image::RgbImage;
use std::io::Cursor;

pub const PAGE: usize = 6;
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

#[derive(Clone)]
pub struct Entry {
    pub name: String,
    pub path: Option<PathBuf>,
    pub id: Option<String>,
}

impl Entry {
    pub fn installed(&self) -> bool {
        self.id.is_none()
            || self
                .path
                .as_ref()
                .is_some_and(|p| !p.is_symlink() && p.is_file())
    }

    pub fn preview(&self) -> Option<RgbImage> {
        if let Some(id) = &self.id {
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
        let d = canvas.scale();
        let mut out = RgbImage::new(275, 348);
        for (i, p) in [Panel::Main, Panel::Eq, Panel::Playlist]
            .into_iter()
            .enumerate()
        {
            let frame = canvas.draw(&Default::default(), &View::default(), p);
            for y in 0..116 {
                for x in 0..275 {
                    let [_, r, g, b] = frame[(y * d * 275 + x) * d].to_be_bytes();
                    out.put_pixel(x as u32, (i * 116 + y) as u32, image::Rgb([r, g, b]));
                }
            }
        }
        Some(out)
    }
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
struct Row {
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
        let path = if id == CLASSIC {
            dir.join("Classic.wsz")
        } else {
            dir.join(format!("Museum - {name} - {id}.wsz"))
        };
        entries.push(Entry {
            name,
            path: Some(path),
            id: Some(id),
        });
    }
    Ok(entries)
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

pub fn page(dir: &Path, online: bool, query: &str, offset: usize) -> Result<Vec<Entry>> {
    if online {
        return parse(dir, &download::download(&search_url(query, offset))?);
    }
    let mut entries = vec![Entry {
        name: "Afterglow".into(),
        path: None,
        id: None,
    }];
    match fs::read_dir(dir) {
        Ok(files) => {
            for file in files {
                let file = file?;
                let path = file.path();
                if !file.file_type()?.is_file() || !crate::is_skin(&path) {
                    continue;
                }
                let stem = path.file_stem().unwrap().to_string_lossy();
                let name = stem
                    .strip_prefix("Museum - ")
                    .and_then(|s| s.rsplit_once(" - "))
                    .filter(|(_, id)| valid_id(id))
                    .map_or(stem.as_ref(), |(s, _)| s);
                entries.push(Entry {
                    name: name.into(),
                    path: Some(path),
                    id: None,
                });
            }
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(e.into()),
    }
    entries[1..].sort_by(|a, b| a.name.cmp(&b.name));
    let query = query.to_lowercase();
    Ok(entries
        .into_iter()
        .filter(|e| e.name.to_lowercase().contains(&query))
        .skip(offset)
        .take(PAGE + 1)
        .collect())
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
    fn offline_install_and_page() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("Skins");
        let local = page(&dir, false, "", 0).unwrap();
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
        let blue = page(&dir, false, "BLUE", 0).unwrap();
        assert_eq!(blue[0].name, "Blue Sky");
        assert!(blue[0].preview().is_some());
        for i in 0..PAGE {
            std::fs::write(dir.join(format!("Skin{i}.wsz")), []).unwrap();
        }
        assert_eq!(page(&dir, false, "", 0).unwrap().len(), PAGE + 1);
        assert_eq!(page(&dir, false, "", PAGE).unwrap().len(), 2);
    }
}
