use std::{collections::HashMap, fs, io::Read, path::Path};
#[derive(serde::Deserialize)]
pub struct Preset {
    pub id: String,
    pub name: String,
    pub code: [String; 3],
    pub sliders: [i64; 4],
    pub labels: [[String; 3]; 4],
}
fn decode(data: &[u8]) -> String {
    String::from_utf8(data.to_vec())
        .unwrap_or_else(|_| encoding_rs::WINDOWS_1252.decode(data).0.into_owned())
}
impl Preset {
    pub fn reads(&self, key: &str) -> [bool; 4] {
        std::array::from_fn(|i| {
            let name = format!("{key}{}", i + 1);
            self.code.iter().any(|code| {
                code.split(|c: char| !c.is_alphanumeric() && c != '_')
                    .any(|s| s.eq_ignore_ascii_case(&name))
            })
        })
    }
    pub fn parse(path: &Path, data: &[u8]) -> Option<Self> {
        if data.len() > 512 * 1024 {
            return None;
        }
        let text = decode(data);
        let mut section = false;
        let mut map = HashMap::new();
        for line in text.lines().map(str::trim) {
            if line.starts_with('[') {
                section = line.eq_ignore_ascii_case("[sps preset]")
            } else if section && let Some((k, v)) = line.split_once('=') {
                map.insert(k.trim().to_ascii_lowercase(), v);
            }
        }
        if map.is_empty() {
            return None;
        }
        let get = |k: String| map.get(&k).copied().unwrap_or("");
        let number = |k| get(k).trim().parse::<i64>().unwrap_or(0);
        Some(Self {
            id: format!("file:{}", path.file_name()?.to_str()?),
            name: path.file_stem()?.to_str()?.to_owned(),
            sliders: std::array::from_fn(|i| number(format!("slider{}", i + 1)).clamp(0, 1000)),
            labels: std::array::from_fn(|i| {
                std::array::from_fn(|j| get(format!("labels_{i}_{j}")).chars().take(31).collect())
            }),
            code: std::array::from_fn(|i| {
                let size = number(format!("code{i}_size")).clamp(0, 32768) as usize;
                let bytes = get(format!("code{i}_data"))
                    .as_bytes()
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .take(size)
                    .map_while(|pair| {
                        let b = u8::from_str_radix(std::str::from_utf8(pair).ok()?, 16).ok()?;
                        (b != 0).then_some(b)
                    })
                    .collect::<Vec<_>>();
                decode(&bytes)
            }),
        })
    }
    pub fn load(folder: &Path) -> Vec<Self> {
        let mut presets: Vec<Self> = serde_json::from_str(include_str!("presets.json")).unwrap();
        if let Ok(dir) = fs::read_dir(folder) {
            let mut paths: Vec<_> = dir
                .flatten()
                .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
                .map(|e| e.path())
                .filter(|p| {
                    p.extension()
                        .is_some_and(|ext| ext.eq_ignore_ascii_case("sps"))
                })
                .collect();
            paths.sort_by_cached_key(|p| p.to_string_lossy().to_lowercase());
            for path in paths {
                if presets.len() >= 2000 {
                    break;
                }
                let mut data = vec![];
                if let Ok(f) = fs::File::open(&path)
                    && f.take(512 * 1024 + 1).read_to_end(&mut data).is_ok()
                    && let Some(p) = Self::parse(&path, &data)
                {
                    presets.push(p);
                }
            }
        }
        presets
    }
}
