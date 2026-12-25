use lofty::{config::ParseOptions, prelude::*, probe::Probe};
use std::{fs::File, io::Seek};

/// Read only existing tags. The picker handle will be rewound again before decoding.
pub fn tagged_gain(file: &mut File, album: bool) -> Option<f64> {
    use ItemKey::*;
    file.rewind().ok()?;
    let tags = Probe::new(file)
        .options(
            ParseOptions::new()
                .read_cover_art(false)
                .read_properties(false),
        )
        .guess_file_type()
        .ok()?
        .read()
        .ok()?;
    let number = |key| {
        tags.tags().iter().find_map(|tag| {
            tag.get_string(key)?
                .trim()
                .to_ascii_lowercase()
                .trim_end_matches("db")
                .trim()
                .parse::<f64>()
                .ok()
                .filter(|v| v.is_finite())
        })
    };
    for prefer_album in [album, !album] {
        let (gain, peak) = if prefer_album {
            (ReplayGainAlbumGain, ReplayGainAlbumPeak)
        } else {
            (ReplayGainTrackGain, ReplayGainTrackPeak)
        };
        if let Some(db) = number(gain) {
            // Never boost an unknown peak.
            let peak = number(peak).filter(|v| *v > 0.).unwrap_or(1.);
            return Some(db.min(-20. * peak.log10()));
        }
    }
    None
}

#[test]
fn gain_tags_and_peak_limit() {
    use std::io::Write;
    let mut file = tempfile::tempfile().unwrap();
    file.write_all(include_bytes!("../../../../scripts/fixtures/tone.flac"))
        .unwrap();
    assert_eq!(tagged_gain(&mut file, false), None);
    let mut tag = lofty::tag::Tag::new(lofty::tag::TagType::VorbisComments);
    tag.insert_text(ItemKey::ReplayGainTrackGain, "-8.5 dB".into());
    tag.insert_text(ItemKey::ReplayGainAlbumGain, "+9 dB".into());
    tag.insert_text(ItemKey::ReplayGainAlbumPeak, "0.8".into());
    file.rewind().unwrap();
    tag.save_to(&mut file, Default::default()).unwrap();
    assert_eq!(tagged_gain(&mut file, false), Some(-8.5));
    assert!((tagged_gain(&mut file, true).unwrap() - 1.9382).abs() < 0.001);
}
