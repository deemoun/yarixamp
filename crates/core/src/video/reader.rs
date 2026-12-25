//! Local codecs. Each decoder owns one file and is used on one worker at a time.
use rodio::{ChannelCount, SampleRate, Source, source::SeekError};
use std::{
    ffi::{CStr, c_char, c_void},
    fs::File,
    io::{self, Read, Seek, SeekFrom},
    path::Path,
    time::Duration,
};

unsafe extern "C" {
    fn ya_codec_policy() -> i32;
    fn ya_open(
        file: *mut c_void,
        local: *const c_void,
        read: unsafe extern "C" fn(*mut c_void, *mut u8, i32) -> i32,
        seek: unsafe extern "C" fn(*mut c_void, i64, i32) -> i64,
        audio: i32,
        selected: i32,
        duration: &mut f64,
    ) -> *mut c_void;
    fn ya_close(r: *mut c_void);
    fn ya_seek(r: *mut c_void, time: f64) -> i32;
    fn ya_next(r: *mut c_void, pts: &mut f64, width: &mut i32, height: &mut i32) -> i32;
    fn ya_hold(r: *mut c_void);
    fn ya_pixels(r: *mut c_void, pixels: *mut u32) -> i32;
    fn ya_pcm(r: *mut c_void, pcm: *mut f32, frames: i32) -> i32;
    fn ya_subrip(
        r: *mut c_void,
        id: &mut i32,
        size: &mut i32,
        start: &mut f64,
        duration: &mut f64,
    ) -> *const u8;
    fn ya_track(
        r: *mut c_void,
        subtitles: i32,
        index: i32,
        title: &mut *const c_char,
        language: &mut *const c_char,
    ) -> i32;
}

unsafe extern "C" fn read(file: *mut c_void, buf: *mut u8, len: i32) -> i32 {
    let bytes = unsafe { std::slice::from_raw_parts_mut(buf, len as usize) };
    match unsafe { &mut *file.cast::<File>() }.read(bytes) {
        Ok(0) => -541478725, // AVERROR_EOF
        Ok(n) => n as i32,
        Err(_) => -1,
    }
}
unsafe extern "C" fn seek(file: *mut c_void, offset: i64, whence: i32) -> i64 {
    let f = unsafe { &mut *file.cast::<File>() };
    let pos = match whence {
        0 if offset >= 0 => f.seek(SeekFrom::Start(offset as u64)),
        1 => f.seek(SeekFrom::Current(offset)),
        2 => f.seek(SeekFrom::End(offset)),
        0x10000 => f.metadata().map(|m| m.len()),
        _ => return -1,
    };
    pos.map_or(-1, |p| p as i64)
}

struct Reader {
    ptr: *mut c_void,
    _file: Box<File>,
    captions: Vec<(u32, super::Cue)>,
    duration: f64,
}
// The C context and its stable callback pointer move together and are never shared.
unsafe impl Send for Reader {}
impl Drop for Reader {
    fn drop(&mut self) {
        unsafe { ya_close(self.ptr) }
    }
}
impl Reader {
    fn open(path: &Path, audio: i32, track: Option<u32>) -> io::Result<Self> {
        if unsafe { ya_codec_policy() } != 1 {
            return Err(io::Error::other("Unexpected codec configuration"));
        }
        let mut file = Box::new(File::open(path)?);
        if !file.metadata()?.is_file() || track.is_some_and(|n| n >= 256) {
            return Err(io::Error::other("Invalid movie source"));
        }
        #[cfg(windows)]
        let local = {
            use std::os::windows::ffi::OsStrExt;
            path.canonicalize()?
                .as_os_str()
                .encode_wide()
                .chain([0])
                .collect::<Vec<_>>()
        };
        #[cfg(target_os = "linux")]
        let local = [std::os::fd::AsRawFd::as_raw_fd(&*file)];
        #[cfg(not(any(windows, target_os = "linux")))]
        let local = [0_i32];
        let mut duration = 0.;
        let ptr = unsafe {
            ya_open(
                std::ptr::from_mut(&mut *file).cast(),
                local.as_ptr().cast(),
                read,
                seek,
                audio,
                track.map_or(-1, |n| n as i32),
                &mut duration,
            )
        };
        if ptr.is_null() {
            return Err(io::Error::other(
                "Unsupported or damaged media. H.264, HEVC and AAC require an installed system decoder.",
            ));
        }
        Ok(Self {
            ptr,
            _file: file,
            captions: vec![],
            duration,
        })
    }
    fn seek(&mut self, time: f64) -> io::Result<()> {
        if !(0.0..=self.duration).contains(&time) || unsafe { ya_seek(self.ptr, time) } < 0 {
            return Err(io::Error::other("Movie seek failed"));
        }
        Ok(())
    }
    fn next(&mut self) -> io::Result<Option<(f64, i32, i32)>> {
        let (mut pts, mut w, mut h) = (0., 0, 0);
        loop {
            match unsafe { ya_next(self.ptr, &mut pts, &mut w, &mut h) } {
                0 => return Ok(None),
                1 if pts.is_finite() => return Ok(Some((pts, w, h))),
                2 => {
                    let (mut id, mut size, mut start, mut duration) = (0, 0, 0., 0.);
                    let data = unsafe {
                        ya_subrip(self.ptr, &mut id, &mut size, &mut start, &mut duration)
                    };
                    if !data.is_null()
                        && (1..=8192).contains(&size)
                        && start.is_finite()
                        && duration.is_finite()
                        && self.captions.len() < 256
                        && let Ok(text) = std::str::from_utf8(unsafe {
                            std::slice::from_raw_parts(data, size as usize)
                        })
                    {
                        self.captions.push((
                            id as u32,
                            super::Cue {
                                start,
                                end: start + duration,
                                text: text.to_owned(),
                            },
                        ));
                    }
                }
                _ => return Err(io::Error::other("Movie frame decode failed")),
            }
        }
    }
}

pub struct Video {
    reader: Reader,
    last: Option<f64>,
    pending: Option<(f64, i32, i32)>,
}
pub struct Picture {
    pub pixels: Vec<u32>,
    pub width: usize,
    pub height: usize,
    pub pts: f64,
}
impl Video {
    pub fn open(path: &Path) -> io::Result<Self> {
        Ok(Self {
            reader: Reader::open(path, 0, None)?,
            last: None,
            pending: None,
        })
    }
    pub fn take_captions(&mut self) -> Vec<(u32, super::Cue)> {
        std::mem::take(&mut self.reader.captions)
    }
    pub fn tracks(&self, subtitles: bool) -> Vec<(u32, String, String)> {
        let mut tracks = vec![];
        for i in 0..256 {
            let (mut title, mut lang) = (std::ptr::null(), std::ptr::null());
            match unsafe { ya_track(self.reader.ptr, subtitles.into(), i, &mut title, &mut lang) } {
                -1 => break,
                1 => {
                    let title = unsafe { CStr::from_ptr(title) }
                        .to_string_lossy()
                        .chars()
                        .take(128)
                        .collect();
                    let lang = unsafe { CStr::from_ptr(lang) }.to_str().unwrap_or("");
                    let lang = if lang != "und"
                        && lang.len() <= 63
                        && lang
                            .bytes()
                            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
                    {
                        lang
                    } else {
                        ""
                    };
                    tracks.push((i as u32, title, lang.to_owned()));
                }
                _ => {}
            }
        }
        tracks
    }
    pub fn picture(
        &mut self,
        time: f64,
        cancelled: impl Fn() -> bool,
    ) -> io::Result<Option<Picture>> {
        let reset = self
            .last
            .is_none_or(|last| time < last || time - last > 0.5);
        if reset && (time > 0. || self.last.is_some()) {
            self.reader.seek(time)?;
            self.pending = None;
        }
        self.last = Some(time);
        let mut result = None;
        loop {
            if cancelled() {
                return Ok(None);
            }
            let Some((pts, w, h)) = (match self.pending.take() {
                Some(f) => Some(f),
                None => self.reader.next()?,
            }) else {
                break;
            };
            if pts > time + 0.00001 && (result.is_some() || !reset) {
                self.pending = Some((pts, w, h));
                break;
            }
            if !(1..=4096).contains(&w) || !(1..=2304).contains(&h) {
                return Err(io::Error::other("Unsupported picture size"));
            }
            // A seek may decode a whole GOP. Convert only the frame that will be displayed.
            unsafe { ya_hold(self.reader.ptr) }
            result = Some((pts, w, h));
            if pts >= time - 0.00001 {
                break;
            }
        }
        let Some((pts, w, h)) = result else {
            return if reset {
                Err(io::Error::other("Missing video frame"))
            } else {
                Ok(None)
            };
        };
        let n = (w * h) as usize;
        let mut pixels = vec![0; n + 32];
        if unsafe { ya_pixels(self.reader.ptr, pixels.as_mut_ptr()) } != h {
            return Err(io::Error::other("Video conversion failed"));
        }
        pixels.truncate(n);
        Ok(Some(Picture {
            pixels,
            width: w as usize,
            height: h as usize,
            pts,
        }))
    }
}

pub struct Audio {
    reader: Reader,
    pcm: Vec<f32>,
    start: i64,
    end: i64,
    pos: i64,
    limit: i64,
    eof: bool,
}
impl Audio {
    pub fn open(path: &Path, index: Option<u32>) -> io::Result<Self> {
        Self::from_reader(Reader::open(path, 1, index)?)
    }
    #[cfg(not(target_os = "macos"))]
    pub(crate) fn aac(path: &Path) -> io::Result<Self> {
        Self::from_reader(Reader::open(path, 2, None)?)
    }
    fn from_reader(reader: Reader) -> io::Result<Self> {
        let limit = (reader.duration * 48000.).round() as i64 * 2;
        Ok(Self {
            reader,
            pcm: vec![0.; 65536],
            start: 0,
            end: 0,
            pos: 0,
            limit,
            eof: false,
        })
    }
}
impl Iterator for Audio {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        if self.pos >= self.limit {
            return None;
        }
        while !self.eof && self.pos >= self.end {
            let packet = self.reader.next();
            #[cfg(test)]
            if let Err(error) = &packet {
                eprintln!("Audio packet at sample {}: {error}", self.pos);
            }
            let Some((pts, _, _)) = packet.ok()? else {
                self.eof = true;
                break;
            };
            let convert = |pcm: &mut [f32]| unsafe {
                ya_pcm(self.reader.ptr, pcm.as_mut_ptr(), (pcm.len() / 2) as i32)
            };
            let mut frames = convert(&mut self.pcm);
            // A single native sample may contain multiple decoded AAC packets.
            if frames > (self.pcm.len() / 2) as i32 && frames <= 800_000 {
                self.pcm.resize(frames as usize * 2, 0.);
                frames = convert(&mut self.pcm);
            }
            if !(0..=(self.pcm.len() / 2) as i32).contains(&frames)
                || pts.abs() > crate::playlist::MAX_SECONDS
            {
                #[cfg(test)]
                eprintln!("Invalid audio conversion at {pts}s: {frames} frames");
                return None;
            }
            let sample = (pts * 48000.).round() as i64 * 2;
            // Millisecond container rounding must not insert silence between packets.
            self.start = if self.end != 0 && (sample - self.end).abs() < 192 {
                self.end
            } else {
                sample
            };
            self.end = self.start + 2 * i64::from(frames);
        }
        let sample = if self.eof || self.pos < self.start {
            0.
        } else {
            self.pcm[(self.pos - self.start) as usize]
        };
        self.pos += 1;
        Some(sample)
    }
}
impl Source for Audio {
    fn channels(&self) -> ChannelCount {
        ChannelCount::new(2).unwrap()
    }
    fn sample_rate(&self) -> SampleRate {
        SampleRate::new(48000).unwrap()
    }
    fn current_span_len(&self) -> Option<usize> {
        None
    }
    fn total_duration(&self) -> Option<Duration> {
        Some(Duration::from_secs_f64(self.reader.duration))
    }
    fn try_seek(&mut self, pos: Duration) -> Result<(), SeekError> {
        self.reader
            .seek((pos.as_secs_f64() - 0.25).max(0.))
            .map_err(|e| SeekError::Other(std::sync::Arc::new(e)))?;
        self.pos = (pos.as_secs_f64() * 48000.).round() as i64 * 2;
        self.end = 0;
        self.eof = false;
        Ok(())
    }
}

#[test]
fn movie_codec_sync() -> io::Result<()> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/fixtures");
    let blocked = dir.join("plugin-test.avi");
    assert!(Video::open(&blocked).is_err());
    assert!(Audio::open(&blocked, None).is_err());
    for name in [
        "clip.mp4",
        "sync-hevc.mp4",
        "plugin-test.mkv",
        "sync-hevc.mkv",
    ] {
        let path = dir.join(name);
        eprintln!("Checking system playback for {name}");
        let video = Video::open(&path);
        if cfg!(target_os = "macos") {
            assert!(video.is_err(), "The bundled reader must not decode {name}");
            continue;
        }
        if video.is_err()
            && (name != "clip.mp4" || std::env::var_os("YARIXAMP_TEST_SYSTEM_CODECS").is_none())
        {
            eprintln!("System video decoder unavailable for {name}");
            continue;
        }
        let mut video = video?;
        assert!(video.picture(0., || false)?.is_some());
        assert!(video.picture(0.75, || false)?.is_some());
        let mut audio = Audio::open(&path, None)?;
        assert!(
            audio.by_ref().take(96000).any(|x| x.abs() > 0.001),
            "{name}"
        );
    }
    for name in [
        "sync-open.mkv",
        "sync-open.avi",
        "open-dual.mkv",
        "open-dual.mov",
        "open-dual.mp4",
    ] {
        let path = dir.join(name);
        eprintln!("Checking bundled playback for {name}");
        let mut video = Video::open(&path)?;
        let mut audio = Audio::open(&path, None)?;
        audio.pcm.truncate(2);
        let samples_per_second =
            f64::from(audio.sample_rate().get()) * f64::from(audio.channels().get());
        assert!(video.picture(0., || false)?.is_some());
        assert!(
            audio.by_ref().take(48000).any(|x| x.abs() > 0.001),
            "{name}"
        );
        if name == "open-dual.mkv" {
            let tracks = video.tracks(false);
            assert_eq!(video.tracks(true).len(), 1);
            video.picture(0.4, || false)?;
            assert!(
                video
                    .take_captions()
                    .iter()
                    .any(|(_, cue)| cue.start == 0. && cue.end == 1. && !cue.text.is_empty())
            );
            assert_eq!(tracks.len(), 2);
            assert!(
                Audio::open(&path, Some(tracks[1].0))?
                    .take(48000)
                    .any(|x| x.abs() > 0.001)
            );
        }
        if !name.starts_with("sync-") {
            continue;
        }
        for second in [1, 9, 4] {
            let start = second as f64 - 0.24;
            audio.try_seek(Duration::from_secs_f64(start)).unwrap();
            let sample = audio
                .by_ref()
                .take(48000)
                .position(|x| x.abs() > 0.04)
                .expect(name);
            let sound = start + sample as f64 / samples_per_second;
            let mut flash = None;
            for i in 0..12 {
                let target = start + i as f64 / 25.;
                if let Some(pic) = video.picture(target, || false)?
                    && pic.pixels[0] & 255 > 180
                {
                    flash = Some(pic.pts);
                    break;
                }
            }
            let picture = flash.expect(name);
            println!("{name} audio={sound:.4} video={picture:.4}");
            assert!(
                (picture - sound).abs() <= 0.080 && (picture - second as f64).abs() <= 0.080,
                "{name}"
            );
        }
    }
    Ok(())
}

#[test]
#[ignore = "requires scripts/tests/movie_soak.sh"]
fn movie_uhd_soak() -> io::Result<()> {
    use std::time::Instant;
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../build/uhd-soak.mkv");
    let mut video = Video::open(&path)?;
    let mut audio = Audio::open(&path, None)?;
    let seconds: usize =
        std::env::var("YARIXAMP_VIDEO_SOAK_SECONDS").map_or(600, |s| s.parse().unwrap());
    assert!((4..=600).contains(&seconds));
    let paced = std::env::var_os("YARIXAMP_PACE_VIDEO").is_some();
    let mut costs = Vec::new();
    let mut worst_sync = 0_f64;
    let mut max_late = 0_f64;
    let mut late_at = 0.;
    let mut backlog = 0_f64;
    let start = Instant::now();
    for second in 0..seconds {
        let mut tone = None;
        let mut flash = None;
        for i in 0..30 {
            let tick = Instant::now();
            let t = second as f64 + i as f64 / 30.;
            for j in 0..3200 {
                if audio.next().expect("early audio EOF").abs() > 0.04 && tone.is_none() {
                    tone = Some(t + j as f64 / 96000.);
                }
            }
            let frame = video.picture(t + 0.001, || false)?.expect("missing frame");
            assert_eq!((frame.width, frame.height), (3840, 2160));
            assert!((frame.pts - t).abs() < 0.002, "{t}: {}", frame.pts);
            if frame.pixels[0] & 255 > 180 {
                flash.get_or_insert(frame.pts);
            } else {
                assert!(i >= 3, "missing flash at {t}");
            }
            if i >= 4 {
                assert!(frame.pixels[0] & 255 < 80);
            }
            drop(frame);
            let cost = tick.elapsed().as_secs_f64();
            costs.push(cost);
            let deadline = Duration::from_secs_f64(t + 1. / 30.);
            if paced {
                let elapsed = start.elapsed();
                backlog = elapsed.saturating_sub(deadline).as_secs_f64();
                std::thread::sleep(deadline.saturating_sub(elapsed));
            } else {
                backlog = (backlog + cost - 1. / 30.).max(0.);
            }
            if backlog > max_late {
                max_late = backlog;
                late_at = t;
            }
        }
        let drift = (tone.expect("missing tone") - flash.expect("missing flash")).abs();
        worst_sync = worst_sync.max(drift);
        assert!(drift <= 0.080, "{second}: drift {drift}");
        if (second + 1) % 60 == 0 {
            println!(
                "{}s decoded in {:?}, max drift {worst_sync:.4}s",
                second + 1,
                start.elapsed()
            );
        }
    }
    costs.sort_unstable_by(f64::total_cmp);
    println!(
        "{} frames in {:.2}s, p95 {:.1} ms, max {:.1} ms, peak backlog {:.1} ms at {late_at:.3}s, A/V max {:.1} ms",
        costs.len(),
        start.elapsed().as_secs_f64(),
        costs[costs.len() * 95 / 100] * 1000.,
        costs.last().unwrap() * 1000.,
        max_late * 1000.,
        worst_sync * 1000.
    );
    for second in [599., 61., 301.] {
        let before = Instant::now();
        audio
            .try_seek(Duration::from_secs_f64(second - 0.25))
            .unwrap();
        let index = audio
            .by_ref()
            .take(48000)
            .position(|x| x.abs() > 0.04)
            .expect("missing tone after seek");
        let sound = second - 0.25 + index as f64 / 96000.;
        let pic = video
            .picture(second, || false)?
            .expect("missing picture after seek");
        assert!(pic.pixels[0] & 255 > 180);
        println!(
            "seek {second}s in {:?}, audio {sound:.4}, video {:.4}",
            before.elapsed(),
            pic.pts
        );
        assert!((pic.pts - second).abs() < 0.002 && (pic.pts - sound).abs() <= 0.080);
    }
    assert!(max_late < 0.5, "4K30 fell behind by {max_late:.3}s");
    Ok(())
}
