use super::*;
fn public_label(text: &str) -> &str {
    if text.contains("://") {
        "YarixAmp"
    } else if text.starts_with(['/', '\\'])
        || matches!(text.as_bytes(), [_, b':', b'/' | b'\\', ..])
    {
        text.rsplit(['/', '\\']).next().unwrap_or_default()
    } else {
        text
    }
}

pub fn playing_labels(state: &State) -> (&str, &str) {
    if state.station.is_some() {
        return (public_label(&state.title), "");
    }
    if let Some((_, row)) = &state.playing_row
        && row.id == state.current
        && !row.track.title.is_empty()
    {
        return (
            public_label(&row.track.title),
            public_label(&row.track.artist),
        );
    }
    let label = state
        .title
        .split_once(". ")
        .filter(|(n, _)| n.parse::<usize>().is_ok())
        .map_or(state.title.as_str(), |(_, title)| title);
    (public_label(label), "")
}

#[test]
fn media_center_labels() {
    let row = crate::list::Row::new(yarixamp_core::playback::Track {
        path: "/private/song.mp3".into(),
        title: "A/B".into(),
        artist: "AC/DC".into(),
        start: 0.,
        end: None,
    });
    let mut s = State {
        current: row.id,
        playing_row: Some((0, std::sync::Arc::new(row))),
        ..Default::default()
    };
    assert_eq!(playing_labels(&s), ("A/B", "AC/DC"));
    s.playing_row = None;
    s.title = "2. /private/music/Track.wav".into();
    assert_eq!(playing_labels(&s), ("Track.wav", ""));
    s.title = "https://example.invalid/secret?token=123".into();
    assert_eq!(playing_labels(&s), ("YarixAmp", ""));
}

#[cfg(target_os = "linux")]
mod mpris;
#[cfg(windows)]
mod smtc;

#[cfg(any(windows, target_os = "linux", test))]
#[derive(Debug, PartialEq)]
pub enum Action {
    Play,
    Pause,
    Toggle,
    Stop,
    Next,
    Previous,
    Seek(u64, f64),
    #[cfg(target_os = "linux")]
    Volume(f64),
    #[cfg(target_os = "linux")]
    Rate(f64),
}

#[cfg(any(windows, target_os = "linux", test))]
impl Action {
    pub fn command(self, state: &State) -> Option<Command> {
        Some(match self {
            Self::Play => Command::RemotePlay,
            Self::Pause => Command::RemotePause,
            Self::Toggle => Command::Toggle,
            Self::Stop => Command::Stop,
            Self::Next => Command::Step(false),
            Self::Previous => Command::Step(true),
            Self::Seek(id, seconds)
                if id == state.current
                    && (state.station.is_none() || state.podcast)
                    && state.status != Status::Stopped
                    && seconds.is_finite()
                    && state.duration.is_finite()
                    && state.duration > 0. =>
            {
                Command::Scrub(id, (seconds / state.duration).clamp(0., 1.))
            }
            #[cfg(target_os = "linux")]
            Self::Volume(v) if v.is_finite() => Command::Volume(v.clamp(0., 1.) as f32),
            #[cfg(target_os = "linux")]
            Self::Rate(rate) if (0.5..=3.).contains(&rate) => Command::Effects(audio::Sound {
                speed_percent: (rate * 100.).round() as u16,
                ..state.sound
            }),
            _ => return None,
        })
    }
}

#[cfg(any(windows, target_os = "linux", test))]
pub fn key(key: NamedKey) -> Option<Action> {
    Some(match key {
        NamedKey::MediaPlay => Action::Play,
        NamedKey::MediaPause => Action::Pause,
        NamedKey::MediaPlayPause => Action::Toggle,
        NamedKey::MediaStop => Action::Stop,
        NamedKey::MediaTrackNext => Action::Next,
        NamedKey::MediaTrackPrevious => Action::Previous,
        _ => return None,
    })
}

#[cfg(any(windows, target_os = "linux"))]
mod session;
#[cfg(any(windows, target_os = "linux"))]
pub use session::Controls;

#[test]
fn media_commands_and_stale_seeks() {
    let mut s = State {
        status: Status::Playing,
        current: 42,
        duration: 90.,
        ..Default::default()
    };
    for (button, action) in [
        (NamedKey::MediaPlay, Action::Play),
        (NamedKey::MediaPause, Action::Pause),
        (NamedKey::MediaPlayPause, Action::Toggle),
        (NamedKey::MediaStop, Action::Stop),
        (NamedKey::MediaTrackNext, Action::Next),
        (NamedKey::MediaTrackPrevious, Action::Previous),
    ] {
        assert_eq!(key(button), Some(action));
    }
    assert!(matches!(
        Action::Play.command(&s),
        Some(Command::RemotePlay)
    ));
    assert!(matches!(
        Action::Pause.command(&s),
        Some(Command::RemotePause)
    ));
    assert!(matches!(
        Action::Seek(42, 45.).command(&s),
        Some(Command::Scrub(42, 0.5))
    ));
    assert!(Action::Seek(41, 45.).command(&s).is_none());
    assert!(Action::Seek(42, f64::NAN).command(&s).is_none());
    s.station = Some(("https://example.invalid/secret".into(), "Radio".into()));
    assert!(Action::Seek(42, 45.).command(&s).is_none());
    s.station = None;
    s.status = Status::Stopped;
    assert!(Action::Seek(42, 45.).command(&s).is_none());
    s.title = r"1. C:\Private\Song.mp3".into();
    assert_eq!(playing_labels(&s), ("Song.mp3", ""));
}

#[cfg(target_os = "linux")]
pub(crate) fn local_bus() -> zbus::Result<zbus::connection::Builder<'static>> {
    if let Ok(bus) = std::env::var("DBUS_SESSION_BUS_ADDRESS")
        && (!bus.starts_with("unix:") || bus.contains(';'))
    {
        return Err(zbus::Error::Failure(
            "A local session bus is required".into(),
        ));
    }
    Ok(zbus::connection::Builder::session())
}
