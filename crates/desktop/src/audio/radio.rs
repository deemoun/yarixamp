use super::*;
use yarixamp_core::live::Tuner;

impl Audio {
    pub(super) fn tune(&mut self, url: url::Url) {
        if self.radio.is_none() && self.session.player().status() != Status::Stopped {
            self.resume = Some(self.session.position());
        }
        self.session.player().stop();
        self.session.tick(0.);
        self.genre.clear();
        self.ui.title = "Connecting to radio...".into();
        self.ui.channels = 0;
        self.ui.bitrate = 0;
        self.ui.rate = 0;
        self.ui.station = Some((
            Arc::from(url.as_str()),
            url.host_str().unwrap_or("Radio").to_owned(),
        ));
        self.radio = Some(Tuner::start(url.as_str()));
    }

    pub(super) fn close_radio(&mut self) {
        if self.radio.take().is_none() {
            return;
        }
        self.ui.station = None;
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
        if let Some(source) = ready {
            self.ui.rate = source.sample_rate().get() / 1000;
            self.ui.channels = source.channels().get() as u8;
            self.ensure_output(Some((source.channels(), source.sample_rate())))?;
            self.session
                .load(self.output.as_ref().unwrap().mixer(), source, true, 0.)?;
        }
        let (_, name) = self.ui.station.as_mut().unwrap();
        if !info.station.is_empty() {
            *name = info.station;
        }
        self.ui.title = if info.title.is_empty() {
            name.clone()
        } else {
            format!("{} - {}", info.title, name)
        };
        self.ui.bitrate = info.bitrate;
        if self.genre != info.genre {
            self.genre = info.genre;
            self.apply_auto_eq()?;
        }
        self.session.tick(0.);
        while self.session.player().poll_event().is_some() {}
        if self.session.player().status() == Status::Stopped {
            self.close_radio();
            self.ui.error = Some("Radio stream ended".into());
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
    a.handle(Command::Seek(0.9)).unwrap();
    a.handle(Command::Pause).unwrap();
    a.tick().unwrap();
    assert_eq!(a.session.player().status(), Status::Paused);
    a.handle(Command::Pause).unwrap();
    assert_eq!(a.session.player().status(), Status::Playing);
    a.handle(Command::Stop).unwrap();
    a.tick().unwrap();
    assert!(a.radio.is_none() && a.ui.station.is_none());
    assert_eq!(a.resume, Some(12.));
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
