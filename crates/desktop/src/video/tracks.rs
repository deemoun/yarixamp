use serde::Deserialize;
use std::path::Path;
use yarixamp_core::video::{Cue, subtitles};
#[cfg(target_os = "macos")]
use {
    crate::video::Clip,
    std::ffi::{CString, c_char},
};
#[derive(Default, Deserialize)]
pub struct Choices {
    pub audio: Vec<Choice>,
    pub subtitles: Vec<Choice>,
}
#[derive(Deserialize)]
pub struct Choice {
    pub id: u32,
    pub title: String,
    pub language: String,
    pub name: String,
}
fn primary(tag: &str) -> String {
    let code = tag
        .split(['-', '_'])
        .next()
        .unwrap_or_default()
        .to_lowercase();
    match code.as_str() {
        "rus" => "ru",
        "eng" => "en",
        "fra" | "fre" => "fr",
        "deu" | "ger" => "de",
        "spa" => "es",
        "ita" => "it",
        "por" => "pt",
        "ukr" => "uk",
        "jpn" => "ja",
        "zho" | "chi" => "zh",
        "kor" => "ko",
        "pol" => "pl",
        "und" => "",
        _ => &code,
    }
    .to_owned()
}
pub fn preferred(list: &[Choice], language: &str) -> Option<usize> {
    let code = primary(language);
    if code.is_empty() {
        return None;
    }
    list.iter()
        .position(|t| t.language.eq_ignore_ascii_case(language))
        .or_else(|| list.iter().position(|t| primary(&t.language) == code))
}
impl Choice {
    pub fn sidecar(path: &Path, base: &Path) -> Self {
        let stem = path.file_stem().unwrap_or_default().to_string_lossy();
        let suffix = stem
            .chars()
            .skip(
                base.file_stem()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .chars()
                    .count()
                    + 1,
            )
            .collect::<String>();
        let code = suffix.split('.').next().unwrap_or("");
        let language = if (2..=3).contains(&primary(code).len())
            && code.len() < 32
            && code
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
        {
            code.to_owned()
        } else {
            String::new()
        };
        Self {
            id: 0,
            language,
            name: String::new(),
            title: path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
        }
    }
    pub fn label(&self, i: usize) -> String {
        let title = self.title.trim();
        let name = if self.name.is_empty() {
            &self.language
        } else {
            &self.name
        };
        let label = if title.is_empty() {
            name.to_owned()
        } else if name.is_empty() || title.eq_ignore_ascii_case(name) {
            title.to_owned()
        } else {
            format!("{title} ({name})")
        };
        format!(
            "{}. {}",
            i + 1,
            if label.is_empty() {
                "Track".to_owned()
            } else {
                label
                    .chars()
                    .filter(|c| !c.is_control())
                    .take(128)
                    .collect()
            }
        )
    }
}
impl Choices {
    pub fn subtitle_index(&self, enabled: bool, language: &str) -> usize {
        if !enabled || self.subtitles.is_empty() {
            0
        } else if language.is_empty() {
            1
        } else {
            preferred(&self.subtitles, language).map_or(0, |i| i + 1)
        }
    }

    pub fn sidecars(&mut self, path: &Path) -> Vec<Vec<Cue>> {
        let mut external = vec![];
        let paths = yarixamp_core::video::subtitle_files(path);
        let mut budget = 8 << 20;
        for file in paths {
            use std::io::Read;
            let mut bytes = vec![];
            if let Ok(f) = std::fs::File::open(&file)
                && f.take(budget + 1).read_to_end(&mut bytes).is_ok()
                && bytes.len() as u64 <= budget
            {
                budget -= bytes.len() as u64;
                let cues = subtitles(&bytes);
                if !cues.is_empty() {
                    self.subtitles
                        .insert(external.len(), Choice::sidecar(&file, path));
                    external.push(cues);
                }
            }
        }
        external
    }
}
#[cfg(target_os = "macos")]
unsafe extern "C" {
    fn desktop_movie_choices(audio: bool, json: *const c_char, selected: i32);
}
#[cfg(target_os = "macos")]
pub fn menus(clip: Option<&Clip>, subtitle: usize) {
    for audio in [true, false] {
        let Some(clip) = clip else {
            unsafe {
                desktop_movie_choices(audio, std::ptr::null(), -1);
            }
            continue;
        };
        let (list, selected) = if audio {
            (&clip.choices.audio, clip.index as usize)
        } else {
            (&clip.choices.subtitles, subtitle)
        };
        let mut labels = Vec::new();
        if !audio {
            labels.push("Off".to_owned());
        }
        labels.extend(list.iter().enumerate().map(|(i, t)| t.label(i)));
        let json = CString::new(serde_json::to_string(&labels).unwrap()).unwrap();
        unsafe {
            desktop_movie_choices(audio, json.as_ptr(), selected as i32);
        }
    }
}
#[test]
fn named_tracks() {
    let s = Choice::sidecar(Path::new("Film.ru-RU.srt"), Path::new("Film.mp4"));
    assert!(s.label(0).contains("Film.ru-RU.srt"));
    assert_eq!(preferred(&[s], "rus"), Some(0));
    assert_eq!(preferred(&[], "en"), None);
}
