// AVFoundation can omit MP4 handler names. Read only tkhd and hdlr, skipping media data.
use std::{collections::HashMap, fs::File, ops::Range, os::unix::fs::FileExt, path::Path};

fn find(file: &File, parent: &mut Range<u64>, kind: &[u8; 4]) -> Option<Range<u64>> {
    for _ in 0..1024 {
        if parent.end.checked_sub(parent.start)? < 8 {
            return None;
        }
        let mut header = [0; 8];
        file.read_exact_at(&mut header, parent.start).ok()?;
        let (len, offset) = match u32::from_be_bytes(header[..4].try_into().ok()?) {
            0 => (parent.end - parent.start, 8),
            1 if parent.end - parent.start >= 16 => {
                let mut extended = [0; 8];
                file.read_exact_at(&mut extended, parent.start + 8).ok()?;
                (u64::from_be_bytes(extended), 16)
            }
            n => (n as u64, 8),
        };
        if len < offset || len > parent.end - parent.start {
            return None;
        }
        let start = parent.start + offset;
        parent.start += len;
        if &header[4..] == kind {
            return Some(start..parent.start);
        }
    }
    None
}

fn track(file: &File, mut trak: Range<u64>) -> Option<(u32, String)> {
    let tkhd = find(file, &mut trak, b"tkhd")?;
    let mut head = [0; 16];
    if tkhd.end - tkhd.start < 16 {
        return None;
    }
    file.read_exact_at(&mut head, tkhd.start).ok()?;
    if head[0] == 1 {
        if tkhd.end - tkhd.start < 24 {
            return None;
        }
        file.read_exact_at(&mut head[12..], tkhd.start + 20).ok()?;
    }
    let id = u32::from_be_bytes(head[12..].try_into().ok()?);
    let mut media = find(file, &mut trak, b"mdia")?;
    let handler = find(file, &mut media, b"hdlr")?;
    let len = (handler.end - handler.start).checked_sub(24)?;
    if !(1..=1024).contains(&len) {
        return None;
    }
    let mut bytes = vec![0; len as usize];
    file.read_exact_at(&mut bytes, handler.start + 24).ok()?;
    let text = std::str::from_utf8(&bytes)
        .ok()?
        .trim_end_matches('\0')
        .trim();
    match text {
        "" | "SoundHandler" | "SubtitleHandler" | "TextHandler" | "VideoHandler" => None,
        _ => Some((id, text.to_owned())),
    }
}

pub fn names(path: &Path) -> Option<HashMap<u32, String>> {
    let file = File::open(path).ok()?;
    let mut movie = find(&file, &mut (0..file.metadata().ok()?.len()), b"moov")?;
    let mut result = HashMap::new();
    for _ in 0..128 {
        let Some(trak) = find(&file, &mut movie, b"trak") else {
            break;
        };
        if let Some((id, title)) = track(&file, trak) {
            result.insert(id, title);
        }
    }
    Some(result)
}

#[test]
fn bounded_handler_name() {
    use std::io::Write;
    fn atom(kind: &[u8; 4], payload: &[u8]) -> Vec<u8> {
        [
            &((payload.len() + 8) as u32).to_be_bytes()[..],
            kind,
            payload,
        ]
        .concat()
    }
    let mut header = [0; 16];
    header[15] = 3;
    let name = atom(b"hdlr", &[&[0; 24][..], b"Commentary\0"].concat());
    let body = [atom(b"tkhd", &header), atom(b"mdia", &name)].concat();
    let file = tempfile::NamedTempFile::new().unwrap();
    let mut f = file.as_file();
    f.write_all(&atom(b"moov", &atom(b"trak", &body))).unwrap();
    assert_eq!(names(file.path()).unwrap()[&3], "Commentary");
    f.set_len(20).unwrap();
    assert!(names(file.path()).is_none());
}
