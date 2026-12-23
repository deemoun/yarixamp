use super::*;
use std::{
    os::unix::fs::FileExt,
    sync::{
        Arc,
        atomic::{
            AtomicBool,
            Ordering::{Acquire, Relaxed, Release},
        },
    },
    thread,
    time::Duration,
};
use yarixamp_core::playback::external::{External, FRAMES};

pub(super) struct Bridge {
    pub audio: Arc<External>,
    running: Arc<AtomicBool>,
    worker: Option<thread::JoinHandle<()>>,
}
impl Drop for Bridge {
    fn drop(&mut self) {
        self.running.store(false, Release);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

impl Bridge {
    pub fn start(audio: Arc<External>, playing: Arc<AtomicBool>) -> Result<(Self, Value)> {
        let ring = audio.attach().ok_or("Unsupported plug-in audio format")?;
        let base = super::cache_root()?;
        let file = tempfile::Builder::new().suffix(".ring").tempfile_in(base)?;
        let channels = audio.channels;
        let size = (FRAMES * channels * 4) as u64;
        file.as_file().set_len(4096 + size * 2)?;
        let header = [
            0x5244414Du32,
            1,
            audio.rate,
            channels as u32,
            FRAMES as u32,
            ring.latency as u32,
        ];
        for (i, v) in header.iter().enumerate() {
            file.as_file()
                .write_all_at(&v.to_le_bytes(), i as u64 * 4)?
        }
        let event = json!({"event":"audio_ready","stream":"process","rate":audio.rate,"channels":channels,"format":"f32","path":file.path(),"frames":FRAMES,"latency":ring.latency});
        let running = Arc::new(AtomicBool::new(true));
        let go = running.clone();
        let source = audio.clone();
        let worker = thread::spawn(move || {
            let r = source.ring.get().unwrap();
            let file_ref = file.as_file();
            let origin = r.written.load(Acquire);
            r.processed.store(0, Release);
            r.enabled.store(true, Release);
            let pump = || -> std::io::Result<()> {
                let mut sent = 0usize;
                let mut done = 0usize;
                let mut buf = vec![0; 4096 * channels * 4];
                while go.load(Acquire) {
                    if !playing.load(Acquire) {
                        thread::sleep(Duration::from_millis(20));
                        continue;
                    }
                    let now = (r.written.load(Acquire) - origin) as usize;
                    sent = sent.max(now.saturating_sub(FRAMES));
                    while sent < now {
                        let n = (now - sent).min(FRAMES - sent % FRAMES).min(4096);
                        let bytes = &mut buf[..n * channels * 4];
                        for (i, b) in bytes.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                            let j = ((sent + origin as usize) * channels + i) % r.input.len();
                            b.copy_from_slice(&r.input[j].load(Relaxed).to_le_bytes())
                        }
                        file_ref
                            .write_all_at(bytes, 4096 + (sent % FRAMES * channels * 4) as u64)?;
                        sent += n;
                        file_ref.write_all_at(&(sent as u64).to_le_bytes(), 64)?;
                    }
                    let mut count = [0; 8];
                    file_ref.read_exact_at(&mut count, 128)?;
                    let ready = u64::from_le_bytes(count) as usize;
                    if ready > sent || ready < done {
                        return Err(std::io::Error::other("Invalid DSP frame counter"));
                    }
                    done = done.max(ready.saturating_sub(FRAMES));
                    while done < ready {
                        let n = (ready - done).min(FRAMES - done % FRAMES).min(4096);
                        let bytes = &mut buf[..n * channels * 4];
                        file_ref.read_exact_at(
                            bytes,
                            4096 + size + (done % FRAMES * channels * 4) as u64,
                        )?;
                        for (i, b) in bytes.as_chunks::<4>().0.iter().enumerate() {
                            let j = ((done + origin as usize) * channels + i) % r.output.len();
                            r.output[j].store(u32::from_le_bytes(*b), Relaxed)
                        }
                        done += n;
                        r.processed.store(done as u64 + origin, Release);
                    }
                    thread::sleep(Duration::from_millis(2));
                }
                Ok(())
            };
            if let Err(e) = pump() {
                eprintln!("DSP bypassed: {e}")
            }
            r.enabled.store(false, Release);
        });
        Ok((
            Self {
                audio,
                running,
                worker: Some(worker),
            },
            event,
        ))
    }
}

#[test]
#[ignore = "Requires signed Enhancer, an audio device and a silent WAV"]
fn device_transitions() -> Result<()> {
    use std::time::Instant;
    use yarixamp_core::playback::{self, Session};
    let mut tracks = Vec::new();
    playback::add(&mut tracks, std::env::var("YARIXAMP_SILENT_AUDIO")?)?;
    let mut track = tracks.remove(0);
    let mut sink = playback::open_output(None)?;
    sink.log_on_drop(false);
    for crossfade in [0., 0.4] {
        let (mut host, rx) = super::tests::enhancer()?;
        let Event::Command(v) = rx.recv_timeout(Duration::from_secs(4))? else {
            panic!("Enhancer exited")
        };
        assert_eq!(v["cmd"], "audio_subscribe");
        let mut player = Session::default();
        player.player().set_volume(0.);
        track.start = 0.;
        track.end = Some(1.2);
        player.load_track(sink.mixer(), &track, 0.)?;
        let mut state = State {
            status: yarixamp_core::player::Status::Playing,
            external: player.external(),
            ..Default::default()
        };
        publish(&mut host, None, &state);
        host.receive("audio_subscribe", &v, &state)?;
        track.start = 1.2;
        track.end = Some(2.4);
        if crossfade == 0. {
            player.prepare_next(&track)?;
        }
        let started = Instant::now();
        let id = player.player().track().id;
        let overlap = loop {
            assert!(started.elapsed() < Duration::from_secs(4));
            if let Some(value) = player.tick(crossfade) {
                break value;
            }
            thread::sleep(Duration::from_millis(5));
        };
        let processed = |s: &State| {
            s.external
                .as_ref()
                .unwrap()
                .attach()
                .unwrap()
                .processed
                .load(Acquire)
        };
        assert!(processed(&state) > 0);
        assert!((overlap - crossfade).abs() < 0.12);
        player.load_track(sink.mixer(), &track, overlap)?;
        assert_ne!(id, player.player().track().id);
        state.external = player.external();
        publish(&mut host, None, &state);
        while player.position() < 0.5 {
            assert!(started.elapsed() < Duration::from_secs(5));
            assert_eq!(player.tick(0.), None);
            thread::sleep(Duration::from_millis(5));
        }
        assert!(processed(&state) > 0);
        eprintln!(
            "DSP transition at {:.3}s, overlap {:.3}s",
            started.elapsed().as_secs_f64() - player.position(),
            overlap
        );
    }
    Ok(())
}
