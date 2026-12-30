use super::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Visual {
    #[default]
    Spectrum,
    Waveform,
    Off,
}
impl Visual {
    pub fn next(self) -> Self {
        match self {
            Self::Spectrum => Self::Waveform,
            Self::Waveform => Self::Off,
            Self::Off => Self::Spectrum,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Sound {
    pub output_mode: OutputMode,
    pub visual: Visual,
    pub speed_percent: u16,
    pub pitch_semitones: i8,
    pub reverb_percent: u8,
    pub room: u8,
    pub lfe_percent: u8,
    pub fade_in: f64,
    pub fade_out: f64,
    pub crossfade: f64,
    pub silence_db: Option<f64>,
}
impl Default for Sound {
    fn default() -> Self {
        Self {
            output_mode: OutputMode::System,
            visual: Visual::Spectrum,
            speed_percent: 100,
            pitch_semitones: 0,
            reverb_percent: 0,
            room: 0,
            lfe_percent: 50,
            fade_in: 0.,
            fade_out: 0.,
            crossfade: 0.,
            silence_db: None,
        }
    }
}
impl Sound {
    pub fn valid(self) -> bool {
        (50..=300).contains(&self.speed_percent)
            && (-24..=24).contains(&self.pitch_semitones)
            && self.reverb_percent <= 100
            && self.room <= 6
            && self.lfe_percent <= 100
            && self.silence_db.is_none_or(|db| (-48.0..=0.).contains(&db))
            && [self.fade_in, self.fade_out, self.crossfade]
                .iter()
                .all(|s| (0.0..=60.).contains(s))
    }
    fn apply(self, session: &mut Session) {
        session.set_bit_perfect(self.output_mode == OutputMode::BitPerfect);
        #[cfg(target_os = "macos")]
        session.set_silence_cutoff(if self.output_mode == OutputMode::BitPerfect {
            None
        } else {
            self.silence_db
        });
        session.set_fades(self.fade_in, self.fade_out);
        let p = session.player();
        p.set_speed(
            self.speed_percent as f32 / 100.,
            self.pitch_semitones as f32,
        );
        p.set_lfe_mix(self.lfe_percent as f32);
        p.set_reverb(self.reverb_percent as f32, self.room as u32);
    }
    fn transitions(self) -> [f64; 3] {
        [self.fade_in, self.fade_out, self.crossfade]
    }
}

impl Audio {
    pub(super) fn sound(&mut self, sound: Sound) {
        if !sound.valid() {
            return;
        }
        if self.ui.sound.output_mode != sound.output_mode {
            if self.session.player().status() != Status::Stopped || self.ui.station.is_some() {
                self.ui.error = Some("Stop playback before changing output mode".into());
                return;
            }
            self.output = None;
        }
        if self.ui.sound.transitions() != sound.transitions() {
            self.session.cancel_preload();
        }
        if let Some(id) = self.ui.episode
            && sound.speed_percent != self.ui.sound.speed_percent
        {
            let key = self.feed_ids.get(&id).copied().unwrap_or(id);
            let rates = Arc::make_mut(&mut self.ui.podcast_speeds);
            rates.retain(|(k, _)| *k != key);
            rates.insert(0, (key, sound.speed_percent));
            rates.truncate(4096);
        }
        sound.apply(&mut self.session);
        self.ui.sound = sound;
    }
    pub(super) fn overlap(&self) -> f64 {
        if !self.follows_rate() && !self.stop_after && !self.ui.manual && self.queue.has_next() {
            self.ui.sound.crossfade
        } else {
            0.
        }
    }
    #[cfg(target_os = "macos")]
    pub(super) fn route_changed(&mut self, reason: u8) -> Result<()> {
        if self.output.is_none() {
            return Ok(());
        }
        if self.session.player().status() == Status::Stopped {
            self.output = None;
            return Ok(());
        }
        // Core Audio reports device list (0), default output (1) and wake (2).
        let missing = if let Some(id) = &self.ui.output {
            let present = playback::outputs()?.iter().any(|d| &d.0 == id);
            if present && reason != 2 {
                return Ok(());
            }
            !present
        } else {
            if reason == 0 {
                return Ok(());
            }
            false
        };
        let local = self.ui.station.is_none()
            && self.queue.current().is_some_and(|i| self.tracks[i].local());
        if !missing && local && self.switch_output(self.ui.output.clone()).is_ok() {
            return Ok(());
        }
        let position = self.session.position();
        self.handle(Command::Stop)?;
        self.session.tick(0.);
        self.output = None;
        if local {
            self.resume = Some(position);
        }
        self.ui.error =
            Some("Audio output changed. Select an available output and restart playback.".into());
        Ok(())
    }

    pub(super) fn switch_output(&mut self, id: Option<String>) -> Result<()> {
        if self.ui.station.is_some() {
            return Err("Stop the radio before switching devices".into());
        }
        let status = self.session.player().status();
        if status == Status::Stopped {
            self.output = None;
        } else if self.follows_rate() || self.ui.sound.output_mode.follows(id.as_deref()) {
            return Err("Stop playback before switching direct outputs".into());
        } else {
            #[cfg(target_os = "macos")]
            if self.buffering.is_some() || self.render.is_some() || self.conversion.is_some() {
                return Err("Stop this stream or converted track before switching devices".into());
            }
            let mut sink = playback::open_interactive_output(id.as_deref())?;
            sink.log_on_drop(false);
            let i = self.queue.current().ok_or("No active track")?;
            // Prepare a muted replacement before releasing the working device.
            let mut session = self.session.replacement();
            session.set_output_channels(sink.config().channel_count());
            session.enable_scope();
            self.ui.sound.apply(&mut session);
            let p = session.player();
            p.set_volume(0.);
            p.set_balance(self.ui.balance);
            p.enable_eq(self.ui.eq);
            p.set_preamp(self.ui.gains[0]);
            for (band, gain) in self.ui.gains[1..].iter().enumerate() {
                p.set_eq_band(band, *gain);
            }
            #[cfg(target_os = "macos")]
            if let Some(clip) = &self.ui.clip {
                let source = crate::video::source::Movie::buffered(
                    &self.tracks[i].track,
                    Some(clip.index),
                    "",
                    clip.window.clone(),
                    self.session.position(),
                )?;
                session.load(sink.mixer(), Box::new(source), false, 0.)?;
            } else {
                session.load_track(sink.mixer(), &self.tracks[i].track, 0.)?;
            }
            #[cfg(not(target_os = "macos"))]
            if let Some(id) = self
                .movie_audio
                .filter(|_| crate::list::movie(&self.tracks[i].track.path))
            {
                session.load(
                    sink.mixer(),
                    self.tracks[i].track.movie_audio(id)?,
                    false,
                    0.,
                )?;
            } else {
                session.load_track(sink.mixer(), &self.tracks[i].track, 0.)?;
            }
            let position = self.session.position();
            if position > 0. {
                session.seek(position)?;
            }
            if status == Status::Paused {
                session.player().pause();
            }
            session.player().set_volume(self.ui.volume);
            self.isolated = None;
            self.session = session;
            self.output = Some(playback::Output::system(sink));
        }
        self.ui.output = id;
        Ok(())
    }

    pub(super) fn visualize(&mut self) {
        if self.ui.status == Status::Stopped {
            self.ui.bars.fill(0.);
            self.ui.peaks.fill(0.);
            self.ui.wave.fill(0.);
            return;
        }
        match self.ui.sound.visual {
            Visual::Spectrum => {
                let bars = self.session.spectrum();
                for (i, level) in bars.into_iter().enumerate() {
                    self.ui.bars[i] = level.max(self.ui.bars[i] - 0.085);
                    self.ui.peaks[i] = level.max(self.ui.peaks[i] - 0.025);
                }
            }
            Visual::Waveform => self.ui.wave = self.session.waveform(),
            Visual::Off => {}
        }
    }
}

#[test]
fn controls_stay_silent_until_play() {
    let mut a = Audio::default();
    let sound = Sound {
        speed_percent: 150,
        pitch_semitones: 4,
        reverb_percent: 30,
        room: 3,
        crossfade: 2.,
        ..Default::default()
    };
    a.handle(Command::Effects(sound)).unwrap();
    assert_eq!(a.session.player().rate(), 1.5);
    assert_eq!(a.overlap(), 0.);
    a.handle(Command::CycleVisual).unwrap();
    assert_eq!(a.ui.sound.visual, Visual::Waveform);
    a.handle(Command::Output(Some("test".into()))).unwrap();
    assert!(a.output.is_none());
    assert_eq!(a.ui.output.as_deref(), Some("test"));
    a.handle(Command::Effects(Sound {
        output_mode: OutputMode::BitPerfect,
        ..sound
    }))
    .unwrap();
    assert!(a.follows_rate());
    let format = (2.try_into().unwrap(), 44100.try_into().unwrap());
    assert!(
        a.ensure_output(Some(format))
            .unwrap_err()
            .to_string()
            .contains("100%")
    );
    assert!(a.output.is_none());
    assert_eq!(a.ui.volume, State::default().volume);
}

#[test]
#[ignore = "Requires YARIXAMP_TEST_OUTPUT and a silent WAV longer than 45 seconds"]
fn device_switch_and_crossfade() -> Result<()> {
    use lofty::{
        prelude::*,
        tag::{Tag, TagType},
    };
    let file = std::env::var_os("YARIXAMP_SILENT_AUDIO").unwrap();
    let dir = tempfile::tempdir()?;
    let second = dir.path().join("second.wav");
    std::fs::copy(&file, &second)?;
    let mut tag = Tag::new(TagType::RiffInfo);
    tag.set_genre("Rock".into());
    tag.save_to_path(&second, Default::default())?;
    let rows: Rows = crate::list::load(vec![file.into(), second])?.into();
    let mut a = Audio::default();
    a.handle(Command::Volume(0.))?;
    let custom = Preset {
        name: "Rock".into(),
        preamp_db: -3.,
        bands_db: [2.; 10],
    };
    let gains = custom.gains();
    a.handle(Command::Presets(vec![custom].into()))?;
    a.handle(Command::AutoEq)?;
    a.handle(Command::Effects(Sound {
        speed_percent: 125,
        crossfade: 2.,
        ..Default::default()
    }))?;
    a.handle(Command::Restore(rows.clone(), 0, 42., vec![]))?;
    a.handle(Command::Play)?;
    std::thread::sleep(Duration::from_millis(100));
    a.tick()?;
    assert!(
        (42.0..43.).contains(&a.session.position()),
        "{}",
        a.session.position()
    );
    a.handle(Command::Pause)?;
    a.tick()?;
    a.handle(Command::Output(Some("invalid".into())))?;
    assert!(a.ui.error.is_some());
    assert_eq!(a.session.player().status(), Status::Paused);
    let id = std::env::var("YARIXAMP_TEST_OUTPUT")?;
    assert!(playback::outputs()?.iter().any(|d| d.0 == id));
    a.switch_output(Some(id.clone()))?;
    a.tick()?;
    assert_eq!(a.ui.output, Some(id));
    assert_eq!(a.session.player().status(), Status::Paused);
    assert!((42.0..43.).contains(&a.session.position()));
    #[cfg(target_os = "macos")]
    {
        a.handle(Command::Route(2))?;
        assert_eq!(a.session.player().status(), Status::Paused);
        a.ui.output = Some("missing".into());
        a.handle(Command::Route(0))?;
        assert!(a.output.is_none() && a.ui.error.is_some());
        assert!((42.0..43.).contains(&a.resume.unwrap()));
        assert_eq!(a.session.player().status(), Status::Stopped);
    }
    a.switch_output(None)?;
    a.tick()?;
    a.handle(Command::Play)?;
    a.tick()?;
    let duration = a.session.player().duration();
    a.session.seek(duration - 1.5)?;
    a.tick()?;
    assert_eq!(a.ui.current, rows[1].id);
    assert_eq!(a.genre, "Rock");
    assert_eq!(a.ui.gains, gains);
    assert_eq!(a.session.player().status(), Status::Playing);
    Ok(())
}
