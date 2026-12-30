//! Output negotiation runs on the control thread before publishing a new deck.
use super::*;
use rodio::{ChannelCount, SampleRate, mixer::Mixer};

#[cfg(target_os = "android")]
mod android;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(windows)]
mod windows;

#[derive(Clone, Copy, Debug, Default, serde::Deserialize, serde::Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum OutputMode {
    #[default]
    System,
    Follow,
    BitPerfect,
}

impl OutputMode {
    pub fn follows(self, id: Option<&str>) -> bool {
        self != Self::System
            || id.is_some_and(|s| s.starts_with("exclusive:") || s.starts_with("asio:"))
    }
}

impl PreparedTrack {
    pub fn format(&self) -> (ChannelCount, SampleRate) {
        (self.source.channels(), self.source.sample_rate())
    }
}

pub struct Output {
    pinned_default: Option<String>,
    bus: Mixer,
    channels: ChannelCount,
    rate: SampleRate,
    _stream: Box<dyn std::any::Any>,
    #[cfg(target_os = "macos")]
    lease: Option<macos::Lease>,
    failed: Arc<AtomicBool>,
}

impl Output {
    pub fn mixer(&self) -> &Mixer {
        &self.bus
    }
    pub fn channels(&self) -> ChannelCount {
        self.channels
    }
    pub fn rate(&self) -> SampleRate {
        self.rate
    }
    pub fn failed(&self) -> bool {
        #[cfg(target_os = "macos")]
        if self.lease.as_ref().is_some_and(|l| !l.valid()) {
            self.failed.store(true, Ordering::Relaxed);
        }
        self.failed.load(Ordering::Relaxed)
    }
    pub fn system(mut sink: MixerDeviceSink) -> Self {
        sink.log_on_drop(false);
        Self {
            channels: sink.config().channel_count(),
            rate: sink.config().sample_rate(),
            pinned_default: None,
            bus: sink.mixer().clone(),
            _stream: Box::new(sink),
            #[cfg(target_os = "macos")]
            lease: None,
            failed: Arc::default(),
        }
    }

    #[cfg(target_os = "android")]
    pub fn android_usb(
        (channels, rate): PcmFormat,
        start: impl FnOnce(
            Box<dyn Iterator<Item = f32> + Send>,
            Arc<AtomicBool>,
        ) -> Result<Box<dyn std::any::Any>>,
    ) -> Result<Self> {
        if channels.get() != 2 {
            return Err("Bit-perfect requires stereo PCM".into());
        }
        let (bus, source) = rodio::mixer::mixer(channels, rate);
        let failed = Arc::<AtomicBool>::default();
        let stream = start(Box::new(source), failed.clone())?;
        Ok(Self {
            pinned_default: None,
            bus,
            channels,
            rate,
            _stream: stream,
            failed,
        })
    }

    /// The caller clears the slot on device or mode changes. Never follow a new
    /// system default at full volume while changing a running playlist's rate.
    pub fn switch_rate(
        session: &Session,
        slot: &mut Option<Self>,
        id: Option<&str>,
        mode: OutputMode,
        format: PcmFormat,
    ) -> Result<()> {
        if mode == OutputMode::BitPerfect && format.0.get() != 2 {
            return Err("Bit-perfect requires stereo PCM".into());
        }
        let mut pinned_default = None;
        if let Some(current) = slot {
            if current.failed() {
                *slot = None;
                return Err("Audio output lost. Check the device and restart playback.".into());
            }
            if current.rate() == format.1 {
                return Ok(());
            }
            if mode == OutputMode::BitPerfect {
                session.finish_direct_skip();
            }
            #[cfg(target_os = "macos")]
            if let Some(lease) = current.lease.take() {
                let channels = current.channels;
                *slot = None;
                *slot = Some(lease.start(format.1, channels)?);
                return Ok(());
            }
            pinned_default = current.pinned_default.take();
            *slot = None;
        }
        if mode == OutputMode::BitPerfect && id.is_none() && pinned_default.is_none() {
            let device = cpal::default_host()
                .default_output_device()
                .ok_or("Output unavailable")?;
            pinned_default = Some(device.id()?.to_string());
        }
        let mut next = Self::for_track(id.or(pinned_default.as_deref()), mode, format)?;
        next.pinned_default = pinned_default;
        *slot = Some(next);
        Ok(())
    }

    pub fn for_track(
        id: Option<&str>,
        mode: OutputMode,
        format: (ChannelCount, SampleRate),
    ) -> Result<Self> {
        #[cfg(target_os = "android")]
        if id.is_none() && mode != OutputMode::BitPerfect {
            return android::open(mode, format.1);
        }
        if !mode.follows(id) {
            return Ok(Self::system(open_interactive_output(id)?));
        }
        let (channels, rate) = format;
        let exact = mode == OutputMode::BitPerfect;
        if exact && channels.get() != 2 {
            return Err("Bit-perfect requires stereo PCM".into());
        }
        #[cfg(windows)]
        if exact || id.is_some_and(|v| v.starts_with("exclusive:") || v.starts_with("asio:")) {
            return windows::open(id, rate, exact);
        }
        #[cfg(target_os = "android")]
        if exact {
            return Err("Bit-perfect requires a USB mixer route".into());
        }
        let host = cpal::default_host();
        let device = match id {
            Some(s) => host.device_by_id(&s.parse()?),
            None => host.default_output_device(),
        }
        .ok_or("Output unavailable")?;
        #[cfg(target_os = "macos")]
        {
            let channels = if exact {
                channels
            } else {
                device.default_output_config()?.channels().try_into()?
            };
            macos::Lease::acquire(device, exact)?.start(rate, channels)
        }
        #[cfg(not(target_os = "macos"))]
        {
            #[cfg(target_os = "linux")]
            if exact && !device.id()?.1.starts_with("hw:") {
                return Err("Bit-perfect requires a direct ALSA hw: output".into());
            }
            #[cfg(target_os = "linux")]
            let use_i24 = exact
                && !device.supported_output_configs()?.any(|config| {
                    config.sample_format() == cpal::SampleFormat::I32
                        && config.channels() == 2
                        && (config.min_sample_rate()..=config.max_sample_rate())
                            .contains(&rate.get())
                });
            let mut builder = DeviceSinkBuilder::from_device(device)?.with_sample_rate(rate);
            if exact {
                builder = builder.with_channels(channels);
                #[cfg(target_os = "linux")]
                {
                    builder = builder.with_sample_format(if use_i24 {
                        cpal::SampleFormat::I24
                    } else {
                        cpal::SampleFormat::I32
                    });
                }
            }
            Self::from_builder(builder, rate)
        }
    }

    fn from_builder(builder: DeviceSinkBuilder, rate: SampleRate) -> Result<Self> {
        let failed = Arc::new(AtomicBool::new(false));
        let signal = failed.clone();
        let sink = builder
            .with_error_callback(move |_| signal.store(true, Ordering::Relaxed))
            .open_stream()
            .map_err(|e| format!("Cannot open {rate} Hz: {e}"))?;
        let mut output = Self::system(sink);
        output.failed = failed;
        Ok(output)
    }
}

#[cfg(windows)]
pub(super) fn extra_devices(entries: &mut Vec<(String, String)>) {
    let exclusive: Vec<_> = entries
        .iter()
        .map(|(id, name)| {
            (
                format!("exclusive:{id}"),
                format!("WASAPI Exclusive · {name}"),
            )
        })
        .collect();
    entries.extend(exclusive);
    entries.extend(windows::devices());
}

#[test]
fn exact_pcm_survives_effects_and_track_changes() {
    use rodio::buffer::SamplesBuffer;
    let stereo = ChannelCount::new(2).unwrap();
    let mut session = Session::default();
    session.set_output_channels(stereo);
    session.set_bit_perfect(true);
    session.set_fades(0.5, 0.5);
    session.player().set_balance(-0.7);
    session.player().set_preamp(-12.);
    session.player().set_reverb(75., 2);
    session.player().set_speed(1.5, 1.);
    for hz in [44100, 48000, 96000] {
        let rate = SampleRate::new(hz).unwrap();
        let (bus, mut output) = rodio::mixer::mixer(stereo, rate);
        let pcm = [-8388608, 8388607, -1, 1, 0, 65535].map(|s| s as f32 / 8388608.);
        let source = |channels| Box::new(SamplesBuffer::new(channels, rate, pcm.repeat(2048)));
        session.player().set_volume(0.5);
        assert!(session.load(&bus, source(stereo), false, 0.).is_err());
        session.player().set_volume(1.);
        assert!(
            session
                .load(&bus, source(ChannelCount::new(6).unwrap()), false, 0.)
                .is_err()
        );
        for _ in 0..2 {
            session.load(&bus, source(stereo), false, 1.).unwrap();
            assert_eq!(session.tick(1.), None);
            assert_eq!(
                output.by_ref().take(6002).collect::<Vec<_>>(),
                pcm.repeat(1001)[..6002]
            );
        }
    }
}

#[test]
fn disconnected_output_cannot_reopen_on_skip() {
    let stereo = ChannelCount::new(2).unwrap();
    let rate = SampleRate::new(44100).unwrap();
    for hz in [44100, 96000] {
        let (bus, source) = rodio::mixer::mixer(stereo, rate);
        let failed = Arc::<AtomicBool>::default();
        let mut slot = Some(Output {
            bus,
            channels: stereo,
            rate,
            failed: failed.clone(),
            _stream: Box::new(source),
            pinned_default: Some("disconnected".into()),
            #[cfg(target_os = "macos")]
            lease: None,
        });
        Output::switch_rate(
            &Session::default(),
            &mut slot,
            None,
            OutputMode::BitPerfect,
            (stereo, rate),
        )
        .unwrap();
        failed.store(true, Ordering::Release);
        let err = Output::switch_rate(
            &Session::default(),
            &mut slot,
            None,
            OutputMode::BitPerfect,
            (stereo, SampleRate::new(hz).unwrap()),
        )
        .unwrap_err();
        assert!(err.to_string().contains("output lost") && slot.is_none());
    }
}

#[test]
fn rapid_direct_skips_finish_the_stereo_frame() {
    use rodio::buffer::SamplesBuffer;
    let stereo = ChannelCount::new(2).unwrap();
    let rate = SampleRate::new(48000).unwrap();
    let (bus, mut output) = rodio::mixer::mixer(stereo, rate);
    let mut session = Session::default();
    session.set_output_channels(stereo);
    session.set_bit_perfect(true);
    let mut previous = None;
    for n in 1..=128 {
        let left = n as f32 / 256.;
        let source = SamplesBuffer::new(stereo, rate, [left, -left].repeat(4096));
        session.load(&bus, Box::new(source), false, 0.).unwrap();
        if let Some(right) = previous {
            assert_eq!(output.next(), Some(right));
        }
        assert_eq!(output.next(), Some(left));
        previous = Some(-left);
    }
}

#[test]
fn manual_rate_change_only_shortens_the_old_track_at_a_stereo_boundary() {
    let channels = ChannelCount::new(2).unwrap();
    let rate = SampleRate::new(48000).unwrap();
    let session = Session::default();
    for (pcm, expected) in [
        (vec![0.6, -0.4, 0., 0.8, 0.003, -0.002, -0.7, 0.9], 6),
        (vec![0.8; 960], 288),
    ] {
        let mut fx = Effects::new(
            Box::new(rodio::buffer::SamplesBuffer::new(
                channels,
                rate,
                pcm.clone(),
            )),
            session.player.controls.clone(),
        )
        .unwrap();
        fx.direct = true;
        fx.clock.ending.store(true, Ordering::Release);
        assert_eq!(fx.collect::<Vec<_>>(), pcm[..expected]);
    }
}
