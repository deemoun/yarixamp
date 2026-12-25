use super::*;
use std::fs;
fn fixture(ext: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../scripts/fixtures/tone.{ext}"))
}
fn png() -> Vec<u8> {
    let mut buf = std::io::Cursor::new(vec![]);
    image::RgbaImage::new(4, 4)
        .write_to(&mut buf, image::ImageFormat::Png)
        .unwrap();
    buf.into_inner()
}
#[test]
fn id3_versions_and_byte_limits() -> Result<(), Box<dyn Error>> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("song.mp3");
    fs::copy(fixture("mp3"), &path)?;
    let mut edit = Edit::open(&path)?;
    let mut draft = edit.id3.clone().unwrap();
    draft.v2 = true;
    draft.values[0] = "夜".repeat(20);
    draft.values[1] = "Дельфин".into();
    draft.values[4] = "1997".into();
    draft.values[5] = "8".into();
    draft.values[9] = "Rock".into();
    draft.copy_to_v1();
    assert_eq!(draft.tag.title, "夜".repeat(10));
    assert_eq!(draft.tag.genre_index, 17);
    draft.tag.title = "Старое имя".into();
    edit.artwork = Some(png());
    edit.save_id3(&draft, |p| verify(&path, p))?;
    let info = read(&path);
    assert_eq!(info.title_artist().0, "夜".repeat(20));
    assert_eq!(info.cover, png());
    assert_eq!(info.legacy.unwrap(), draft.tag);
    let edit = Edit::open(&path)?;
    let before = fs::read(&path)?;
    draft.tag.comment = "x".repeat(29);
    assert!(edit.save_id3(&draft, |p| verify(&path, p)).is_err());
    assert_eq!(before, fs::read(&path)?);
    draft.tag.comment.clear();
    draft.v2 = false;
    edit.save_id3(&draft, |p| verify(&path, p))?;
    let info = read(&path);
    assert_eq!(info.title_artist().0, draft.tag.title);
    assert_eq!(info.genre(), "Rock");
    assert!(info.cover.is_empty());
    let edit = Edit::open(&path)?;
    let mut next = edit.id3.clone().unwrap();
    assert!(!next.v2 && next.v1);
    next.values[0] = "Keep".into();
    next.tag.title = "?? ?".into();
    next.copy_to_v2();
    assert_eq!(next.values[0], "Keep");
    next.v1 = false;
    edit.save_id3(&next, |p| verify(&path, p))?;
    let info = read(&path);
    assert!(info.legacy.is_none());
    assert_eq!(info.title_artist().0, "Keep");
    Ok(())
}
#[test]
fn artwork_and_fields() -> Result<(), Box<dyn Error>> {
    let dir = tempfile::tempdir()?;
    let picture = png();
    let folder = [picture.as_slice(), &[0]].concat();
    fs::write(dir.path().join("Cover.PNG"), &folder)?;
    for ext in ["mp3", "flac", "m4a", "ogg", "opus"] {
        let path = dir.path().join(format!("song.{ext}"));
        fs::copy(fixture(ext), &path)?;
        let mut edit = Edit::open(&path)?;
        for (index, text) in [
            (0, "Весна"),
            (1, "Artist"),
            (2, "Album"),
            (4, "2025"),
            (5, "4"),
            (6, "12"),
            (9, "Rock"),
            (11, "Comment"),
        ] {
            edit.values[index] = text.into();
        }
        edit.artwork = Some(picture.clone());
        edit.save(|tmp| verify(&path, tmp))
            .unwrap_or_else(|e| panic!("{ext}: {e}"));
        let dialog = Dialog::open(path.clone(), None);
        assert_eq!(dialog.values, edit.values, "{ext}");
        assert_eq!(dialog.cover, picture, "{ext}");
        assert!(dialog.embedded);
        let mut next = dialog.edit.unwrap();
        next.values[2] = "Second".into();
        next.save(|tmp| verify(&path, tmp))?;
        assert_eq!(read(&path).cover, picture);
        let mut remove = Edit::open(&path)?;
        remove.artwork = Some(vec![]);
        remove.save(|tmp| verify(&path, tmp))?;
        assert_eq!(Dialog::open(path, None).cover, folder);
    }
    Ok(())
}
#[test]
fn hard_links_prevent_replacement() -> Result<(), Box<dyn Error>> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("song.flac");
    fs::copy(fixture("flac"), &path)?;
    let mut edit = Edit::open(&path)?;
    edit.values[0] = "Changed".into();
    fs::hard_link(&path, dir.path().join("alias.flac"))?;
    assert!(Edit::open(&path).is_err());
    assert!(edit.save(|_| Ok(())).is_err());
    assert_eq!(fs::read(path)?, fs::read(fixture("flac"))?);
    Ok(())
}

#[test]
fn failed_verification_and_conflicts_keep_original() -> Result<(), Box<dyn Error>> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("song.flac");
    fs::copy(fixture("flac"), &path)?;
    let original = fs::read(&path)?;
    let mut edit = Edit::open(&path)?;
    edit.values[0] = "Edited".into();
    assert!(edit.save(|_| Err("Rejected audio".into())).is_err());
    assert_eq!(original, fs::read(&path)?);
    edit.values[5] = "-1".into();
    assert!(edit.save(|_| Ok(())).is_err());
    assert_eq!(original, fs::read(&path)?);
    edit.values[5] = "1".into();
    fs::write(&path, b"changed elsewhere")?;
    assert!(edit.save(|_| Ok(())).is_err());
    assert_eq!(fs::read(&path)?, b"changed elsewhere");
    Ok(())
}

#[test]
fn queue_edits_preserve_ids_and_cue_titles() -> Result<(), Box<dyn Error>> {
    let path = fixture("flac");
    let mut items = list::load(vec![path.clone(), path.clone(), path.clone()])?;
    Arc::make_mut(&mut items[2]).track.start = 1.;
    let mut rows: list::Rows = items.into();
    let original = rows.clone();
    labels(&mut rows, &path, Some(original[0].id), "Private", "One");
    assert_ne!(rows[1].track.title, "Private");
    labels(&mut rows, &path, None, "Shared", "Two");
    assert_eq!(rows[0].label(), rows[1].label());
    assert_eq!(rows[2].track.title, original[2].track.title);
    assert!(rows.iter().zip(original.iter()).all(|(a, b)| a.id == b.id));
    Ok(())
}
#[test]
fn preserve_unknown_id3_frame() -> Result<(), Box<dyn Error>> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("opaque.mp3");
    let original = fs::read(fixture("mp3"))?;
    let start = if original.starts_with(b"ID3") {
        10 + original[6..10]
            .iter()
            .fold(0usize, |a, b| (a << 7) + *b as usize)
    } else {
        0
    };
    let marker = b"XABC\0\0\0\x06\0\0opaque";
    let mut data = b"ID3\x03\0\0\0\0\0\x10".to_vec();
    data.extend(marker);
    data.extend(&original[start..]);
    fs::write(&path, data)?;
    let mut edit = Edit::open(&path)?;
    edit.values[0] = "Test".into();
    edit.save(|tmp| verify(&path, tmp))?;
    assert!(fs::read(path)?.windows(marker.len()).any(|w| w == marker));
    Ok(())
}
