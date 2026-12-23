//! AppKit and MediaPlayer callbacks enqueue work without borrowing the app.
use super::*;
use std::ffi::{CStr, CString, c_char};
use std::sync::OnceLock;
use winit::event_loop::EventLoopProxy;
use winit::keyboard::{KeyCode, PhysicalKey};

static EVENTS: OnceLock<EventLoopProxy<Message>> = OnceLock::new();

unsafe extern "C" {
    fn desktop_install();
    fn desktop_cd_auto(enabled: bool);
    fn desktop_menu(smoke: bool);
    fn desktop_shortcuts(enabled: bool) -> u32;
    fn desktop_playing(
        title: *const c_char,
        artist: *const c_char,
        duration: f64,
        position: f64,
        rate: f64,
        live: bool,
    );
    fn desktop_outputs(json: *const c_char, selected: *const c_char);
}

pub(crate) fn dispatch(message: Message) {
    if let Some(proxy) = EVENTS.get() {
        let _ = proxy.send_event(message);
    }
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

#[unsafe(no_mangle)]
unsafe extern "C" fn desktop_cd_mount(path: *const c_char) {
    if let Ok(s) = unsafe { CStr::from_ptr(path) }.to_str() {
        let _ = EVENTS.get().unwrap().send_event(Message::Mounted(s.into()));
    }
}

fn finder_path(url: &str) -> Option<PathBuf> {
    if !url.starts_with("file:///") || url.starts_with("file:////") {
        return None;
    }
    let path = yarixamp_core::playback::local_path(url).ok()?;
    path.is_absolute().then_some(path)
}

#[unsafe(no_mangle)]
unsafe extern "C" fn desktop_file(url: *const c_char, mode: i32) {
    if !url.is_null()
        && let Ok(url) = unsafe { CStr::from_ptr(url) }.to_str()
        && let Some(path) = finder_path(url)
    {
        let _ = EVENTS
            .get()
            .unwrap()
            .send_event(Message::Finder(path, (mode >= 0).then_some(mode == 1)));
    }
}

fn public_label(text: &str) -> &str {
    if text.contains("://") {
        "YarixAmp"
    } else if text.starts_with('/') {
        text.rsplit('/').next().unwrap_or_default()
    } else {
        text
    }
}

fn playing_labels(state: &State) -> (&str, &str) {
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

pub fn output_menu(devices: &[(String, String)], selected: Option<&str>) {
    let json = CString::new(serde_json::to_vec(devices).unwrap()).unwrap();
    let id = selected.and_then(|s| CString::new(s).ok());
    unsafe {
        desktop_outputs(
            json.as_ptr(),
            id.as_ref().map_or(std::ptr::null(), |id| id.as_ptr()),
        )
    }
}

pub fn now_playing(old: &State, new: &State) {
    if old.status == new.status
        && (new.status == Status::Stopped
            || (old.current == new.current
                && old.title == new.title
                && old.duration == new.duration
                && old.station.is_some() == new.station.is_some()
                && playing_labels(old) == playing_labels(new)
                && old.sound.speed_percent == new.sound.speed_percent
                && (new.position - old.position).abs() < 0.25))
    {
        return;
    }
    let (name, artist) = playing_labels(new);
    let title =
        (new.status != Status::Stopped).then(|| CString::new(name.replace('\0', "")).unwrap());
    let artist = CString::new(artist.replace('\0', "")).unwrap();
    let rate = if new.status == Status::Playing {
        new.sound.speed_percent as f64 / 100.
    } else {
        0.
    };
    unsafe {
        desktop_playing(
            title.as_ref().map_or(std::ptr::null(), |s| s.as_ptr()),
            artist.as_ptr(),
            new.duration,
            new.position,
            rate,
            new.station.is_some(),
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

    pub fn mac_menu(&mut self) {
        unsafe { desktop_menu(self.smoke) };
        unsafe { desktop_cd_auto(self.writer.autoplay && !self.smoke) };
        self.register_shortcuts();
        self.shell_visibility();
        if !self.smoke {
            self.refresh_outputs();
        }
    }

    pub fn register_shortcuts(&self) {
        let failed = unsafe { desktop_shortcuts(!self.smoke && self.view.global_shortcuts) };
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
            key if key.starts_with("ax-") && value.is_finite() => {
                self.access_action(key, value, el)
            }
            key if key == "plugins" || key.starts_with("plugins-") => {
                self.plugin_action(key, value as usize)
            }
            "avs" | "milk" | "goom" => self.studio_action(name),
            key if key.starts_with("studio-") => self.studio_action(name),
            "close" if self.studio_key() => self.studio_action(name),
            "video-close" if el.exiting() => {}
            key if key.starts_with("video-") => self.video_action(key),
            "close" if self.close_movie() => {}
            "about" => self.show_dialog(el, support::Kind::About),
            "dialog-left" => self.dialog_button(0),
            "dialog-right" => self.dialog_button(1),
            "dialog-close" => self.dialog_button(2),
            "close"
                if self
                    .dialog
                    .as_ref()
                    .is_some_and(|d| d.display.window.has_focus()) =>
            {
                self.dialog = None
            }
            "updates" => self.check_updates(),
            "support" => open_browser(support::URL),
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
            "outputs" => {
                self.send(Command::Route(value as u8));
                self.refresh_outputs();
                if value == 2. {
                    self.check_monitors = true;
                }
            }
            "active" => self.refresh_login(),
            "screens" => {
                self.check_monitors = true;
                self.redraw();
            }
            key if key.starts_with("output:") => {
                let id = &key[7..];
                if id.is_empty() || self.setup.devices.iter().any(|(uid, _)| uid == id) {
                    self.send(Command::Output((!id.is_empty()).then(|| id.to_owned())));
                }
            }
            "types" => self.file_types(),
            "servers" => self.open_servers(),
            "cd" => self.open_cd(None),
            "cd-auto" => {
                self.writer.autoplay ^= true;
                unsafe { desktop_cd_auto(self.writer.autoplay) };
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
                    if d.window.is_visible() == Some(false) {
                        d.window.set_visible(true);
                    }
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
            "skin-museum" => self.open_museum(el),
            "skin-classic" => self.classic(true),
            "skin-afterglow" => self.change_skin(None),
            "bookmark" | "bookmark-selection" => {
                if let Err(e) = self.bookmark(name == "bookmark-selection") {
                    profile::warn(e);
                }
            }
            "settings" => self.show_settings(el),
            "bookmarks" => {
                self.win(Panel::Main).set_minimized(false);
                self.win(Panel::Main).focus_window();
                self.manage_bookmarks();
            }
            "eq" => self.toggle(Panel::Eq),
            "playlist" => self.toggle(Panel::Playlist),
            "audio" => self.open_setup(el),
            "library-settings" => self.open_settings(el, 6),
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

pub fn prompt<T: serde::de::DeserializeOwned>(
    input: &str,
    dialog: unsafe extern "C" fn(*const c_char) -> *mut c_char,
) -> Result<Option<T>, Box<dyn std::error::Error>> {
    unsafe extern "C" {
        fn desktop_types_free(ptr: *mut c_char);
    }
    let ptr = unsafe { dialog(CString::new(input)?.as_ptr()) };
    if ptr.is_null() {
        return Ok(None);
    }
    let result = serde_json::from_slice(unsafe { CStr::from_ptr(ptr) }.to_bytes());
    unsafe { desktop_types_free(ptr) };
    Ok(Some(result?))
}

impl App {
    pub fn stack_panels(&self, active: Panel) {
        unsafe extern "C" {
            fn desktop_stack_panel(active: *mut std::ffi::c_void, panel: *mut std::ffi::c_void);
        }
        let win = self.win(active);
        if !win.has_focus() {
            return;
        }
        let Some(front) = accessibility::view(win) else {
            return;
        };
        for panel in self.displays.iter().rev().flatten() {
            if panel.window.id() != win.id()
                && let Some(view) = accessibility::view(&panel.window)
            {
                // Both views belong to live winit windows on the main thread.
                unsafe { desktop_stack_panel(front, view) };
            }
        }
    }
    pub fn shell_visibility(&self) {
        unsafe extern "C" {
            fn desktop_visibility(menu: bool, hide: bool);
        }
        if !self.smoke {
            unsafe { desktop_visibility(self.view.display.menu_bar, self.view.display.hide_dock) }
        }
    }
    pub fn main_hover(&mut self, inside: bool) {
        use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
        unsafe extern "C" {
            fn desktop_tip(view: *mut std::ffi::c_void, text: *const c_char);
        }
        let (x, y) = self.point(Panel::Main);
        let active = inside && !self.view.shade[0] && self.view.menu.is_none();
        let hover = active && (7..=21).contains(&x) && (20..=65).contains(&y);
        if self.view.hover_clutter != hover {
            self.view.hover_clutter = hover;
            if !self.view.display.clutter {
                self.win(Panel::Main).request_redraw()
            }
        }
        let tip = if active && self.view.display.tips {
            match (x, y) {
                (24..=99, 43..=58) => "Change visualization",
                (10..=18, 47..=54) => "Change player size",
                (39..=99, 26..=39) => "Elapsed or remaining time",
                (107..=174, 57..=69) => "Volume",
                (177..=214, 57..=69) => "Balance",
                (16..=263, 72..=81) => "Seek",
                (219..=241, 58..=69) => "Equalizer",
                (242..=264, 58..=69) => "Playlist",
                (164..=209, 89..=103) => "Shuffle",
                (210..=237, 89..=103) => "Repeat",
                (253..=265, 91..=105) => {
                    if !self.setup.library.bolt_library {
                        "About"
                    } else {
                        "Media Library"
                    }
                }
                _ => button(x, y).map_or("", |i| {
                    ["Previous", "Play", "Pause", "Stop", "Next", "Open files"][i]
                }),
            }
        } else {
            ""
        };
        if let Ok(handle) = self.win(Panel::Main).window_handle()
            && let RawWindowHandle::AppKit(raw) = handle.as_raw()
        {
            let text = CString::new(tip).unwrap();
            unsafe {
                desktop_tip(
                    raw.ns_view.as_ptr(),
                    if tip.is_empty() {
                        std::ptr::null()
                    } else {
                        text.as_ptr()
                    },
                )
            }
        }
    }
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
