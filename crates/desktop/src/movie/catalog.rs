use super::*;
use crate::tracks::{Choice, Choices};
use yarixamp_core::video::Cue;

#[derive(Default)]
pub struct Catalog {
    pub choices: Choices,
    cues: Vec<Vec<Cue>>,
}

impl Catalog {
    #[cfg(not(target_os = "macos"))]
    pub(super) fn extended(
        input: Option<&mut Input>,
        path: &Path,
        audio: Vec<(u32, String, String)>,
        subtitles: Vec<(u32, String, String)>,
    ) -> Self {
        let mut catalog = if let Some(input) = input {
            Self::read(input, path)
        } else {
            let mut choices = Choices::default();
            let cues = choices.sidecars(path);
            Self { choices, cues }
        };
        catalog.choices.audio = audio
            .into_iter()
            .map(|(id, title, language)| Choice {
                id,
                title,
                language,
                name: String::new(),
            })
            .collect();
        for (id, title, language) in subtitles {
            catalog.choices.subtitles.push(Choice {
                id: id + 1,
                title,
                language,
                name: String::new(),
            });
            catalog.cues.push(vec![]);
        }
        catalog
    }
    #[cfg(not(target_os = "macos"))]
    pub fn append(&mut self, id: u32, cue: Cue) {
        if let Some(i) = self
            .choices
            .subtitles
            .iter()
            .position(|choice| choice.id == id + 1)
        {
            let list = &mut self.cues[i];
            if let Err(index) = list.binary_search_by(|c| c.start.total_cmp(&cue.start)) {
                list.insert(index, cue);
                if list.len() > 64 {
                    list.remove(if index < 32 { 64 } else { 0 });
                }
            }
        }
    }
    pub(super) fn read(input: &mut Input, path: &Path) -> Self {
        let mut choices = Choices::default();
        let mut cues = choices.sidecars(path);
        let mut budget = 8 << 20;
        for (i, trak) in input.mp4.moov.traks.iter().enumerate().take(256) {
            let media = &trak.mdia;
            let choice = || {
                let lang = &media.mdhd.language;
                let title = media.hdlr.name.trim_matches(char::from(0));
                Choice {
                    id: i as u32,
                    language: if lang != "und"
                        && lang.len() <= 3
                        && lang.bytes().all(|b| b.is_ascii_alphabetic())
                    {
                        lang.clone()
                    } else {
                        String::new()
                    },
                    title: match title {
                        "SoundHandler" | "SubtitleHandler" => String::new(),
                        _ => title.chars().take(128).collect(),
                    },
                    name: String::new(),
                }
            };
            if let re_mp4::StsdBoxContent::Tx3g(_) = &media.minf.stbl.stsd.contents {
                let Some(track) = input.mp4.tracks().get(&trak.tkhd.track_id) else {
                    continue;
                };
                if track.timescale == 0 || track.samples.len() > 100_000 {
                    continue;
                }
                let mut list = vec![];
                for sample in &track.samples {
                    if sample.size > budget
                        || sample.offset > input.len
                        || sample.size > input.len - sample.offset
                    {
                        break;
                    }
                    budget -= sample.size;
                    if sample.size < 3 {
                        continue;
                    }
                    let mut bytes = vec![0; sample.size as usize];
                    if input.file.seek(SeekFrom::Start(sample.offset)).is_err()
                        || input.file.read_exact(&mut bytes).is_err()
                    {
                        break;
                    }
                    let Some(text) = timed_text(&bytes) else {
                        continue;
                    };
                    let start = sample.composition_timestamp as f64 / track.timescale as f64;
                    list.push(Cue {
                        start,
                        end: start + sample.duration as f64 / track.timescale as f64,
                        text,
                    });
                }
                if !list.is_empty() {
                    list.sort_by(|a, b| a.start.total_cmp(&b.start));
                    choices.subtitles.push(choice());
                    cues.push(list);
                }
            }
        }
        Self { choices, cues }
    }
    pub fn caption(&self, index: usize, time: f64) -> Option<&str> {
        let list = self.cues.get(index.checked_sub(1)?)?;
        let end = list.partition_point(|cue| cue.start <= time);
        list[..end]
            .last()
            .filter(|cue| time < cue.end)
            .map(|cue| cue.text.as_str())
    }
}

fn timed_text(bytes: &[u8]) -> Option<String> {
    let len = u16::from_be_bytes(bytes.get(..2)?.try_into().ok()?) as usize;
    let data = bytes.get(2..2 + len)?;
    let text = match data {
        [0xfe, 0xff, rest @ ..] | [0xff, 0xfe, rest @ ..] if rest.len() % 2 == 0 => {
            let read = if data[0] == 0xfe {
                u16::from_be_bytes
            } else {
                u16::from_le_bytes
            };
            String::from_utf16(
                &rest
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .copied()
                    .map(read)
                    .collect::<Vec<_>>(),
            )
            .ok()?
        }
        _ => std::str::from_utf8(data).ok()?.to_owned(),
    };
    let text = text.trim_start_matches('\u{feff}').trim();
    (!text.is_empty()).then(|| text.replace('\r', "\n"))
}

#[test]
fn named_audio_and_timed_text() -> Result<()> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/fixtures/open-dual.mp4");
    let catalog = Catalog::read(&mut Input::open(&path)?, &path);
    assert_eq!(catalog.choices.subtitle_index(true, "ru"), 1);
    assert_eq!(catalog.choices.subtitle_index(false, "ru"), 0);
    assert_eq!(catalog.caption(1, 1.5), Some("Мир"));
    assert_eq!(catalog.caption(1, 0.5), Some("Привет"));
    assert_eq!(catalog.caption(1, 2.), None);
    assert_eq!(catalog.caption(0, 0.), None);
    assert_eq!(
        timed_text(&[0, 4, 0xfe, 0xff, 0, 65, 1]).as_deref(),
        Some("A")
    );
    assert_eq!(timed_text(&[0, 4, 0]), None);
    Ok(())
}
