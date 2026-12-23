use serde_json::Value;
use std::{
    fs::{File, OpenOptions},
    io::{self, Read, Seek, SeekFrom, Write},
};
pub struct Ring<T> {
    file: File,
    pub effect: T,
    channels: usize,
    capacity: u64,
    cursor: u64,
    buffer: Vec<u8>,
}
impl<T> Ring<T> {
    pub fn open(v: &Value, init: impl FnOnce(f64, usize) -> T) -> Option<Self> {
        let mut file = OpenOptions::new()
            .read(true)
            .write(true)
            .open(v["path"].as_str()?)
            .ok()?;
        let mut header = [0; 24];
        file.read_exact(&mut header).ok()?;
        let n = |i: usize| u32::from_le_bytes(header[i..i + 4].try_into().unwrap());
        let (rate, ch, frames) = (n(8), n(12), n(16));
        if n(0) != 0x5244414D
            || n(4) != 1
            || !(8000..=384000).contains(&rate)
            || !(1..=8).contains(&ch)
            || !frames.is_power_of_two()
            || frames > 1 << 20
            || file.metadata().ok()?.len() < 4096 + 8 * frames as u64 * ch as u64
        {
            return None;
        }
        Some(Self {
            file,
            effect: init(rate as f64, ch as usize),
            channels: ch as usize,
            capacity: frames as u64,
            cursor: 0,
            buffer: vec![0; 4096 * ch as usize * 4],
        })
    }
    pub fn pass(&mut self, mut process: impl FnMut(&mut T, &mut [f64])) -> io::Result<()> {
        let mut count = [0; 8];
        self.file.seek(SeekFrom::Start(64))?;
        self.file.read_exact(&mut count)?;
        let end = u64::from_le_bytes(count);
        let ch = self.channels;
        self.cursor = self.cursor.max(end.saturating_sub(self.capacity));
        while self.cursor < end {
            let offset = self.cursor % self.capacity;
            let n = (end - self.cursor).min(self.capacity - offset).min(4096);
            let buf = &mut self.buffer[..n as usize * ch * 4];
            let pos = 4096 + offset * ch as u64 * 4;
            self.file.seek(SeekFrom::Start(pos))?;
            self.file.read_exact(buf)?;
            for frame in buf.chunks_exact_mut(ch * 4) {
                let mut values = [0.; 8];
                for (x, b) in values.iter_mut().zip(frame.as_chunks::<4>().0) {
                    *x = f32::from_le_bytes(*b) as f64
                }
                process(&mut self.effect, &mut values[..ch]);
                for (x, b) in values.iter().zip(frame.as_chunks_mut::<4>().0) {
                    *b = (*x as f32).to_le_bytes()
                }
            }
            self.file
                .seek(SeekFrom::Start(pos + self.capacity * ch as u64 * 4))?;
            self.file.write_all(buf)?;
            self.cursor += n;
            self.file.seek(SeekFrom::Start(128))?;
            self.file.write_all(&self.cursor.to_le_bytes())?;
        }
        Ok(())
    }
}
