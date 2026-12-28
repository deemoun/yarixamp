use super::{
    Action, Status,
    session::{Now, SendAction, Shared},
};
use std::collections::HashMap;
use zbus::{Connection, ObjectPath, Variant, block_on, fdo};

const PATH: &str = "/org/mpris/MediaPlayer2";
const PLAYER: &str = "org.mpris.MediaPlayer2.Player";
const NAME: &str = "org.mpris.MediaPlayer2.yarixamp";
type Properties = HashMap<&'static str, Variant<'static>>;

struct Root;

#[zbus::interface(name = "org.mpris.MediaPlayer2")]
impl Root {
    fn raise(&self) {}
    fn quit(&self) {}
    #[zbus(property)]
    fn can_quit(&self) -> bool {
        false
    }
    #[zbus(property)]
    fn can_raise(&self) -> bool {
        false
    }
    #[zbus(property)]
    fn has_track_list(&self) -> bool {
        false
    }
    #[zbus(property)]
    fn identity(&self) -> &str {
        "YarixAmp"
    }
    #[zbus(property)]
    fn desktop_entry(&self) -> &str {
        "yarixamp"
    }
    #[zbus(property)]
    fn supported_uri_schemes(&self) -> Vec<String> {
        vec![]
    }
    #[zbus(property)]
    fn supported_mime_types(&self) -> Vec<String> {
        vec![]
    }
}

fn micros(t: f64) -> i64 {
    (t * 1_000_000.).round() as i64
}
fn status(s: Status) -> &'static str {
    match s {
        Status::Stopped => "Stopped",
        Status::Paused => "Paused",
        Status::Playing => "Playing",
    }
}
fn track(s: &Now) -> ObjectPath<'static> {
    ObjectPath::try_from(format!("/org/mpris/MediaPlayer2/track/t{}", s.id)).unwrap()
}
fn metadata(s: &Now) -> Properties {
    let mut data = Properties::new();
    if s.status != Status::Stopped {
        data.insert("mpris:trackid", track(s).into());
        data.insert("xesam:title", s.title.clone().into());
        if !s.artist.is_empty() {
            data.insert("xesam:artist", vec![s.artist.clone()].into());
        }
        if s.duration > 0. {
            data.insert("mpris:length", micros(s.duration).into());
        }
    }
    data
}
fn position(s: &Now) -> f64 {
    if s.status == Status::Playing {
        (s.position + s.sampled.elapsed().as_secs_f64() * s.rate).min(s.duration)
    } else {
        s.position
    }
}

struct Player {
    state: Shared,
    send: SendAction,
}

#[zbus::interface(name = "org.mpris.MediaPlayer2.Player")]
impl Player {
    fn next(&self) {
        (self.send)(Action::Next)
    }
    fn previous(&self) {
        (self.send)(Action::Previous)
    }
    fn play(&self) {
        (self.send)(Action::Play)
    }
    fn pause(&self) {
        (self.send)(Action::Pause)
    }
    fn play_pause(&self) {
        (self.send)(Action::Toggle)
    }
    fn stop(&self) {
        (self.send)(Action::Stop)
    }
    fn open_uri(&self, _uri: &str) -> fdo::Result<()> {
        Err(fdo::Error::NotSupported(
            "Open local files through the file manager".into(),
        ))
    }
    fn seek(&self, offset: i64) {
        let s = self.state.lock().unwrap().clone();
        if s.duration > 0. {
            let target = position(&s) + offset as f64 / 1e6;
            (self.send)(if target > s.duration {
                Action::Next
            } else {
                Action::Seek(s.id, target.max(0.))
            });
        }
    }
    fn set_position(&self, track_id: ObjectPath<'_>, position: i64) {
        let s = self.state.lock().unwrap().clone();
        if s.duration > 0. && track_id == track(&s) && (0..=micros(s.duration)).contains(&position)
        {
            (self.send)(Action::Seek(s.id, position as f64 / 1e6));
        }
    }
    #[zbus(signal)]
    async fn seeked(
        emitter: &zbus::object_server::SignalEmitter<'_>,
        position: i64,
    ) -> zbus::Result<()>;
    #[zbus(property)]
    fn playback_status(&self) -> &str {
        status(self.state.lock().unwrap().status)
    }
    #[zbus(property)]
    fn metadata(&self) -> Properties {
        metadata(&self.state.lock().unwrap())
    }
    #[zbus(property(emits_changed_signal = "false"))]
    fn position(&self) -> i64 {
        micros(position(&self.state.lock().unwrap()))
    }
    #[zbus(property)]
    fn can_go_next(&self) -> bool {
        self.state.lock().unwrap().queued
    }
    #[zbus(property)]
    fn can_go_previous(&self) -> bool {
        self.state.lock().unwrap().queued
    }
    #[zbus(property)]
    fn can_play(&self) -> bool {
        self.state.lock().unwrap().playable
    }
    #[zbus(property)]
    fn can_pause(&self) -> bool {
        self.state.lock().unwrap().playable
    }
    #[zbus(property)]
    fn can_control(&self) -> bool {
        true
    }
    #[zbus(property)]
    fn can_seek(&self) -> bool {
        self.state.lock().unwrap().duration > 0.
    }
    #[zbus(property)]
    fn minimum_rate(&self) -> f64 {
        0.5
    }
    #[zbus(property)]
    fn maximum_rate(&self) -> f64 {
        2.
    }
    #[zbus(property)]
    fn rate(&self) -> f64 {
        self.state.lock().unwrap().rate
    }
    #[zbus(property)]
    fn set_rate(&self, rate: f64) -> fdo::Result<()> {
        if rate == 0. {
            self.pause();
        } else if (0.5..=2.).contains(&rate) {
            (self.send)(Action::Rate(rate));
        } else {
            return Err(fdo::Error::InvalidArgs(
                "Expected a rate from 0.5 to 2".into(),
            ));
        }
        Ok(())
    }
    #[zbus(property)]
    fn volume(&self) -> f64 {
        self.state.lock().unwrap().volume
    }
    #[zbus(property)]
    fn set_volume(&self, volume: f64) -> fdo::Result<()> {
        if !volume.is_finite() {
            return Err(fdo::Error::InvalidArgs("Expected finite volume".into()));
        }
        (self.send)(Action::Volume(volume));
        Ok(())
    }
}

async fn connect(state: Shared, send: SendAction) -> zbus::Result<Connection> {
    let conn = super::local_bus()?
        .serve_at(PATH, Root)
        .serve_at(PATH, Player { state, send })
        .build()
        .await?;
    let flags = fdo::RequestNameFlags::DO_NOT_QUEUE;
    match conn.request_name_with_flags(NAME, flags).await {
        Ok(_) => {}
        Err(zbus::Error::NameTaken) => {
            conn.request_name_with_flags(format!("{NAME}.instance{}", std::process::id()), flags)
                .await?;
        }
        Err(e) => return Err(e),
    }
    Ok(conn)
}

pub(super) fn run(
    state: Shared,
    send: SendAction,
    rx: std::sync::mpsc::Receiver<()>,
) -> zbus::Result<()> {
    let mut old = state.lock().unwrap().clone();
    let conn = block_on(connect(state.clone(), send))?;
    while rx.recv().is_ok() {
        let now = state.lock().unwrap().clone();
        let mut changed = Properties::new();
        if old.status != now.status {
            changed.insert("PlaybackStatus", status(now.status).into());
        }
        if !old.same_track(&now) {
            changed.insert("Metadata", metadata(&now).into());
        }
        if (old.duration > 0.) != (now.duration > 0.) {
            changed.insert("CanSeek", (now.duration > 0.).into());
        }
        if old.playable != now.playable {
            changed.insert("CanPlay", now.playable.into());
            changed.insert("CanPause", now.playable.into());
        }
        if old.queued != now.queued {
            changed.insert("CanGoNext", now.queued.into());
            changed.insert("CanGoPrevious", now.queued.into());
        }
        if old.volume != now.volume {
            changed.insert("Volume", now.volume.into());
        }
        if old.rate != now.rate {
            changed.insert("Rate", now.rate.into());
        }
        if !changed.is_empty() {
            block_on(conn.emit_signal(
                None::<&str>,
                PATH,
                "org.freedesktop.DBus.Properties",
                "PropertiesChanged",
                &(PLAYER, changed, Vec::<String>::new()),
            ))?;
        }
        if now.duration > 0.
            && old.duration > 0.
            && old.id == now.id
            && (now.position - position(&old)).abs() > 0.2
        {
            block_on(conn.emit_signal(
                None::<&str>,
                PATH,
                PLAYER,
                "Seeked",
                &(micros(now.position),),
            ))?;
        }
        old = now;
    }
    Ok(())
}

#[test]
#[ignore = "requires a disposable dbus-run-session"]
fn isolated_session() {
    use std::sync::{Arc, Mutex, mpsc};
    use zbus::{OwnedVariant, Proxy};
    assert_eq!(std::env::var("YARIXAMP_TEST_MPRIS").as_deref(), Ok("1"));
    let now = Now::new(&crate::State {
        current: 7,
        status: Status::Paused,
        duration: 60.,
        position: 10.,
        title: "1. /private/Мой трек.flac".into(),
        ..Default::default()
    });
    let id = track(&now);
    let state = Arc::new(Mutex::new(now));
    let (tx, rx) = mpsc::channel();
    block_on(async {
        let service = connect(
            state.clone(),
            Arc::new(move |action| tx.send(action).unwrap()),
        )
        .await
        .unwrap();
        let other = connect(state.clone(), Arc::new(|_| {})).await.unwrap();
        let client = Connection::session().await.unwrap();
        let player = Proxy::new(&client, NAME, PATH, PLAYER).await.unwrap();
        let root = Proxy::new(&client, NAME, PATH, "org.mpris.MediaPlayer2")
            .await
            .unwrap();
        assert_eq!(
            root.get_property::<String>("Identity").await.unwrap(),
            "YarixAmp"
        );
        assert_eq!(
            player
                .get_property::<String>("PlaybackStatus")
                .await
                .unwrap(),
            "Paused"
        );
        let mut tags = player
            .get_property::<HashMap<String, OwnedVariant>>("Metadata")
            .await
            .unwrap();
        assert_eq!(
            String::try_from(tags.remove("xesam:title").unwrap()).unwrap(),
            "Мой трек.flac"
        );
        assert!(!tags.contains_key("xesam:url"));
        assert_eq!(
            player.get_property::<i64>("Position").await.unwrap(),
            10_000_000
        );
        for (method, expected) in [
            ("Play", Action::Play),
            ("Pause", Action::Pause),
            ("PlayPause", Action::Toggle),
            ("Next", Action::Next),
            ("Previous", Action::Previous),
            ("Stop", Action::Stop),
        ] {
            player.call::<_, _, ()>(method, &()).await.unwrap();
            assert_eq!(rx.try_recv().unwrap(), expected);
        }
        player
            .call::<_, _, ()>("Seek", &(-2_000_000_i64,))
            .await
            .unwrap();
        assert_eq!(rx.try_recv().unwrap(), Action::Seek(7, 8.));
        player
            .call::<_, _, ()>("SetPosition", &(&id, 15_000_000_i64))
            .await
            .unwrap();
        assert_eq!(rx.try_recv().unwrap(), Action::Seek(7, 15.));
        player.set_property("Volume", 0.25_f64).await.unwrap();
        assert_eq!(rx.try_recv().unwrap(), Action::Volume(0.25));
        state.lock().unwrap().id = 8;
        player
            .call::<_, _, ()>("SetPosition", &(&id, 5_i64))
            .await
            .unwrap();
        state.lock().unwrap().duration = 0.;
        player.call::<_, _, ()>("Seek", &(2_i64,)).await.unwrap();
        assert!(
            player
                .call::<_, _, ()>("OpenUri", &("https://example.invalid/",))
                .await
                .is_err()
        );
        assert!(rx.try_recv().is_err());
        drop((service, other));
    });
}
