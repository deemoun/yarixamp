//! A CUE needs only STREAMINFO and the audio frames. A stale SEEKTABLE can
//! send Symphonia 0.5 past EOF. Let it binary-search the actual frames.
use std::{
    fs::File,
    io::{self, BufReader, Read, Seek, SeekFrom},
};

struct Album {
    header: [u8; 42],
    file: File,
    offset: u64,
    position: u64,
    length: u64,
}

impl Read for Album {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = if self.position < 42 {
            (&self.header[self.position as usize..]).read(buf)?
        } else {
            self.file.read(buf)?
        };
        self.position += n as u64;
        Ok(n)
    }
}

impl Seek for Album {
    fn seek(&mut self, from: SeekFrom) -> io::Result<u64> {
        let pos = match from {
            SeekFrom::Start(n) => Some(n),
            SeekFrom::End(n) => self.length.checked_add_signed(n),
            SeekFrom::Current(n) => self.position.checked_add_signed(n),
        }
        .ok_or(io::ErrorKind::InvalidInput)?;
        self.file.seek(SeekFrom::Start(
            self.offset
                .checked_add(pos.max(42))
                .ok_or(io::ErrorKind::InvalidInput)?,
        ))?;
        self.position = pos;
        Ok(pos)
    }
}

pub(super) fn decode(mut file: File) -> super::Result<Box<dyn rodio::Source + Send>> {
    let mut header = [0; 42];
    file.read_exact(&mut header)?;
    if &header[..4] != b"fLaC" || header[4] != 0 || header[5..8] != [0, 0, 34] {
        file.rewind()?;
        return Ok(Box::new(crate::audio::decode(file)?));
    }
    let size = file.metadata()?.len();
    for _ in 0..4096 {
        let mut block = [0; 4];
        file.read_exact(&mut block)?;
        let bytes = u32::from_be_bytes(block) & 0xffffff;
        let audio = file.seek(SeekFrom::Current(i64::from(bytes)))?;
        if audio >= size {
            return Err("Truncated FLAC metadata".into());
        }
        if block[0] & 128 != 0 {
            header[4] = 128;
            let offset = audio - 42;
            let length = size - offset;
            let input = Album {
                header,
                file,
                offset,
                position: 0,
                length,
            };
            return Ok(Box::new(
                rodio::Decoder::builder()
                    .with_data(BufReader::new(input))
                    .with_byte_len(length)
                    .with_seekable(true)
                    .build()?,
            ));
        }
    }
    Err("Too many FLAC metadata blocks".into())
}
