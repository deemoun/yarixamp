//! Winamp EQ library v1.1. A record stores the preamp after the ten bands.
use serde::{Deserialize, Serialize};

const HEADER: &[u8] = b"Winamp EQ library file v1.1\x1a!--";
const RECORD: usize = 257 + 11;
const LIMIT: usize = 4096;
pub const MAX_BYTES: usize = HEADER.len() + LIMIT * RECORD;

#[derive(Serialize, Deserialize, Debug, PartialEq, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Preset {
    pub name: String,
    pub preamp_db: f32,
    pub bands_db: [f32; 10],
}

pub const BUILTINS: [(&str, [u8; 10]); 17] = [
    ("Classical", [33, 33, 33, 33, 33, 33, 20, 20, 20, 16]),
    ("Club", [33, 33, 38, 42, 42, 42, 38, 33, 33, 33]),
    ("Dance", [48, 44, 36, 32, 32, 22, 20, 20, 32, 32]),
    ("Full Bass", [48, 48, 48, 42, 35, 25, 18, 15, 14, 14]),
    (
        "Full Bass & Treble",
        [44, 42, 33, 20, 24, 35, 46, 50, 52, 52],
    ),
    ("Full Treble", [16, 16, 16, 25, 37, 50, 58, 58, 58, 60]),
    (
        "Laptop speakers/headphones",
        [40, 50, 41, 26, 28, 35, 40, 48, 53, 56],
    ),
    ("Large hall", [49, 49, 42, 42, 33, 24, 24, 24, 33, 33]),
    ("Live", [24, 33, 39, 41, 42, 42, 39, 37, 37, 36]),
    ("Party", [44, 44, 33, 33, 33, 33, 33, 33, 44, 44]),
    ("Pop", [29, 40, 44, 45, 41, 30, 28, 28, 29, 29]),
    ("Reggae", [33, 33, 31, 22, 33, 43, 43, 33, 33, 33]),
    ("Rock", [45, 40, 23, 19, 26, 39, 47, 50, 50, 50]),
    ("Ska", [28, 24, 25, 31, 39, 42, 47, 48, 50, 48]),
    ("Soft", [40, 35, 30, 28, 30, 39, 46, 48, 50, 52]),
    ("Soft Rock", [39, 39, 36, 31, 25, 23, 26, 31, 37, 47]),
    ("Techno", [45, 42, 33, 23, 24, 33, 45, 48, 48, 47]),
];

fn gain(value: u8) -> f32 {
    let offset = value.min(63) as f32 - 33.;
    offset / if offset <= 0. { 33. } else { 30. } * 12.
}

pub fn builtin((name, values): (&str, [u8; 10])) -> Preset {
    Preset {
        name: name.into(),
        preamp_db: 0.,
        bands_db: values.map(gain),
    }
}

pub fn decode(bytes: &[u8]) -> Option<Vec<Preset>> {
    let (records, rest) = bytes.strip_prefix(HEADER)?.as_chunks::<RECORD>();
    if records.is_empty() || !rest.is_empty() || records.len() > LIMIT {
        return None;
    }
    records
        .iter()
        .map(|row| {
            let raw = row[..257].split(|&b| b == 0).next()?;
            let name = if raw.is_empty() {
                "Preset".into()
            } else {
                String::from_utf8(raw.to_vec())
                    .unwrap_or_else(|_| raw.iter().copied().map(char::from).collect())
            };
            let values = &row[257..];
            if values.iter().any(|&v| v > 64) {
                return None;
            }
            Some(Preset {
                name,
                preamp_db: gain(64 - values[10]),
                bands_db: std::array::from_fn(|i| gain(64 - values[i])),
            })
        })
        .collect()
}

pub fn encode(presets: &[Preset]) -> Option<Vec<u8>> {
    if presets.is_empty() || presets.len() > LIMIT {
        return None;
    }
    let mut bytes = HEADER.to_vec();
    for p in presets {
        let name = &p.name[..p.name.floor_char_boundary(256)];
        if name.contains('\0') {
            return None;
        }
        bytes.extend_from_slice(name.as_bytes());
        bytes.resize(bytes.len() + 257 - name.len(), 0);
        for db in p.bands_db.into_iter().chain([p.preamp_db]) {
            if !db.is_finite() {
                return None;
            }
            let db = db.clamp(-12., 12.);
            let value = if db <= 0. {
                ((db + 12.) / 12. * 33.).round()
            } else {
                33. + (db / 12. * 30.).round()
            };
            bytes.push(64 - value as u8);
        }
    }
    Some(bytes)
}

#[test]
fn eqf_round_trip() {
    let mut presets = BUILTINS.map(builtin);
    presets[0].name = "音".repeat(86);
    presets[0].preamp_db = 12.;
    presets[0].bands_db[0] = -12.;
    let mut bytes = encode(&presets).unwrap();
    assert_eq!(
        &bytes[HEADER.len() + 257..HEADER.len() + RECORD],
        &[64, 31, 31, 31, 31, 31, 44, 44, 44, 48, 1]
    );
    presets[0].name.pop();
    assert_eq!(decode(&bytes).unwrap(), presets);
    assert!(decode(&bytes[1..]).is_none());
    assert!(decode(&bytes[..bytes.len() - 1]).is_none());
    bytes[HEADER.len() + 257] = 255;
    assert!(decode(&bytes).is_none());
}

use std::{
    fs::File,
    io::{self, Read, Write},
    path::Path,
};

pub const USER_FILE: &str = "eq_presets.json";
const JSON_LIMIT: u64 = 4 << 20;

impl Preset {
    pub fn gains(&self) -> [f32; 11] {
        let mut gains = [self.preamp_db; 11];
        gains[1..].copy_from_slice(&self.bands_db);
        gains
    }

    fn valid(&self) -> bool {
        !self.name.trim().is_empty()
            && self.name.len() <= 1024
            && !self.name.contains(char::is_control)
            && self.gains().iter().all(|g| (-12.0..=12.0).contains(g))
    }
}

pub fn load_users(path: &Path) -> io::Result<Vec<Preset>> {
    let mut data = Vec::new();
    File::open(path)?
        .take(JSON_LIMIT + 1)
        .read_to_end(&mut data)?;
    if data.len() as u64 > JSON_LIMIT {
        return Err(io::Error::other("Preset file exceeds 4 MiB"));
    }
    let users: Vec<Preset> = serde_json::from_slice(&data)?;
    if users.len() > LIMIT || !users.iter().all(Preset::valid) {
        return Err(io::Error::other("Invalid equalizer preset library"));
    }
    Ok(users)
}

pub fn users(path: &Path) -> io::Result<Vec<Preset>> {
    match load_users(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
        other => other,
    }
}

pub enum Edit<'a> {
    Save(Preset),
    Delete(&'a str),
    Import(&'a Path),
}

pub fn edit_users(path: &Path, edit: Edit<'_>) -> io::Result<Vec<Preset>> {
    // Refuse to replace an unreadable or malformed library with a partial one.
    let mut users = users(path)?;
    match edit {
        Edit::Save(mut preset) => {
            preset.name = preset.name.trim().to_owned();
            if !preset.valid() {
                return Err(io::Error::other("Invalid preset name or gains"));
            }
            users.retain(|p| p.name != preset.name);
            users.push(preset);
        }
        Edit::Delete(name) => users.retain(|p| p.name != name),
        Edit::Import(source) => {
            let mut names: std::collections::HashSet<_> =
                users.iter().map(|p| p.name.clone()).collect();
            users.extend(
                load_users(source)?
                    .into_iter()
                    .filter(|p| names.insert(p.name.clone())),
            );
        }
    }
    let bytes = serde_json::to_vec(&users)?;
    if users.len() > LIMIT || bytes.len() as u64 > JSON_LIMIT {
        return Err(io::Error::other("Preset library is full"));
    }
    let dir = path
        .parent()
        .ok_or_else(|| io::Error::other("Missing preset directory"))?;
    std::fs::create_dir_all(dir)?;
    let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
    tmp.write_all(&bytes)?;
    tmp.as_file().sync_all()?;
    tmp.persist(path)?;
    Ok(users)
}

pub fn for_genre(genre: &str, users: &[Preset]) -> Option<Preset> {
    let genre = genre.trim().to_lowercase();
    if genre.is_empty() {
        return None;
    }
    // Exact names beat partial matches. On ties prefer the most recently saved preset.
    let mut best = None;
    let mut score = (false, 0);
    for (index, name) in BUILTINS
        .iter()
        .map(|p| p.0)
        .chain(users.iter().map(|p| p.name.as_str()))
        .enumerate()
    {
        let name = name.trim().to_lowercase();
        if name.is_empty() || !(genre.contains(&name) || name.contains(&genre)) {
            continue;
        }
        let rank = (name == genre, name.len().min(genre.len()));
        if rank >= score {
            score = rank;
            best = Some(index);
        }
    }
    best.map(|i| {
        if i < BUILTINS.len() {
            builtin(BUILTINS[i])
        } else {
            users[i - BUILTINS.len()].clone()
        }
    })
}

#[test]
fn named_presets_and_genre_matching() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(USER_FILE);
    let source = dir.path().join("legacy.json");
    let json = br#"[{"name":"Rock","preampDb":2,"bandsDb":[0,1,2,3,4,5,6,7,8,9]}]"#;
    std::fs::write(&source, json).unwrap();
    let mut rock = edit_users(&path, Edit::Import(&source)).unwrap().remove(0);
    assert_eq!(for_genre(" Soft Rock ", &[]).unwrap().name, "Soft Rock");
    assert_eq!(for_genre("alternative rock", &[]).unwrap().name, "Rock");
    assert!(for_genre(" ", &[]).is_none());
    assert!(for_genre("Unknown", &[]).is_none());
    rock.preamp_db = 8.;
    edit_users(&path, Edit::Save(rock.clone())).unwrap();
    let list = edit_users(&path, Edit::Import(&source)).unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(for_genre("ROCK", &list), Some(rock.clone()));
    assert_eq!(std::fs::read(&source).unwrap(), json);
    assert!(edit_users(&path, Edit::Delete("Rock")).unwrap().is_empty());
    std::fs::write(&path, b"broken").unwrap();
    assert!(edit_users(&path, Edit::Save(rock)).is_err());
    assert_eq!(std::fs::read(&path).unwrap(), b"broken");
}
