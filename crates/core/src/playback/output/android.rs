use super::*;
use ndk::audio::{
    AudioCallbackResult, AudioFormat, AudioStream, AudioStreamBuilder, AudioStreamState,
};

struct Stream(AudioStream);

impl Drop for Stream {
    fn drop(&mut self) {
        // Android 11's legacy AAudio backend can destroy the stream during an AudioTrack callback.
        if self.0.request_stop().is_ok() {
            let _ = self
                .0
                .wait_for_state_change(AudioStreamState::Stopping, 500_000_000);
        }
    }
}

pub(super) fn open(mode: OutputMode, track_rate: SampleRate) -> Result<Output> {
    let rate = if mode == OutputMode::Follow {
        track_rate
    } else {
        let device = cpal::default_host()
            .default_output_device()
            .ok_or("Output unavailable")?;
        SampleRate::new(device.default_output_config()?.sample_rate())
            .ok_or("Invalid device rate")?
    };
    let channels = ChannelCount::new(2).unwrap();
    let (bus, mut source) = rodio::mixer::mixer(channels, rate);
    let failed = Arc::<AtomicBool>::default();
    let signal = failed.clone();
    let stream = AudioStreamBuilder::new()?
        .channel_count(2)
        .format(AudioFormat::PCM_Float)
        .sample_rate(rate.get().try_into()?)
        .error_callback(Box::new(move |_, _| signal.store(true, Ordering::Relaxed)))
        .data_callback(Box::new(move |_, data, frames| {
            // AAudio supplies a writable interleaved stereo float buffer for this callback.
            let samples =
                unsafe { std::slice::from_raw_parts_mut(data.cast::<f32>(), frames as usize * 2) };
            for sample in samples {
                *sample = source.next().unwrap_or_default();
            }
            AudioCallbackResult::Continue
        }))
        .open_stream()?;
    if stream.channel_count() != 2
        || stream.format() != AudioFormat::PCM_Float
        || stream.sample_rate() != rate.get() as i32
    {
        return Err("Unsupported Android output format".into());
    }
    stream.request_start()?;
    Ok(Output {
        pinned_default: None,
        bus,
        channels,
        rate,
        _stream: Box::new(Stream(stream)),
        failed,
    })
}

impl Output {
    pub fn android_device_id(&self) -> i32 {
        self._stream
            .downcast_ref::<Stream>()
            .map_or(0, |stream| stream.0.device_id())
    }
}
