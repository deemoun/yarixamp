//! One producer per movie. The output thread only consumes decoded stereo samples.
use super::*;
use rodio::{ChannelCount, SampleRate, Source};
use std::{ffi::c_void, sync::mpsc, time::Duration};
use yarixamp_core::playback::Track;

unsafe extern "C" {
    fn movie_open(
        path: *const c_char,
        duration: *mut f64,
        choices: *mut *const c_char,
    ) -> *mut c_void;
    fn movie_release(ptr: *mut c_void);
    fn movie_seek(ptr: *mut c_void, index: u32, seconds: f64) -> bool;
    fn movie_read(ptr: *mut c_void, samples: *mut f32, capacity: i32) -> i32;
}
struct Reader(*mut c_void);
impl Drop for Reader {
    fn drop(&mut self) {
        unsafe { movie_release(self.0) }
    }
}
const RATE: u32 = 48000;
const BLOCK: usize = 2048;
struct Block {
    generation: u64,
    samples: [f32; BLOCK],
    len: usize,
}
pub struct Movie {
    duration: Duration,
    generation: u64,
    seek: mpsc::Sender<(u64, f64)>,
    blocks: mpsc::Receiver<Block>,
    block: Block,
    offset: usize,
    late: usize,
    pub choices: Choices,
    pub index: u32,
}
impl Movie {
    #[cfg(test)]
    pub fn open(
        track: &Track,
        selection: Option<u32>,
        language: &str,
    ) -> Result<Self, Box<dyn Error>> {
        Self::buffered(track, selection, language, None, 0.)
    }
    pub fn buffered(
        track: &Track,
        selection: Option<u32>,
        language: &str,
        window: Option<std::sync::Arc<convert::Window>>,
        position: f64,
    ) -> Result<Self, Box<dyn Error>> {
        if !track.path.is_file() || !crate::list::movie(&track.path) {
            return Err("Choose a local movie".into());
        }
        let start = track.start;
        let mut cursor = if window.is_some() {
            start + position
        } else {
            start
        };
        let part = window.as_ref().and_then(|w| w.part(cursor));
        let file = part
            .as_ref()
            .map_or_else(|| track.path.clone(), |p| p.path());
        let path = CString::new(file.to_str().ok_or("Invalid movie path")?)?;
        let end = track.end;
        let language = language.to_owned();
        let (ready, rx) = mpsc::sync_channel(1);
        let (tx, blocks) = mpsc::sync_channel(16);
        let (seek, commands) = mpsc::channel::<(u64, f64)>();
        std::thread::spawn(move || {
            let mut duration = 0.;
            let mut json = std::ptr::null();
            let ptr = unsafe { movie_open(path.as_ptr(), &mut duration, &mut json) };
            if ptr.is_null() {
                return;
            }
            let mut reader = Reader(ptr);
            if json.is_null() {
                return;
            }
            let Ok(mut choices) = serde_json::from_slice::<Choices>(
                unsafe { std::ffi::CStr::from_ptr(json) }.to_bytes(),
            ) else {
                return;
            };
            if let Some(names) = names::names(Path::new(path.to_str().unwrap())) {
                for t in choices.audio.iter_mut().chain(&mut choices.subtitles) {
                    if (t.title.is_empty() || t.title == t.name)
                        && let Some(title) = names.get(&t.id)
                    {
                        t.title.clone_from(title);
                    }
                }
            }
            let index = selection
                .unwrap_or_else(|| preferred(&choices.audio, &language).unwrap_or(0) as u32);
            let mut metadata = Some((choices, index));
            if let Some(w) = &window {
                duration = w.duration();
            }
            let end = end.unwrap_or(duration).min(duration);
            if !(0.0..yarixamp_core::playlist::MAX_SECONDS).contains(&duration) || end <= start {
                return;
            }
            let mut part = part;
            let mut remaining = 0;
            let mut generation = 0;
            let mut reset = true;
            loop {
                let command = if cursor >= end && !reset {
                    commands.recv().ok()
                } else {
                    match commands.try_recv() {
                        Ok(c) => Some(c),
                        Err(mpsc::TryRecvError::Disconnected) => return,
                        _ => None,
                    }
                };
                if let Some((id, pos)) = command {
                    generation = id;
                    cursor = start + pos;
                    reset = true;
                } else if cursor >= end && !reset {
                    return;
                }
                if reset || remaining == 0 {
                    if cursor >= end {
                        if tx
                            .send(Block {
                                generation,
                                samples: [0.; BLOCK],
                                len: 0,
                            })
                            .is_err()
                        {
                            return;
                        }
                        reset = false;
                        continue;
                    }
                    if let Some(w) = &window {
                        if w.stopped() {
                            return;
                        }
                        let Some(next) = w.part(cursor) else {
                            std::thread::sleep(Duration::from_millis(5));
                            continue;
                        };
                        if part
                            .as_ref()
                            .is_none_or(|p| !std::sync::Arc::ptr_eq(p, &next))
                        {
                            let path =
                                CString::new(next.path().as_os_str().as_encoded_bytes()).unwrap();
                            let ptr =
                                unsafe { movie_open(path.as_ptr(), &mut duration, &mut json) };
                            if ptr.is_null() {
                                return;
                            }
                            reader = Reader(ptr);
                            part = Some(next);
                        }
                    }
                    let base = part.as_ref().map_or(0., |p| p.start);
                    let limit = part.as_ref().map_or(end, |p| end.min(p.end));
                    if !unsafe { movie_seek(reader.0, index, cursor - base) } {
                        return;
                    }
                    remaining = ((limit - cursor) * RATE as f64).round() as usize * 2;
                    reset = false;
                }
                let mut b = Block {
                    generation,
                    samples: [0.; BLOCK],
                    len: 0,
                };
                while b.len < BLOCK.min(remaining) {
                    let n = unsafe {
                        movie_read(
                            reader.0,
                            b.samples[b.len..].as_mut_ptr(),
                            (BLOCK.min(remaining) - b.len) as i32,
                        )
                    };
                    if n < 0 {
                        return;
                    }
                    if n == 0 {
                        b.len = BLOCK;
                        break;
                    }
                    b.len += n as usize;
                }
                b.len = b.len.min(remaining);
                remaining -= b.len;
                if remaining == 0 {
                    cursor = part.as_ref().map_or(end, |p| end.min(p.end));
                }
                if b.len == 0 {
                    continue;
                }
                if tx.send(b).is_err() {
                    break;
                }
                if remaining == 0
                    && cursor >= end
                    && tx
                        .send(Block {
                            generation,
                            samples: [0.; BLOCK],
                            len: 0,
                        })
                        .is_err()
                {
                    break;
                }
                if let Some(metadata) = metadata.take()
                    && ready.send((end - start, metadata)).is_err()
                {
                    break;
                }
            }
        });
        let (duration, (choices, index)) = rx.recv_timeout(Duration::from_secs(12)).map_err(
            |_| "Cannot open this movie with AVFoundation. Check the video and audio codecs.",
        )?;
        let block = blocks.recv()?;
        Ok(Self {
            duration: Duration::try_from_secs_f64(duration)?,
            generation: 0,
            seek,
            blocks,
            block,
            offset: 0,
            late: 0,
            choices,
            index,
        })
    }
}
impl Iterator for Movie {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        while self.offset >= self.block.len || self.block.generation != self.generation {
            match self.blocks.try_recv() {
                Ok(block) if block.generation != self.generation => continue,
                Ok(block) if block.len == 0 => return None,
                Ok(block) => {
                    // The session clock advanced through silence. Discard the late samples.
                    self.offset = self.late.min(block.len);
                    self.late -= self.offset;
                    self.block = block;
                }
                Err(mpsc::TryRecvError::Empty) => {
                    self.late += 1;
                    return Some(0.);
                }
                Err(mpsc::TryRecvError::Disconnected) => return None,
            }
        }
        let sample = self.block.samples[self.offset];
        self.offset += 1;
        Some(sample)
    }
}
impl Source for Movie {
    fn current_span_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> ChannelCount {
        ChannelCount::new(2).unwrap()
    }
    fn sample_rate(&self) -> SampleRate {
        SampleRate::new(RATE).unwrap()
    }
    fn total_duration(&self) -> Option<Duration> {
        Some(self.duration)
    }
    fn try_seek(&mut self, pos: Duration) -> Result<(), rodio::source::SeekError> {
        self.generation += 1;
        self.late = 0;
        self.seek
            .send((self.generation, pos.as_secs_f64()))
            .map_err(|_| rodio::source::SeekError::NotSupported {
                underlying_source: "movie",
            })?;
        Ok(())
    }
}

#[test]
fn local_movie_tracks_and_seek() {
    let track = Track {
        path: PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../scripts/fixtures/open-dual.mov"),
        title: String::new(),
        artist: String::new(),
        start: 0.,
        end: None,
    };
    for name in ["dual-audio.mp4", "sync-hevc.mp4"] {
        let file = Track {
            path: track.path.with_file_name(name),
            ..track.clone()
        };
        let mut movie = Movie::open(&file, None, "en").unwrap();
        movie.try_seek(Duration::from_millis(250)).unwrap();
    }
    for (i, hz) in [440, 880].into_iter().enumerate() {
        let mut movie = Movie::open(&track, (i == 0).then_some(0), "en").unwrap();
        assert_eq!(movie.index, i as u32);
        assert_eq!(movie.choices.audio.len(), 2);
        assert_eq!(preferred(&movie.choices.audio, "en"), Some(1));
        assert!((movie.duration.as_secs_f64() - 2.).abs() < 0.1);
        movie.try_seek(Duration::from_millis(500)).unwrap();
        let mut pcm = Vec::new();
        while pcm.len() < BLOCK * 48 {
            let b = movie.blocks.recv_timeout(Duration::from_secs(2)).unwrap();
            if b.generation == 0 {
                continue;
            }
            pcm.extend_from_slice(&b.samples[..b.len]);
        }
        // Allow for decoder priming at a random access point.
        let pcm = &pcm[BLOCK * 2..];
        // Count complete cycles, ignoring noise around zero.
        let mut armed = false;
        let mut cycles = 0;
        for sample in pcm.iter().step_by(2) {
            if *sample < -0.005 {
                armed = true;
            } else if armed && *sample > 0.005 {
                cycles += 1;
                armed = false;
            }
        }
        let actual = cycles * 48000 / (pcm.len() as i32 / 2);
        assert!((actual - hz).abs() < 20, "{actual} Hz, expected {hz}");
    }
}

#[test]
fn delayed_stereo_after_seek() {
    let (seek, _requests) = mpsc::channel();
    let (tx, blocks) = mpsc::sync_channel(2);
    let block = |generation| Block {
        generation,
        len: BLOCK,
        samples: std::array::from_fn(|i| i as f32),
    };
    let mut movie = Movie {
        duration: Duration::from_secs(1),
        generation: 0,
        seek,
        blocks,
        block: block(0),
        offset: 0,
        late: 0,
        choices: Default::default(),
        index: 0,
    };
    movie.try_seek(Duration::from_millis(100)).unwrap();
    tx.send(block(0)).unwrap();
    assert!(movie.by_ref().take(BLOCK + 3).all(|s| s == 0.));
    tx.send(block(1)).unwrap();
    tx.send(block(1)).unwrap();
    assert_eq!(movie.next(), Some(3.));
    assert_eq!(movie.next(), Some(4.));
}
