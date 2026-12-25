use super::{
    Action, Status,
    session::{Now, SendAction, Shared},
};
use ::windows::{
    Foundation::{TimeSpan, TypedEventHandler},
    Media::{
        MediaPlaybackStatus as Playback, MediaPlaybackType,
        PlaybackPositionChangeRequestedEventArgs as Seek,
        SystemMediaTransportControls as Transport, SystemMediaTransportControlsButton as Button,
        SystemMediaTransportControlsButtonPressedEventArgs as Press,
        SystemMediaTransportControlsTimelineProperties as Timeline,
    },
    Win32::{
        Foundation::HWND,
        System::WinRT::{
            ISystemMediaTransportControlsInterop, RO_INIT_MULTITHREADED, RoInitialize,
            RoUninitialize,
        },
    },
    core::{Result, factory},
};

fn button(key: Button) -> Option<Action> {
    Some(match key {
        Button::Play => Action::Play,
        Button::Pause => Action::Pause,
        Button::Stop => Action::Stop,
        Button::Previous => Action::Previous,
        Button::Next => Action::Next,
        _ => return None,
    })
}

fn ticks(seconds: f64) -> TimeSpan {
    TimeSpan {
        Duration: (seconds * 10_000_000.).round() as i64,
    }
}

fn publish(controls: &Transport, old: Option<&Now>, s: &Now) -> Result<()> {
    if s.status == Status::Stopped && old.is_none_or(|o| o.status == Status::Stopped) {
        return Ok(());
    }
    if old.is_none_or(|o| {
        !s.same_track(o) || (o.status == Status::Stopped) != (s.status == Status::Stopped)
    }) {
        let display = controls.DisplayUpdater()?;
        display.ClearAll()?;
        if s.status != Status::Stopped {
            display.SetType(MediaPlaybackType::Music)?;
            let music = display.MusicProperties()?;
            music.SetTitle(&s.title.as_str().into())?;
            music.SetArtist(&s.artist.as_str().into())?;
        }
        display.Update()?;
    }
    controls.SetPlaybackRate(s.rate)?;
    let timeline = Timeline::new()?;
    timeline.SetStartTime(ticks(0.))?;
    timeline.SetEndTime(ticks(s.duration))?;
    timeline.SetMinSeekTime(ticks(0.))?;
    timeline.SetMaxSeekTime(ticks(s.duration))?;
    timeline.SetPosition(ticks(s.position))?;
    controls.UpdateTimelineProperties(&timeline)
}

pub(super) fn run(
    hwnd: isize,
    state: Shared,
    send: SendAction,
    rx: std::sync::mpsc::Receiver<()>,
) -> Result<()> {
    struct Apartment;
    impl Drop for Apartment {
        fn drop(&mut self) {
            unsafe { RoUninitialize() }
        }
    }
    unsafe {
        RoInitialize(RO_INIT_MULTITHREADED)?;
    }
    let _apartment = Apartment;
    let interop = factory::<Transport, ISystemMediaTransportControlsInterop>()?;
    let controls: Transport = unsafe { interop.GetForWindow(HWND(hwnd as *mut _))? };
    let keys = send.clone();
    let token = controls.ButtonPressed(&TypedEventHandler::<Transport, Press>::new(
        move |_, arg| {
            if let Some(action) = button(arg.ok()?.Button()?) {
                keys(action);
            }
            Ok(())
        },
    ))?;
    use std::sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    };
    let published = Arc::new(AtomicU64::new(0));
    let latest = published.clone();
    let seek = controls.PlaybackPositionChangeRequested(
        &TypedEventHandler::<Transport, Seek>::new(move |_, arg| {
            let seconds = arg.ok()?.RequestedPlaybackPosition()?.Duration as f64 / 10_000_000.;
            let id = latest.load(Ordering::Acquire);
            send(Action::Seek(id, seconds));
            Ok(())
        }),
    );
    let result = (|| {
        let mut old: Option<Now> = None;
        loop {
            let now = state.lock().unwrap().clone();
            if old
                .as_ref()
                .is_none_or(|o| o.playable != now.playable || o.queued != now.queued)
            {
                controls.SetIsPlayEnabled(now.playable)?;
                controls.SetIsPauseEnabled(now.playable)?;
                controls.SetIsStopEnabled(now.playable)?;
                controls.SetIsNextEnabled(now.queued)?;
                controls.SetIsPreviousEnabled(now.queued)?;
                controls.SetIsEnabled(now.playable)?;
            }
            controls.SetPlaybackStatus(match now.status {
                Status::Playing => Playback::Playing,
                Status::Paused => Playback::Paused,
                Status::Stopped => Playback::Stopped,
            })?;
            // Older shells can accept buttons without a working timeline.
            if publish(&controls, old.as_ref(), &now).is_ok() {
                published.store(now.id, Ordering::Release);
                old = Some(now);
            }
            if rx.recv().is_err() {
                break;
            }
        }
        Ok(())
    })();
    let _ = controls.SetIsEnabled(false);
    let _ = controls.RemoveButtonPressed(token);
    if let Ok(token) = seek {
        let _ = controls.RemovePlaybackPositionChangeRequested(token);
    }
    result
}

#[test]
fn transport_mapping() {
    assert_eq!(button(Button::Play), Some(Action::Play));
    assert_eq!(button(Button::Next), Some(Action::Next));
    assert_eq!(button(Button::Record), None);
    assert_eq!(ticks(1.25).Duration, 12_500_000);
}
