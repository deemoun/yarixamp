use super::*;
use yarixamp_core::live::Tuner;

pub(crate) fn episode_id(url: &url::Url) -> [u8; 32] {
    use aws_lc_rs::digest::{SHA256, digest};
    digest(&SHA256, url.as_str().as_bytes())
        .as_ref()
        .try_into()
        .unwrap()
}

impl State {
    pub(crate) fn can_set_stream_speed(&self) -> bool {
        self.station.is_some() && self.sound.output_mode != OutputMode::BitPerfect
    }

    pub(crate) fn relative_seek(&self, seconds: i32) -> Option<f64> {
        (self.duration.is_finite() && self.duration > 0. && self.position.is_finite())
            .then(|| ((self.position + f64::from(seconds)) / self.duration).clamp(0., 1.))
    }

    pub(crate) fn arrow_seconds(&self, back: bool) -> i32 {
        match (self.episode.is_some() || self.station.is_some(), back) {
            (true, true) => -15,
            (true, false) => 30,
            (false, true) => -5,
            (false, false) => 5,
        }
    }

    pub(crate) fn saved_position(&self, id: [u8; 32]) -> Option<f64> {
        self.podcasts
            .iter()
            .find(|(key, _)| *key == id)
            .map(|v| v.1)
    }
    pub(super) fn mark_played(&mut self, id: [u8; 32], played: bool) {
        let marks = Arc::make_mut(&mut self.listened);
        marks.retain(|key| *key != id);
        if played {
            marks.insert(0, id);
            marks.truncate(4096);
        }
    }
}

impl Audio {
    pub(super) fn download_id(&self, path: &std::path::Path) -> Option<[u8; 32]> {
        if path.parent()? != self.podcast_folder.as_deref()? {
            return None;
        }
        let stem = path.file_stem()?.to_str()?;
        if stem.len() != 64 || !stem.is_ascii() {
            return None;
        }
        let mut id = [0; 32];
        for (i, b) in id.iter_mut().enumerate() {
            *b = u8::from_str_radix(&stem[i * 2..i * 2 + 2], 16).ok()?;
        }
        Some(id)
    }

    pub(super) fn set_episode(&mut self, episode: Option<[u8; 32]>) {
        let base = self
            .ui
            .general_speed
            .take()
            .unwrap_or(self.ui.sound.speed_percent);
        self.ui.episode = episode;
        let mut speed = base;
        if let Some(id) = episode {
            self.ui.general_speed = Some(base);
            let key = self.feed_ids.get(&id).unwrap_or(&id);
            if let Some((_, rate)) = self.ui.podcast_speeds.iter().find(|(k, _)| k == key) {
                speed = *rate;
            }
        }
        if speed != self.ui.sound.speed_percent {
            self.ui.sound.speed_percent = speed;
            self.session
                .player()
                .set_speed(speed as f32 / 100., self.ui.sound.pitch_semitones as f32);
        }
    }

    pub(super) fn finish_episode(&mut self) {
        if let Some(id) = self.ui.episode {
            self.set_episode(None);
            self.ui.mark_played(id, true);
            Arc::make_mut(&mut self.ui.podcasts).retain(|(key, _)| *key != id);
        }
    }

    pub(super) fn remember_episode(&mut self) {
        let Some(id) = self.ui.episode else { return };
        let saved = Arc::make_mut(&mut self.ui.podcasts);
        saved.retain(|(key, _)| *key != id);
        if (1. ..=u32::MAX as f64).contains(&self.ui.position) {
            saved.insert(0, (id, self.ui.position));
            saved.truncate(64);
        }
    }

    pub(super) fn seek_stream(&mut self, fraction: f64) {
        if !fraction.is_finite() || self.ui.duration <= 0. {
            return;
        }
        let Some(tuner) = &self.radio else { return };
        self.caught_up = false;
        if !self.ui.podcast {
            tuner.timeshift(fraction);
            return;
        }
        let pos = fraction.clamp(0., 1.) * self.ui.duration;
        let player = self.session.player();
        if !tuner.connecting() {
            self.seek_paused = player.status() == Status::Paused;
        }
        player.stop();
        self.session.tick(0.);
        self.ui.position = pos;
        self.radio = Some(Tuner::desktop(
            self.stream_urls[self.ui.stream_index].as_str(),
            pos,
        ));
    }

    pub(super) fn tune(&mut self, url: url::Url) {
        if self.radio.is_none() && self.session.player().status() != Status::Stopped {
            self.resume = Some(self.session.position());
        }
        self.remember_episode();
        self.set_episode(None);
        self.seek_paused = false;
        self.caught_up = false;
        self.ui.podcast = false;
        self.ui.window_start = 0.;
        self.ui.position = 0.;
        self.ui.duration = 0.;
        let index = if let Some(i) = self.stream_urls.iter().position(|u| u == &url) {
            i
        } else {
            let labels = Arc::make_mut(&mut self.ui.streams);
            if labels.len() == 32 {
                labels.remove(0);
                self.stream_urls.remove(0);
            }
            labels.push(url.host_str().unwrap_or("Radio").to_owned());
            self.stream_urls.push(url.clone());
            labels.len() - 1
        };
        self.ui.stream_index = index;
        self.session.player().stop();
        self.session.tick(0.);
        self.genre.clear();
        self.ui.title = "Connecting...".into();
        self.ui.channels = 0;
        self.ui.bitrate = 0;
        self.ui.rate = 0;
        self.ui.station = Some((
            Arc::from(url.as_str()),
            url.host_str().unwrap_or("Radio").to_owned(),
        ));
        let id = episode_id(&url);
        let offset = self.ui.saved_position(id).unwrap_or_default();
        self.radio = Some(Tuner::desktop(url.as_str(), offset));
    }

    pub(super) fn close_radio(&mut self) {
        self.remember_episode();
        self.set_episode(None);
        if self.radio.take().is_none() {
            return;
        }
        self.stream_urls.clear();
        self.ui.streams = Default::default();
        self.ui.stream_index = 0;
        self.ui.station = None;
        self.ui.podcast = false;
        self.ui.window_start = 0.;
        self.session.player().set_speed(
            self.ui.sound.speed_percent as f32 / 100.,
            self.ui.sound.pitch_semitones as f32,
        );
        if self.follows_rate() {
            self.output = None;
        }
        self.ui.title = self.queue.current().map_or_else(
            || State::default().title,
            |i| format!("{}. {}", i + 1, self.tracks[i].label()),
        );
        self.ui.channels = 0;
        self.ui.bitrate = 0;
        self.ui.rate = 0;
        self.genre.clear();
    }

    pub(super) fn tick_radio(&mut self) -> Result<()> {
        let tuner = self.radio.as_mut().unwrap();
        let ready = tuner.poll()?;
        if tuner.connecting() {
            return Ok(());
        }
        let info = tuner.info();
        let waiting = tuner.waiting_status();
        if let Some(yarixamp_core::live::Timeline {
            position,
            duration,
            live,
            start,
        }) = tuner.timeline()
        {
            self.ui.window_start = start;
            self.ui.podcast = !live;
            if !live && self.ui.episode.is_none() {
                self.set_episode(Some(episode_id(&self.stream_urls[self.ui.stream_index])));
            }
            self.ui.position = position;
            self.ui.duration = duration;
            let sound = self.ui.sound;
            if !live || sound.speed_percent <= 100 || duration - position > 1.5 {
                self.caught_up = false;
            } else if duration - position < 0.8 {
                self.caught_up = true;
            }
            let speed = if self.caught_up || sound.output_mode == OutputMode::BitPerfect {
                100
            } else {
                sound.speed_percent
            };
            if self.ui.stream_speed != speed
                || ready.is_some()
                || self.session.player().rate() != speed as f32 / 100.
            {
                self.session
                    .player()
                    .set_speed(speed as f32 / 100., sound.pitch_semitones as f32);
            }
            self.ui.stream_speed = speed;
        }
        if let Some(source) = ready {
            self.ui.rate = source.sample_rate().get() / 1000;
            self.ui.channels = source.channels().get() as u8;
            self.ensure_output(Some((source.channels(), source.sample_rate())))?;
            self.session
                .load(self.output.as_ref().unwrap().mixer(), source, true, 0.)?;
            if self.seek_paused {
                self.session.player().pause();
            }
            if self.ui.podcast
                && self.stream_urls[self.ui.stream_index].query().is_none()
                && let Some(file) = self.stream_urls[self.ui.stream_index]
                    .path_segments()
                    .and_then(|mut s| s.next_back())
                && !file.is_empty()
                && file.len() <= 240
                && file.contains('.')
            {
                self.ui.station.as_mut().unwrap().1 = file.to_owned();
            }
        }
        let (_, name) = self.ui.station.as_mut().unwrap();
        if !info.station.is_empty() {
            *name = info.station;
        }
        self.ui.title = if let Some(status) = waiting {
            format!("{status} {name}")
        } else if info.title.is_empty() {
            name.clone()
        } else {
            format!("{} - {}", info.title, name)
        };
        if self.ui.streams[self.ui.stream_index] != *name {
            Arc::make_mut(&mut self.ui.streams)[self.ui.stream_index] = name.clone();
        }
        self.ui.bitrate = info.bitrate;
        if self.genre != info.genre {
            self.genre = info.genre;
            self.apply_auto_eq()?;
        }
        self.session.tick(0.);
        while self.session.player().poll_event().is_some() {}
        if self.session.player().status() == Status::Stopped {
            let podcast = self.ui.podcast;
            if podcast
                && self.ui.position + 2. >= self.ui.duration
                && !self.radio.as_ref().unwrap().interrupted()
            {
                self.finish_episode();
                self.ui.position = 0.;
                self.close_radio();
            } else {
                self.close_radio();
                self.ui.error = Some(
                    if podcast {
                        "Podcast stream interrupted"
                    } else {
                        "Radio stream ended"
                    }
                    .into(),
                );
            }
        }
        Ok(())
    }
}

#[test]
#[ignore = "Requires a local audio device"]
fn live_transport_and_local_resume() {
    use std::{io::Write, net::TcpListener, thread};
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/radio", listener.local_addr().unwrap());
    let server = thread::spawn(move || {
        let (mut client, _) = listener.accept().unwrap();
        let mut req = [0; 2048];
        let _ = std::io::Read::read(&mut client, &mut req).unwrap();
        client.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: audio/mpeg\r\nicy-name: Station\r\nicy-genre: Rock\r\nConnection: close\r\n\r\n").unwrap();
        let _ =
            client.write_all(&include_bytes!("../../../../scripts/fixtures/tone.mp3").repeat(64));
    });
    let mut a = Audio::default();
    let rows = crate::list::load(vec!["local.wav".into()]).unwrap();
    a.handle(Command::Restore(rows.into(), 0, 12., vec![]))
        .unwrap();
    a.handle(Command::Volume(0.)).unwrap();
    a.handle(Command::Tune(url.parse().unwrap())).unwrap();
    for _ in 0..300 {
        a.tick().unwrap();
        if a.session.player().status() == Status::Playing {
            break;
        }
        thread::sleep(Duration::from_millis(10));
    }
    assert!(a.session.player().track().live);
    assert_eq!(a.ui.title, "Station");
    assert_eq!(a.genre, "Rock");
    assert!(a.ui.bitrate > 0);
    assert_eq!(a.ui.streams.as_slice(), ["Station"]);
    for _ in 0..150 {
        if a.ui.duration > 3. {
            break;
        }
        thread::sleep(Duration::from_millis(10));
        a.tick().unwrap();
    }
    assert!(a.ui.duration > 3.);
    a.handle(Command::Effects(Sound {
        speed_percent: 150,
        ..a.ui.sound
    }))
    .unwrap();
    a.handle(Command::Seek(0.)).unwrap();
    a.tick().unwrap();
    assert!(a.ui.position < 0.5);
    assert_eq!(a.session.player().rate(), 1.5);
    a.handle(Command::Pause).unwrap();
    a.tick().unwrap();
    assert_eq!(a.session.player().status(), Status::Paused);
    a.handle(Command::Seek(1.)).unwrap();
    a.tick().unwrap();
    assert!(a.ui.duration - a.ui.position < 0.8);
    assert_eq!(a.session.player().rate(), 1.);
    a.handle(Command::Pause).unwrap();
    assert_eq!(a.session.player().status(), Status::Playing);
    a.handle(Command::Stop).unwrap();
    a.tick().unwrap();
    assert!(a.radio.is_none() && a.ui.station.is_none());
    assert_eq!(a.resume, Some(12.));
    assert!(a.ui.streams.is_empty());
    assert_eq!(a.session.player().rate(), 1.5);
    assert_eq!(a.session.player().status(), Status::Stopped);
    server.join().unwrap();
}

#[test]
fn stop_during_connection_does_not_follow_redirect() {
    use std::{
        io::{Read, Write},
        net::TcpListener,
    };
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let mut a = Audio::default();
    a.handle(Command::Tune(
        format!("http://{addr}/start").parse().unwrap(),
    ))
    .unwrap();
    listener.set_nonblocking(true).unwrap();
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    let mut client = loop {
        if let Ok((client, _)) = listener.accept() {
            break client;
        }
        assert!(std::time::Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(10));
    };
    client.set_nonblocking(false).unwrap();
    client
        .set_read_timeout(Some(Duration::from_secs(3)))
        .unwrap();
    let mut request = Vec::new();
    while !request.ends_with(b"\r\n\r\n") && request.len() < 8192 {
        let mut b = [0];
        client.read_exact(&mut b).unwrap();
        request.push(b[0]);
    }
    a.handle(Command::Stop).unwrap();
    a.tick().unwrap();
    assert!(a.radio.is_none() && a.ui.station.is_none());
    client
        .write_all(b"HTTP/1.1 302 Found\r\nLocation: /late\r\nConnection: close\r\n\r\n")
        .unwrap();
    assert_eq!(client.read(&mut [0]).unwrap(), 0);
    assert_eq!(
        listener.accept().unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );
}

#[test]
fn stream_queue_is_ephemeral_and_separate_from_local_tracks() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let origin = listener.local_addr().unwrap();
    let mut a = Audio::default();
    let rows = crate::list::load(vec!["local.wav".into()]).unwrap();
    let local = rows[0].id;
    a.handle(Command::Restore(rows.into(), 0, 8., vec![]))
        .unwrap();
    for path in ["first", "second"] {
        a.handle(Command::Tune(
            format!("http://{origin}/{path}?private=1").parse().unwrap(),
        ))
        .unwrap();
    }
    assert_eq!(a.ui.streams.len(), 2);
    assert!(a.ui.streams.iter().all(|s| !s.contains("private")));
    a.handle(Command::Step(true)).unwrap();
    assert_eq!(a.ui.stream_index, 0);
    a.handle(Command::Step(false)).unwrap();
    assert_eq!(a.ui.stream_index, 1);
    assert_eq!(a.ui.streams.len(), 2);
    a.handle(Command::Stop).unwrap();
    assert!(a.stream_urls.is_empty());
    assert_eq!(a.ui.current, local);
    assert_eq!(a.resume, Some(8.));
}

#[test]
fn episode_history_and_manual_marks() {
    let mut a = Audio::default();
    let url = url::Url::parse("https://example.org/test.mp3").unwrap();
    let id = episode_id(&url);
    let name = id.map(|b| format!("{b:02x}")).concat() + ".mp3";
    a.handle(Command::PodcastFolder("profile/Podcasts".into()))
        .unwrap();
    assert_eq!(
        a.download_id(&std::path::Path::new("other").join(&name)),
        None
    );
    assert_eq!(
        a.download_id(&std::path::Path::new("profile/Podcasts").join(name)),
        Some(id)
    );
    a.ui.episode = Some(id);
    a.ui.position = 53.5;
    a.handle(Command::Stop).unwrap();
    assert_eq!(a.ui.saved_position(id), Some(53.5));
    assert!(!a.ui.listened.contains(&id));
    a.handle(Command::MarkPlayed(id, true)).unwrap();
    assert!(a.ui.listened.contains(&id));
    a.handle(Command::MarkPlayed(id, false)).unwrap();
    assert!(!a.ui.listened.contains(&id));
    a.ui.episode = Some(id);
    a.finish_episode();
    a.handle(Command::Stop).unwrap();
    assert!(a.ui.listened.contains(&id));
    assert_eq!(a.ui.saved_position(id), None);
}

#[test]
#[ignore = "Requires a local audio device"]
fn episode_stream_to_download() {
    let bytes = include_bytes!("../../../../scripts/fixtures/demo.mp3");
    let url = url::Url::parse(&format!(
        "{}/episode.mp3",
        crate::download::serve("200 OK", bytes)
    ))
    .unwrap();
    let id = episode_id(&url);
    let dir = tempfile::tempdir().unwrap();
    let path = dir
        .path()
        .join(id.map(|b| format!("{b:02x}")).concat() + ".mp3");
    std::fs::write(&path, bytes).unwrap();
    let mut a = Audio::default();
    a.handle(Command::PodcastFolder(dir.path().to_owned()))
        .unwrap();
    a.handle(Command::Volume(0.)).unwrap();
    a.handle(Command::Tune(url)).unwrap();
    for _ in 0..400 {
        a.tick().unwrap();
        if a.ui.position > 1.5 {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(a.ui.episode, Some(id));
    assert!(a.ui.position > 1.);
    let pos = a.ui.position;
    a.handle(Command::Effects(Sound {
        speed_percent: 150,
        ..a.ui.sound
    }))
    .unwrap();
    a.handle(Command::Stop).unwrap();
    a.tick().unwrap();
    assert_eq!(a.ui.saved_position(id), Some(pos));
    a.handle(Command::List(
        crate::list::load(vec![path]).unwrap().into(),
        true,
    ))
    .unwrap();
    a.handle(Command::Select(0, None)).unwrap();
    std::thread::sleep(Duration::from_millis(200));
    a.tick().unwrap();
    assert_eq!(a.ui.episode, Some(id));
    assert_eq!(a.session.player().rate(), 1.5);
    assert!(
        (pos - 0.15..pos + 0.8).contains(&a.session.position()),
        "stream {pos} local {}",
        a.session.position()
    );
    for _ in 0..600 {
        a.tick().unwrap();
        if a.ui.listened.contains(&id) {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(a.ui.listened.contains(&id));
    assert_eq!(a.ui.saved_position(id), None);
}

#[test]
fn podcast_speeds_follow_feed_and_restore_music_after_restart() {
    let mut a = Audio::default();
    let feeds = PodcastFeeds::from([
        ([1; 32], [11; 32]),
        ([2; 32], [11; 32]),
        ([3; 32], [12; 32]),
    ]);
    a.handle(Command::PodcastFeeds(feeds.clone())).unwrap();
    for (id, rate) in [(1, 300), (3, 125), (4, 110)] {
        a.set_episode(Some([id; 32]));
        a.handle(Command::Effects(Sound {
            speed_percent: rate,
            ..a.ui.sound
        }))
        .unwrap();
    }
    let saved = serde_json::to_vec(a.ui.podcast_speeds.as_ref()).unwrap();
    let mut b = Audio::default();
    b.handle(Command::PodcastSpeeds(
        serde_json::from_slice(&saved).unwrap(),
    ))
    .unwrap();
    b.handle(Command::PodcastFeeds(feeds)).unwrap();
    for (id, rate) in [(2, 300), (3, 125), (4, 110), (5, 100)] {
        b.set_episode(Some([id; 32]));
        assert_eq!(b.ui.sound.speed_percent, rate);
        assert_eq!(b.session.player().rate(), rate as f32 / 100.);
        b.handle(Command::Stop).unwrap();
        assert_eq!(b.session.player().rate(), 1.);
    }
}

#[test]
fn sleep_expiry_stops_without_marking_episode_played() {
    let mut a = Audio::default();
    a.set_episode(Some([1; 32]));
    a.ui.position = 42.;
    a.session.player().play();
    a.handle(Command::Sleep(15)).unwrap();
    a.handle(Command::Sleep(0)).unwrap();
    assert!(a.ui.sleep.is_none());
    assert_eq!(a.session.player().status(), Status::Playing);
    a.handle(Command::Sleep(30)).unwrap();
    a.ui.sleep.as_mut().unwrap().0 = std::time::Instant::now();
    a.tick().unwrap();
    assert!(a.ui.sleep.is_none());
    assert_eq!(a.session.player().status(), Status::Stopped);
    assert_eq!(a.ui.saved_position([1; 32]), Some(42.));
    assert!(a.ui.listened.is_empty());
}

#[test]
fn episode_arrows_stay_inside_the_available_window() {
    let mut state = State::default();
    assert_eq!(state.relative_seek(30), None);
    assert_eq!(
        (state.arrow_seconds(true), state.arrow_seconds(false)),
        (-5, 5)
    );
    state.duration = 100.;
    state.position = 50.;
    state.episode = Some([1; 32]);
    assert_eq!(state.relative_seek(state.arrow_seconds(true)), Some(0.35));
    assert_eq!(state.relative_seek(state.arrow_seconds(false)), Some(0.8));
    state.episode = None;
    state.station = Some(("live".into(), String::new()));
    state.window_start = 250.;
    state.position = 8.;
    assert_eq!(state.relative_seek(state.arrow_seconds(true)), Some(0.));
    state.position = 88.;
    assert_eq!(state.relative_seek(state.arrow_seconds(false)), Some(1.));
}
