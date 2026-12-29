//! Buffered PCM delivery. Desktop hosts can also isolate a stalled decoder in a child process.
use super::*;
#[cfg(not(target_os = "android"))]
use std::{
    io::{BufRead, Read, Write},
    process::{Child, Command, Stdio},
};
use std::{sync::mpsc, thread};

#[cfg(not(target_os = "android"))]
pub const ARG: &str = "--local-decoder";
const SAMPLES: usize = 4096;
#[cfg(not(target_os = "android"))]
const NEXT: u64 = u64::MAX;

/// Private stdin/stdout protocol. Never start the UI or open an audio device here.
#[cfg(not(target_os = "android"))]
pub fn run() -> Result<()> {
    let mut input = std::io::stdin().lock();
    let mut line = String::new();
    (&mut input).take(128 * 1024).read_line(&mut line)?;
    let (path, start, end, cutoff): (std::ffi::OsString, f64, Option<f64>, Option<f64>) =
        serde_json::from_str(&line)?;
    let name = path.to_string_lossy();
    if local_path(&name)? != Path::new(name.as_ref()) || !Path::new(&path).is_file() {
        return Err("Expected a local audio file".into());
    }
    let track = Track {
        path: path.into(),
        start,
        end,
        title: String::new(),
        artist: String::new(),
    };
    let mut source = track.open_audio(&AtomicBool::new(false), cutoff)?;
    let mut out = std::io::stdout().lock();
    out.write_all(&source.channels().get().to_le_bytes())?;
    out.write_all(&source.sample_rate().get().to_le_bytes())?;
    out.write_all(
        &source
            .total_duration()
            .map_or(NEXT, |d| d.as_nanos() as u64)
            .to_le_bytes(),
    )?;
    let mut data = [0; SAMPLES * 4];
    let mut command = [0; 8];
    loop {
        let mut len = 0;
        for (bytes, sample) in data.as_chunks_mut::<4>().0.iter_mut().zip(&mut source) {
            bytes.copy_from_slice(&sample.to_le_bytes());
            len += 4;
        }
        out.write_all(&(len as u32).to_le_bytes())?;
        out.write_all(&data[..len])?;
        out.flush()?;
        if input.read_exact(&mut command).is_err() {
            return Ok(());
        }
        let seek = u64::from_le_bytes(command);
        if seek != NEXT {
            source.try_seek(Duration::from_nanos(seek))?;
        }
    }
}

#[cfg(not(target_os = "android"))]
pub struct Decoder {
    child: Child,
    stop: Arc<AtomicBool>,
    relay: Option<thread::JoinHandle<()>>,
}

#[cfg(not(target_os = "android"))]
impl Drop for Decoder {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        let _ = self.child.kill();
        let _ = self.child.wait();
        if let Some(relay) = self.relay.take() {
            let _ = relay.join();
        }
    }
}

struct Block {
    generation: u64,
    bytes: [u8; SAMPLES * 4],
    len: usize,
}

#[cfg(not(target_os = "android"))]
impl Block {
    fn read(input: &mut impl Read, generation: u64) -> Result<Self> {
        let mut size = [0; 4];
        input.read_exact(&mut size)?;
        let len = u32::from_le_bytes(size) as usize;
        if len > SAMPLES * 4 || !len.is_multiple_of(4) {
            return Err("Invalid decoder block".into());
        }
        let mut bytes = [0; SAMPLES * 4];
        input.read_exact(&mut bytes[..len])?;
        Ok(Self {
            generation,
            bytes,
            len,
        })
    }
}

struct Pcm {
    channels: rodio::ChannelCount,
    rate: rodio::SampleRate,
    duration: Option<Duration>,
    generation: u64,
    seek: mpsc::Sender<(u64, Duration)>,
    blocks: mpsc::Receiver<Block>,
    block: Block,
    offset: usize,
    late: usize,
    clock: Option<Arc<SourceClock>>,
    padding: usize,
}

impl Iterator for Pcm {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        if self.padding > 0 {
            self.padding -= 1;
            return Some(0.);
        }
        while self.offset >= self.block.len || self.block.generation != self.generation {
            match self.blocks.try_recv() {
                Ok(block) if block.generation != self.generation => continue,
                Ok(block) if block.len == 0 => return None,
                Ok(block) => {
                    if let Some(clock) = &self.clock {
                        clock.buffering.store(false, Ordering::Relaxed);
                    }
                    self.offset = self.late.min(block.len);
                    self.late -= self.offset;
                    self.block = block;
                }
                Err(mpsc::TryRecvError::Empty) => {
                    if let Some(clock) = &self.clock {
                        // Insert a complete silent frame without consuming any late FLAC samples.
                        clock.buffering.store(true, Ordering::Relaxed);
                        self.padding = usize::from(self.channels.get()) - 1;
                    } else {
                        self.late += 4;
                    }
                    return Some(0.);
                }
                Err(mpsc::TryRecvError::Disconnected) => return None,
            }
        }
        let i = self.offset;
        self.offset += 4;
        Some(f32::from_le_bytes(
            self.block.bytes[i..i + 4].try_into().unwrap(),
        ))
    }
}

impl Source for Pcm {
    fn current_span_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> rodio::ChannelCount {
        self.channels
    }
    fn sample_rate(&self) -> rodio::SampleRate {
        self.rate
    }
    fn total_duration(&self) -> Option<Duration> {
        self.duration
    }
    fn try_seek(
        &mut self,
        position: Duration,
    ) -> std::result::Result<(), rodio::source::SeekError> {
        self.generation += 1;
        self.late = 0;
        self.padding = 0;
        self.seek.send((self.generation, position)).map_err(|_| {
            rodio::source::SeekError::NotSupported {
                underlying_source: "isolated decoder",
            }
        })
    }
}

// Keep demuxing, resampling and seeks off the device callback.
pub(super) fn buffer(
    mut source: Box<dyn Source + Send>,
    clock: Option<Arc<SourceClock>>,
) -> Result<Box<dyn Source + Send>> {
    let (tx, blocks) = mpsc::sync_channel(8);
    let (seek, commands) = mpsc::channel::<(u64, Duration)>();
    let channels = source.channels();
    let rate = source.sample_rate();
    let duration = source.total_duration();
    let samples = if clock.is_some() {
        SAMPLES - SAMPLES % usize::from(channels.get())
    } else {
        SAMPLES
    };
    thread::Builder::new().spawn(move || {
        let mut generation = 0;
        let mut eof = false;
        loop {
            let mut command = if eof {
                commands.recv().ok()
            } else {
                commands.try_recv().ok()
            };
            if eof && command.is_none() {
                break;
            }
            while let Ok(new) = commands.try_recv() {
                command = Some(new);
            }
            if let Some((id, pos)) = command {
                generation = id;
                if source.try_seek(pos).is_err() {
                    break;
                }
            }
            let mut block = Block {
                generation,
                bytes: [0; SAMPLES * 4],
                len: 0,
            };
            for (dst, v) in block
                .bytes
                .as_chunks_mut::<4>()
                .0
                .iter_mut()
                .take(samples)
                .zip(source.by_ref())
            {
                dst.copy_from_slice(&v.to_le_bytes());
                block.len += 4;
            }
            eof = block.len == 0;
            if tx.send(block).is_err() {
                break;
            }
        }
    })?;
    let block = blocks.recv()?;
    if block.len == 0 {
        return Err("Empty audio source".into());
    }
    Ok(Box::new(Pcm {
        channels,
        rate,
        duration,
        generation: 0,
        seek,
        blocks,
        block,
        offset: 0,
        late: 0,
        clock,
        padding: 0,
    }))
}

#[cfg(not(target_os = "android"))]
pub fn start(
    session: &Session,
    exe: &Path,
    track: Track,
    ready: mpsc::Sender<std::result::Result<PreparedTrack, String>>,
) -> Result<Decoder> {
    let mut command = Command::new(exe);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    let child = command
        .arg(ARG)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    let mut decoder = Decoder {
        child,
        stop: Arc::default(),
        relay: None,
    };
    let mut input = decoder.child.stdout.take().unwrap();
    let mut output = decoder.child.stdin.take().unwrap();
    let stop = decoder.stop.clone();
    let request = session.player.begin_load();
    let controls = session.player.controls.clone();
    let cutoff = if session.direct {
        None
    } else {
        session.silence_db
    };
    let gain = if session.direct {
        None
    } else {
        session.prepare_gain
    };
    decoder.relay = Some(thread::Builder::new().spawn(move || {
        let (tx, blocks) = mpsc::sync_channel(8);
        let (seek, commands) = mpsc::channel();
        let open = || -> Result<PreparedTrack> {
            writeln!(
                output,
                "{}",
                serde_json::to_string(&(track.path.as_os_str(), track.start, track.end, cutoff))?
            )?;
            let mut header = [0; 14];
            input.read_exact(&mut header)?;
            let nanos = u64::from_le_bytes(header[6..].try_into()?);
            let block = Block::read(&mut input, 0)?;
            if block.len == 0 {
                return Err("Empty audio".into());
            }
            let pcm = Pcm {
                channels: u16::from_le_bytes(header[..2].try_into()?).try_into()?,
                rate: u32::from_le_bytes(header[2..6].try_into()?).try_into()?,
                duration: (nanos != NEXT).then(|| Duration::from_nanos(nanos)),
                generation: 0,
                seek,
                blocks,
                block,
                offset: 0,
                late: 0,
                clock: None,
                padding: 0,
            };
            let source = Effects::new(Box::new(pcm), controls)?;
            if let Some(prepare) = gain {
                source.prepare_gain(&track.path, prepare, None);
            }
            Ok(PreparedTrack { request, source })
        };
        let result = open().map_err(|e| format!("Local decoder failed: {e}"));
        let failed = result.is_err();
        if ready.send(result).is_err() || failed {
            return;
        }
        let mut generation = 0;
        let mut eof = false;
        while !stop.load(Ordering::Relaxed) {
            let mut next = NEXT;
            // A short track can still be playing after the relay buffers its final block.
            if eof {
                match commands.recv_timeout(Duration::from_millis(10)) {
                    Ok((id, pos)) => {
                        generation = id;
                        next = pos.as_nanos() as u64;
                    }
                    Err(mpsc::RecvTimeoutError::Timeout) => continue,
                    Err(mpsc::RecvTimeoutError::Disconnected) => break,
                }
            }
            while let Ok((id, position)) = commands.try_recv() {
                generation = id;
                next = position.as_nanos() as u64;
            }
            if output.write_all(&next.to_le_bytes()).is_err() {
                break;
            }
            let Ok(mut block) = Block::read(&mut input, generation) else {
                break;
            };
            eof = block.len == 0;
            while !stop.load(Ordering::Relaxed) {
                match tx.try_send(block) {
                    Ok(()) => break,
                    Err(mpsc::TrySendError::Disconnected(_)) => return,
                    Err(mpsc::TrySendError::Full(b)) => {
                        block = b;
                        thread::sleep(Duration::from_millis(2));
                    }
                }
            }
        }
    })?);
    Ok(decoder)
}

#[test]
fn picker_stall_preserves_flac_samples_and_position() {
    let file = File::open(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../scripts/fixtures/tone.flac"
    ))
    .unwrap();
    let decoded = flac::decode(file).unwrap();
    let rate = decoded.sample_rate();
    let pcm: Vec<_> = decoded.collect();
    // Six channels also exercise a block size that would split a frame.
    for count in [1usize, 2, 6] {
        let channels = (count as u16).try_into().unwrap();
        let expected = &pcm[..pcm.len() - pcm.len() % count];
        let boundary = SAMPLES - SAMPLES % count;
        let (release, wait) = mpsc::channel();
        let first =
            rodio::buffer::SamplesBuffer::new(channels, rate, expected[..boundary].to_vec());
        let last = rodio::buffer::SamplesBuffer::new(channels, rate, expected[boundary..].to_vec());
        let source = rodio::source::from_iter(std::iter::once(first).chain(std::iter::once_with(
            move || {
                wait.recv().unwrap();
                last
            },
        )));
        let mut fx = Effects::new(Box::new(source), Default::default()).unwrap();
        fx.source = buffer(fx.source, Some(fx.clock.clone())).unwrap();
        assert!(
            fx.by_ref()
                .take(boundary)
                .eq(expected[..boundary].iter().copied())
        );
        let before = fx.frames;
        assert!(fx.by_ref().take(1024).all(|v| v == 0.));
        release.send(()).unwrap();
        assert_eq!(fx.frames, before);
        let deadline = std::time::Instant::now() + Duration::from_secs(2);
        let mut silence = 1024;
        for &sample in &expected[boundary..] {
            loop {
                let actual = fx.next().unwrap();
                if !fx.clock.buffering.load(Ordering::Relaxed) {
                    assert_eq!(actual, sample);
                    break;
                }
                assert!(std::time::Instant::now() < deadline);
                silence += 1;
                thread::yield_now();
            }
        }
        assert_eq!(silence % count, 0);
        assert_eq!(fx.frames as usize, expected.len() / count);
    }
}
