//! Opt-in smoke test with a disposable profile and a long silent movie.
use super::*;
#[derive(Default)]
pub struct Probe {
    stage: usize,
    pub paused_seek: Option<Instant>,
    pub tested_tracks: bool,
    began: Option<Instant>,
    errors: Vec<f64>,
    corrections: usize,
}
impl Probe {
    pub fn sample(
        &mut self,
        picture: f64,
        audio: f64,
        duration: f64,
        correcting: bool,
        segmented: bool,
    ) -> (bool, Option<f64>) {
        assert!(
            duration >= if segmented { 100. } else { 3600. },
            "Use at least 100 seconds for FFmpeg or one hour for native playback"
        );
        let elapsed = self
            .began
            .get_or_insert_with(Instant::now)
            .elapsed()
            .as_secs_f64();
        let start = [0., duration * 0.5, duration - 30., 60.][self.stage];
        let length = if segmented {
            if self.stage == 0 { 14. } else { 6. }
        } else if self.stage == 0 {
            120.
        } else {
            10.
        };
        assert!(elapsed < length + 12., "Movie seek or playback stalled");
        if elapsed < 1.5 {
            return (false, None);
        }
        assert!(
            (audio - start - elapsed).abs() < 4.,
            "Unexpected audio position {audio} after seek to {start}"
        );
        assert!(picture.is_finite());
        self.errors.push((picture - audio).abs());
        self.corrections += usize::from(correcting);
        if elapsed < length {
            return (false, None);
        }
        self.errors.sort_by(f64::total_cmp);
        let n = self.errors.len();
        let p95 = self.errors[n * 95 / 100];
        println!(
            "Video sync at {start:.1}s: {n} samples, p95 {:.1} ms, max {:.1} ms, {} corrections",
            p95 * 1000.,
            self.errors[n - 1] * 1000.,
            self.corrections
        );
        assert!(n > 40 && p95 < 0.15 && self.errors[n - 1] < 0.4);
        self.stage += 1;
        self.began = None;
        self.errors.clear();
        self.corrections = 0;
        match self.stage {
            1 => (false, Some(0.5)),
            2 => (false, Some(1. - 30. / duration)),
            3 => (false, Some(60. / duration)),
            _ => (true, None),
        }
    }
}

impl App {
    pub fn probe_tracks(&mut self) {
        let clip = self.state.clip.as_ref().unwrap();
        let audio = clip.choices.audio.len();
        let subtitles = clip.choices.subtitles.len();
        if self.probe.as_ref().unwrap().tested_tracks {
            if audio > 1 && self.state.position > 4. {
                assert_eq!(clip.index, 1);
            }
            return;
        }
        self.probe.as_mut().unwrap().tested_tracks = true;
        for (i, track) in clip
            .choices
            .audio
            .iter()
            .chain(&clip.choices.subtitles)
            .enumerate()
        {
            println!("Movie choice {}", track.label(i));
        }
        for i in 1..=subtitles.min(2) {
            self.video_action(&format!("video-subtitle-{i}"));
            assert_eq!(self.video.subtitle, i);
        }
        self.video_action("video-subtitle-0");
        assert!(!self.view.video.captions);
        if audio > 1 {
            self.video_action("video-audio-1");
        }
    }
}
