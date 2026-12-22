//! Explicit CLI streams. Only the producer touches the HTTP reader and decoder.
use crate::audio::stream::Radio;
use rodio::{Decoder, Source};
use std::{
    io::{self, Read},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::Duration,
};
use symphonia_core::io::ReadOnlySource;
use url::Url;

struct Icy<R> {
    reader: R,
    interval: usize,
    left: usize,
}
impl<R: Read> Read for Icy<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.interval == 0 || buf.is_empty() {
            return self.reader.read(buf);
        }
        if self.left == 0 {
            let mut size = [0];
            self.reader.read_exact(&mut size)?;
            self.reader
                .read_exact(&mut [0; 4080][..size[0] as usize * 16])?;
            self.left = self.interval;
        }
        let n = buf.len().min(self.left);
        let got = self.reader.read(&mut buf[..n])?;
        self.left -= got;
        Ok(got)
    }
}

fn connect(address: &str) -> Result<impl Source + Send + 'static, &'static str> {
    let url = Url::parse(address).map_err(|_| "invalid stream address")?;
    if !matches!(url.scheme(), "http" | "https")
        || url.host().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return Err("expected an HTTP(S) audio URL without credentials");
    }
    let timeout = Some(Duration::from_secs(12));
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .https_only(url.scheme() == "https")
        .timeout_resolve(timeout)
        .timeout_connect(timeout)
        .timeout_recv_response(timeout)
        .timeout_per_read(timeout)
        .max_redirects(4)
        .build()
        .into();
    let response = agent
        .get(url.as_str())
        .header("Icy-MetaData", "0")
        .call()
        .map_err(|_| "could not open HTTP audio stream")?;
    let interval = match response.headers().get("icy-metaint") {
        None => 0,
        Some(v) => v
            .to_str()
            .ok()
            .and_then(|s| s.parse::<usize>().ok())
            .ok_or("invalid ICY interval")?,
    };
    let reader = Icy {
        reader: response.into_body().into_reader(),
        interval,
        left: interval,
    };
    Decoder::builder()
        .with_data(ReadOnlySource::new(reader))
        .with_seekable(false)
        .with_gapless(false)
        .build()
        .map_err(|_| "unsupported or invalid stream (use a direct audio URL)")
}

struct Live {
    pcm: Arc<Radio>,
    done: Arc<AtomicBool>,
    rate: rodio::SampleRate,
    block: [[f32; 512]; 2],
    index: usize,
    end: usize,
}

impl Iterator for Live {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        if self.index == self.end {
            let done = self.done.load(Ordering::Acquire);
            let count = self.pcm.queued().min(512) as usize;
            if done && count == 0 {
                return None;
            }
            let n = if count == 0 { 512 } else { count };
            let [l, r] = &mut self.block;
            self.pcm.pull(&mut l[..n], &mut r[..n]);
            self.index = 0;
            self.end = 2 * n;
        }
        let i = self.index;
        self.index += 1;
        Some(self.block[i % 2][i / 2])
    }
}
impl Source for Live {
    fn current_span_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> rodio::ChannelCount {
        2.try_into().unwrap()
    }
    fn sample_rate(&self) -> rodio::SampleRate {
        self.rate
    }
    fn total_duration(&self) -> Option<Duration> {
        None
    }
}

pub fn open(address: &str) -> Result<Box<dyn Source + Send>, &'static str> {
    let (tx, rx) = std::sync::mpsc::sync_channel(1);
    let address = address.to_owned();
    thread::spawn(move || {
        if let Err(error) = produce(&address, &tx) {
            let _ = tx.send(Err(error));
        }
    });
    let live = rx
        .recv_timeout(Duration::from_secs(20))
        .map_err(|_| "no playable stream data")??;
    live.pcm.play();
    Ok(Box::new(live))
}

fn produce(
    address: &str,
    tx: &std::sync::mpsc::SyncSender<Result<Live, &'static str>>,
) -> Result<(), &'static str> {
    let mut decoder = connect(address)?;
    let rate = decoder.sample_rate();
    let channels = decoder.channels();
    if channels.get() > 2 || !(8000..=192000).contains(&rate.get()) {
        return Err("unsupported stream format");
    }
    let pcm = Arc::new(Radio::new(rate.get(), rate.get() as usize * 3));
    let done = Arc::new(AtomicBool::new(false));
    let mut waiting = Some(Live {
        pcm: pcm.clone(),
        done: done.clone(),
        rate,
        block: [[0.; 512]; 2],
        index: 0,
        end: 0,
    });
    let mut left = [0.; 1024];
    let mut right = [0.; 1024];

    loop {
        if Arc::strong_count(&pcm) == 1 {
            return Ok(());
        }
        let mut n = 0;
        while n < left.len() {
            let Some(l) = decoder.next() else { break };
            let r = if channels.get() == 1 {
                l
            } else {
                let Some(r) = decoder.next() else { break };
                r
            };
            left[n] = l;
            right[n] = r;
            n += 1;
        }
        if n == 0 || decoder.channels() != channels || decoder.sample_rate() != rate {
            break;
        }
        while !pcm.push(&left[..n], &right[..n]) {
            if Arc::strong_count(&pcm) == 1 {
                return Ok(());
            }
            thread::sleep(Duration::from_millis(10));
        }
        if pcm.queued() >= u64::from(rate.get()) * 3 / 4
            && let Some(live) = waiting.take()
            && tx.send(Ok(live)).is_err()
        {
            return Ok(());
        }
    }
    done.store(true, Ordering::Release);
    if let Some(live) = waiting {
        if pcm.queued() == 0 {
            return Err("empty audio stream");
        }
        let _ = tx.send(Ok(live));
    }
    Ok(())
}
