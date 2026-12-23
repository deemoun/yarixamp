//! AppKit and MediaPlayer callbacks enqueue work without borrowing the app.
use super::*;
use std::ffi::{CStr, CString, c_char};
use std::sync::OnceLock;
use winit::event_loop::EventLoopProxy;
use winit::keyboard::{KeyCode, PhysicalKey};

static EVENTS: OnceLock<EventLoopProxy<Message>> = OnceLock::new();

unsafe extern "C" {
    fn desktop_install();
    fn desktop_menu(smoke: bool);
    fn desktop_shortcuts(enabled: bool) -> u32;
    fn desktop_playing(title: *const c_char, duration: f64, position: f64, rate: f64);
}

pub fn install(proxy: EventLoopProxy<Message>) {
    assert!(EVENTS.set(proxy).is_ok());
    unsafe { desktop_install() };
}

#[unsafe(no_mangle)]
unsafe extern "C" fn desktop_action(name: *const c_char, value: f64) {
    let name = unsafe { CStr::from_ptr(name) }
        .to_string_lossy()
        .into_owned();
    let _ = EVENTS.get().unwrap().send_event(Message::Mac(name, value));
}

fn finder_path(url: &str) -> Option<PathBuf> {
    if !url.starts_with("file:///") || url.starts_with("file:////") {
        return None;
    }
    let path = yarixamp_core::playback::local_path(url).ok()?;
    path.is_absolute().then_some(path)
}

#[unsafe(no_mangle)]
unsafe extern "C" fn desktop_file(url: *const c_char) {
    if !url.is_null()
        && let Ok(url) = unsafe { CStr::from_ptr(url) }.to_str()
        && let Some(path) = finder_path(url)
    {
        let _ = EVENTS.get().unwrap().send_event(Message::Finder(path));
    }
}

pub fn now_playing(old: &State, new: &State) {
    if old.status == new.status
        && (new.status == Status::Stopped
            || (old.current == new.current
                && old.title == new.title
                && old.sound.speed_percent == new.sound.speed_percent
                && (new.position - old.position).abs() < 0.25))
    {
        return;
    }
    let title = (new.status != Status::Stopped).then(|| {
        let label = if new.station.is_some() {
            &new.title
        } else {
            new.title
                .split_once(". ")
                .map_or(new.title.as_str(), |(_, t)| t)
        };
        let label = if label.starts_with('/') {
            label.rsplit('/').next().unwrap_or_default()
        } else {
            label
        };
        CString::new(label.replace('\0', "")).unwrap()
    });
    let rate = if new.status == Status::Playing {
        new.sound.speed_percent as f64 / 100.
    } else {
        0.
    };
    unsafe {
        desktop_playing(
            title.as_ref().map_or(std::ptr::null(), |s| s.as_ptr()),
            new.duration,
            new.position,
            rate,
        )
    };
}

fn latin(key: PhysicalKey) -> Option<Key> {
    use KeyCode::*;
    let PhysicalKey::Code(code) = key else {
        return None;
    };
    let letter = match code {
        KeyA => "a",
        KeyB => "b",
        KeyC => "c",
        KeyD => "d",
        KeyE => "e",
        KeyF => "f",
        KeyG => "g",
        KeyI => "i",
        KeyJ => "j",
        KeyK => "k",
        KeyL => "l",
        KeyM => "m",
        KeyN => "n",
        KeyH => "h",
        KeyO => "o",
        KeyP => "p",
        KeyQ => "q",
        KeyR => "r",
        KeyS => "s",
        KeyT => "t",
        KeyU => "u",
        KeyV => "v",
        KeyW => "w",
        KeyX => "x",
        KeyZ => "z",
        Comma => ",",
        _ => return None,
    };
    Some(Key::Character(letter.into()))
}

impl App {
    pub fn mac_key(&self, p: Panel, event: winit::event::KeyEvent) -> Option<Key> {
        let mods = self.view.editor.mods;
        let text = (p == Panel::Playlist && self.view.editor.dialog.is_some())
            || (self.view.menu == Some(p)
                && matches!(self.view.menu_kind, Menu::NamePreset | Menu::Rename(_)));
        let mut key = event.logical_key;
        if !text
            && matches!(&key, Key::Character(s) if !s.is_ascii())
            && let Some(mapped) = latin(event.physical_key)
        {
            key = mapped;
        }
        if mods.super_key()
            && !(p == Panel::Playlist
                && matches!(
                    key.as_ref(),
                    Key::Character("a" | "s" | "i" | "l" | "d" | "r" | "t")
                        | Key::Named(NamedKey::ArrowUp | NamedKey::ArrowDown | NamedKey::Enter)
                ))
        {
            return None;
        }
        Some(key)
    }

    pub fn mac_menu(&self) {
        unsafe { desktop_menu(self.smoke) };
        self.register_shortcuts();
    }

    pub fn register_shortcuts(&self) {
        let failed = unsafe { desktop_shortcuts(self.view.global_shortcuts) };
        if failed > 0 {
            profile::warn(format!(
                "{failed} global shortcuts are unavailable. Other shortcuts remain active."
            ));
        }
    }

    pub fn mac_action(&mut self, name: &str, value: f64, el: &ActiveEventLoop) {
        let panel = PANELS.into_iter().find(|&p| {
            self.displays[p as usize]
                .as_ref()
                .is_some_and(|d| d.window.has_focus())
        });
        match name {
            "video-close" if el.exiting() => {}
            key if key.starts_with("video-") => self.video_action(key),
            "close" if self.close_movie() => {}
            "quit" => el.exit(),
            "close" => {
                if let Some(p) = panel {
                    self.close(p, el);
                } else if self
                    .library
                    .display
                    .as_ref()
                    .is_some_and(|d| d.window.has_focus())
                {
                    self.library_event(WindowEvent::CloseRequested);
                } else if self
                    .setup
                    .display
                    .as_ref()
                    .is_some_and(|d| d.window.has_focus())
                {
                    self.setup_event(WindowEvent::CloseRequested);
                }
            }
            "writer" => self.disk_writer(),
            "writer-cancel" => self.cancel_writer(),
            "art" => self.album_art(true),
            "info"
                if self
                    .library
                    .display
                    .as_ref()
                    .is_some_and(|d| d.window.has_focus()) =>
            {
                self.library_info()
            }
            "info"
                if self.displays[2]
                    .as_ref()
                    .is_some_and(|d| d.window.has_focus()) =>
            {
                self.action(editor::Action::Tags)
            }
            "info" => self.current_info(),
            "front" => {
                self.place(layout::recover(self.frames(), &self.monitors));
                for d in self.displays.iter().flatten().rev() {
                    d.window.set_minimized(false);
                    d.window.focus_window();
                }
            }
            "minimize" => self.minimize(),
            "open" => self.open(),
            "directory" => self.open_settings(el, 2),
            "radio" => self.open_radio(""),
            "folder" => {
                if let Some(path) = rfd::FileDialog::new().pick_folder() {
                    self.import(vec![path], true);
                }
            }
            "skin" => self.pick_skin(),
            "bookmark" | "bookmark-selection" => {
                if let Err(e) = self.bookmark(name == "bookmark-selection") {
                    profile::warn(e);
                }
            }
            "bookmarks" | "settings" => {
                self.win(Panel::Main).set_minimized(false);
                self.win(Panel::Main).focus_window();
                if name == "bookmarks" {
                    self.open_context(Panel::Main, true);
                } else {
                    self.open_settings(el, 0);
                }
            }
            "eq" => self.toggle(Panel::Eq),
            "playlist" => self.toggle(Panel::Playlist),
            "audio" => self.open_setup(el),
            "library" => self.open_library(el),
            "scale" => self.zoom(),
            "pin" => self.pin(),
            "shade" => self.shade(panel.unwrap_or_default()),
            "global" => {
                self.view.global_shortcuts ^= true;
                self.register_shortcuts();
            }
            "play" => self.send(Command::RemotePlay),
            "pause" => self.send(Command::RemotePause),
            "toggle" => self.send(Command::Toggle),
            "stop" => self.send(Command::Stop),
            "previous" => self.send(Command::Step(true)),
            "next" => self.send(Command::Step(false)),
            "shuffle" => self.send(Command::Shuffle),
            "repeat" => self.send(Command::Repeat),
            "mute" => self.send(Command::Mute),
            "louder" => self.send(Command::Volume(self.state.volume + 0.05)),
            "quieter" => self.send(Command::Volume(self.state.volume - 0.05)),
            "seek" if value.is_finite() && self.state.duration > 0. => {
                self.send(Command::Seek((value / self.state.duration).clamp(0., 1.)))
            }
            _ => {}
        }
    }
}

#[test]
fn local_documents_and_physical_keys() {
    assert_eq!(
        finder_path("file:///tmp/%D0%A0%20%23.wav"),
        Some(PathBuf::from("/tmp/Р #.wav"))
    );
    for url in [
        "https://example.org/a",
        "file://host/a",
        "file:////host/a",
        "relative",
    ] {
        assert!(finder_path(url).is_none(), "{url}");
    }
    assert_eq!(
        latin(PhysicalKey::Code(KeyCode::KeyX)),
        Some(Key::Character("x".into()))
    );
}

pub fn pointer() -> PhysicalPosition<f64> {
    unsafe extern "C" {
        fn desktop_pointer(x: *mut f64, y: *mut f64);
    }
    let mut point = PhysicalPosition::default();
    unsafe {
        desktop_pointer(&mut point.x, &mut point.y);
    }
    point
}

pub fn work_area(m: &winit::monitor::MonitorHandle) -> Option<layout::Rect> {
    use winit::platform::macos::MonitorHandleExtMacOS;
    unsafe extern "C" {
        fn desktop_work_area(screen: *mut std::ffi::c_void, bounds: *mut i32);
    }
    let mut bounds = [0; 4];
    unsafe {
        desktop_work_area(m.ns_screen()?, bounds.as_mut_ptr());
    }
    let [x, y, w, h] = bounds;
    (w > 0 && h > 0).then_some(layout::Rect { x, y, w, h })
}

impl App {
    pub fn open_radio(&self, initial: &str) {
        if let Some(url) = Self::radio_url(initial, false) {
            self.send(Command::Tune(url));
        }
    }
    pub fn radio_url(initial: &str, directory: bool) -> Option<url::Url> {
        unsafe extern "C" {
            fn desktop_radio(
                initial: *const c_char,
                out: *mut c_char,
                capacity: usize,
                directory: bool,
            ) -> i32;
        }
        let mut buffer = [0; 8193];
        let input = CString::new(initial).ok()?;
        match unsafe { desktop_radio(input.as_ptr(), buffer.as_mut_ptr(), buffer.len(), directory) }
        {
            0 => return None,
            1 => {}
            _ => {
                profile::warn("The URL is too long.");
                return None;
            }
        }
        let text = unsafe { CStr::from_ptr(buffer.as_ptr()) }.to_string_lossy();
        match yarixamp_core::live::address(text.trim()) {
            Ok(url) => Some(url),
            Err(e) => {
                profile::warn(e);
                None
            }
        }
    }
}
