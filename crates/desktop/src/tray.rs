// Tray callbacks only post events. The winit thread owns every player window.
use super::*;
use winit::event_loop::EventLoopProxy;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(windows)]
mod win;
#[cfg(windows)]
pub(crate) use win::owned_panel;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    Available(bool),
    Activate,
    Show,
    Hide,
    Open,
    Toggle,
    Previous,
    Next,
    Stop,
    Library,
    Settings,
    Quit,
}
use Action::*;

const MENU: &[(Action, &str)] = &[
    (Show, "Show Player"),
    (Hide, "Minimize to Tray"),
    (Open, "Open Files…"),
    (Previous, "Previous Track"),
    (Toggle, "Play / Pause"),
    (Stop, "Stop"),
    (Next, "Next Track"),
    (Library, "Media Library"),
    (Settings, "Settings…"),
    (Quit, "Quit YarixAmp"),
];

fn item(id: i32) -> Option<Action> {
    MENU.get(usize::try_from(id).ok()?.checked_sub(1)?)
        .map(|entry| entry.0)
}

#[derive(Default)]
pub struct Tray {
    available: bool,
    verified: bool,
    pub minimized: bool,
    pub hidden: bool,
    #[cfg(windows)]
    _icon: Option<Rc<win::Icon>>,
}

impl Tray {
    pub fn start(_window: &Window, proxy: EventLoopProxy<Message>) -> Self {
        #[cfg(windows)]
        {
            let icon = win::Icon::install(_window, proxy);
            Self {
                available: icon.as_ref().is_some_and(|icon| icon.add()),
                _icon: icon,
                ..Default::default()
            }
        }
        #[cfg(target_os = "linux")]
        {
            linux::start(proxy);
            Self::default()
        }
    }
    fn visibility(&mut self, action: Action) -> Option<bool> {
        match action {
            Available(ready) => {
                self.available = ready;
                (!ready && self.hidden).then_some(true)
            }
            Activate => Some(self.hidden || self.minimized),
            Show => Some(true),
            Hide if self.available => Some(false),
            _ => None,
        }
    }
}

impl App {
    pub fn verify_tray_restore(&mut self, el: &ActiveEventLoop) -> bool {
        if self.tray.verified {
            return false;
        }
        self.tray.verified = true;
        #[cfg(windows)]
        {
            use windows_sys::Win32::UI::WindowsAndMessaging::*;
            use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
            let hwnd = |window: &Window| {
                let RawWindowHandle::Win32(raw) = window.window_handle().unwrap().as_raw() else {
                    unreachable!()
                };
                raw.hwnd.get() as windows_sys::Win32::Foundation::HWND
            };
            let main = hwnd(self.win(Panel::Main));
            for panel in [Panel::Eq, Panel::Playlist] {
                self.toggle(panel);
                self.sync_windows(el);
                assert!(self.displays[panel as usize].is_none());
                self.toggle(panel);
                self.sync_windows(el);
                let child = hwnd(self.win(panel));
                self.shade(panel);
                self.shade(panel);
                assert_eq!(child, hwnd(self.win(panel)));
                self.win(panel).set_visible(false);
                self.win(panel).set_visible(true);
                // Both HWNDs belong to the current event loop.
                unsafe {
                    assert_eq!(GetWindow(child, GW_OWNER), main);
                    assert_eq!(
                        GetWindowLongW(child, GWL_EXSTYLE) as u32
                            & (WS_EX_APPWINDOW | WS_EX_TOOLWINDOW),
                        WS_EX_TOOLWINDOW
                    );
                }
                assert!(self.displays[panel as usize].as_ref().unwrap().painted);
            }
        }
        let visible = self.view.visible;
        let current = self.state.current;
        self.tray_action(el, Available(true));
        self.tray_action(el, Hide);
        assert!(self.tray.hidden && self.displays.iter().flatten().all(|d| d.hidden));
        assert_eq!(self.displays[0].is_none(), self.stacked);
        self.tray_action(el, Available(false));
        assert!(!self.tray.hidden && self.displays[0].is_some());
        assert_eq!(visible, self.view.visible);
        assert_eq!(current, self.state.current);
        println!("Restored player after tray loss");
        true
    }

    pub fn tray_action(&mut self, el: &ActiveEventLoop, action: Action) {
        if let Some(show) = self.tray.visibility(action) {
            if show {
                self.tray.minimized = false;
                let hidden = std::mem::take(&mut self.tray.hidden);
                self.sync_windows(el);
                for d in self.displays.iter_mut().flatten() {
                    if hidden && !self.stacked {
                        d.window.set_visible(true);
                    }
                    d.window.set_minimized(false);
                    d.hidden = false;
                    d.window.request_redraw();
                }
                self.check_monitors = true;
                self.win(Panel::Main).focus_window();
            } else if self.tray.available && !self.tray.hidden {
                self.finish_drag();
                self.view.menu = None;
                self.view.pressed = None;
                for p in PANELS {
                    self.cursors.leave(p);
                }
                self.tray.hidden = true;
                if self.stacked {
                    // Wayland cannot unminimize a surface. Remap it from the live view on Show.
                    self.displays[0] = None;
                } else {
                    for d in self.displays.iter_mut().flatten() {
                        d.hidden = true;
                        d.painted = false;
                        d.window.set_visible(false);
                    }
                }
            }
            return;
        }
        match action {
            Hide => {
                self.tray.minimized = true;
                #[cfg(windows)]
                self.win(Panel::Main).set_minimized(true);
                #[cfg(not(windows))]
                for d in self.displays.iter().flatten() {
                    d.window.set_minimized(true);
                }
            }
            Toggle => self.send(Command::Toggle),
            Stop => self.send(Command::Stop),
            Previous | Next => self.send(Command::Step(action == Previous)),
            Open => {
                self.tray_action(el, Show);
                self.open();
            }
            Library => self.open_library(el),
            Settings => self.show_settings(el),
            Quit => el.exit(),
            _ => {}
        }
    }
}

#[test]
fn menu_ids_and_recovery() {
    assert_eq!(item(0), None);
    assert_eq!(item(-1), None);
    assert_eq!(item(MENU.len() as i32 + 1), None);
    for (i, (action, _)) in MENU.iter().enumerate() {
        assert_eq!(item(i as i32 + 1), Some(*action));
    }
    let mut tray = Tray::default();
    assert_eq!(tray.visibility(Hide), None);
    assert_eq!(tray.visibility(Available(true)), None);
    assert_eq!(tray.visibility(Activate), Some(false));
    tray.hidden = true;
    assert_eq!(tray.visibility(Activate), Some(true));
    assert_eq!(tray.visibility(Available(false)), Some(true));
    assert_eq!(tray.visibility(Hide), None);
}
