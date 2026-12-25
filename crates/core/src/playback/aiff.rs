//! Symphonia 0.5 counts the eight SSND header bytes as samples. Hide trailing
//! metadata from its reader until the demuxer subtracts those bytes itself.
use std::{
    fs::File,
    io::{self, BufReader, Read, Seek, SeekFrom, Take},
};

struct SoundFile {
    file: Take<File>,
    end: u64,
}

impl Read for SoundFile {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.file.read(buf)
    }
}

impl Seek for SoundFile {
    fn seek(&mut self, from: SeekFrom) -> io::Result<u64> {
        let from = match from {
            SeekFrom::End(n) => SeekFrom::Start(
                self.end
                    .checked_add_signed(n)
                    .ok_or(io::ErrorKind::InvalidInput)?,
            ),
            other => other,
        };
        let pos = self.file.get_mut().seek(from)?;
        self.file.set_limit(self.end.saturating_sub(pos));
        Ok(pos)
    }
}

pub(super) fn decode(mut file: File) -> super::Result<impl rodio::Source + Send> {
    let mut header = [0; 12];
    file.read_exact(&mut header)?;
    if &header[..4] != b"FORM" || !matches!(&header[8..], b"AIFF" | b"AIFC") {
        return Err("Invalid AIFF header".into());
    }
    let size = file
        .metadata()?
        .len()
        .min(8 + u32::from_be_bytes(header[4..8].try_into()?) as u64);
    let mut pos = 12;
    for _ in 0..4096 {
        let mut chunk = [0; 8];
        file.seek(SeekFrom::Start(pos))?;
        file.read_exact(&mut chunk)?;
        let len = u32::from_be_bytes(chunk[4..].try_into()?) as u64;
        let end = pos + 8 + len;
        if end > size {
            return Err("Truncated AIFF chunk".into());
        }
        if &chunk[..4] == b"SSND" {
            if len < 8 {
                return Err("Invalid AIFF sound chunk".into());
            }
            file.rewind()?;
            let input = SoundFile {
                file: file.take(end),
                end,
            };
            return Ok(rodio::Decoder::builder()
                .with_data(BufReader::new(input))
                .with_byte_len(end)
                .with_seekable(true)
                .build()?);
        }
        pos = end + (len & 1);
    }
    Err("Too many AIFF chunks".into())
}
