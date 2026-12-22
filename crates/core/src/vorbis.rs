//! FLAC metadata blocks and Ogg Vorbis / Opus comment packets.
use std::io::{Read, Seek, SeekFrom};

const MAX_BYTES: usize = 16 << 20;
pub type Comments = Vec<(String, String)>;

pub fn entries(mut bytes: &[u8]) -> Comments {
    fn size(input: &mut &[u8]) -> Option<usize> {
        Some(u32::from_le_bytes(input.split_off(..4)?.try_into().ok()?) as usize)
    }
    fn field<'a>(input: &mut &'a [u8]) -> Option<&'a [u8]> {
        let len = size(input)?;
        input.split_off(..len)
    }
    let mut result = Vec::new();
    if bytes.len() > MAX_BYTES || field(&mut bytes).is_none() {
        return result;
    }
    let count = size(&mut bytes).unwrap_or(0);
    for _ in 0..count {
        let Some(raw) = field(&mut bytes) else { break };
        let entry = String::from_utf8_lossy(raw);
        if let Some((key, value)) = entry.split_once('=') {
            result.push((key.to_uppercase(), value.to_owned()));
        }
    }
    result
}

pub fn read(mut file: impl Read + Seek) -> Option<Comments> {
    let mut magic = [0; 4];
    file.read_exact(&mut magic).ok()?;
    match &magic {
        b"fLaC" => loop {
            let mut header = [0; 4];
            file.read_exact(&mut header).ok()?;
            let len = (u32::from_be_bytes(header) & 0xffffff) as usize;
            if header[0] & 0x7f == 4 {
                let mut block = vec![0; len];
                file.read_exact(&mut block).ok()?;
                return Some(entries(&block));
            }
            if header[0] & 0x80 != 0 {
                return None;
            }
            file.seek(SeekFrom::Current(len as i64)).ok()?;
        },
        b"OggS" => {
            let mut packet = Vec::new();
            let mut first = true;
            while &magic == b"OggS" {
                let mut header = [0; 23];
                file.read_exact(&mut header).ok()?;
                let mut segments = [0; 255];
                let sizes = &mut segments[..header[22] as usize];
                file.read_exact(sizes).ok()?;
                for &size in sizes.iter() {
                    let offset = packet.len();
                    let end = offset + size as usize;
                    if end > MAX_BYTES {
                        return None;
                    }
                    packet.resize(end, 0);
                    file.read_exact(&mut packet[offset..]).ok()?;
                    if size == 255 {
                        continue;
                    }
                    if !first {
                        return packet
                            .strip_prefix(b"\x03vorbis")
                            .or_else(|| packet.strip_prefix(b"OpusTags"))
                            .map(entries);
                    }
                    packet.clear();
                    first = false;
                }
                file.read_exact(&mut magic).ok()?;
            }
            None
        }
        _ => None,
    }
}
