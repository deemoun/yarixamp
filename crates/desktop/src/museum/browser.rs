mod render;
use super::{
    catalog::{self, Entry, Mode, PAGE},
    *,
};
use crate::{
    Display,
    controls::{self, Paint, Palette},
};
use image::RgbImage;
use std::sync::{Arc, Weak};
use winit::{
    event::{ElementState, MouseButton, WindowEvent},
    event_loop::{ActiveEventLoop, EventLoopProxy},
    keyboard::{Key, ModifiersState, NamedKey},
    window::Window,
};

const W: usize = 736;
const H: usize = 602;
const CLEAR: usize = 1;
const SEARCH: usize = 2;
const MODERN: usize = 3;
const INSTALLED: usize = 4;
const PREV: usize = 5;
const NEXT: usize = 6;
const FIRST: usize = 7;
fn rect(i: usize) -> [usize; 4] {
    match i {
        0 => [12, 12, 306, 24],
        CLEAR => controls::clear_rect(rect(0)),
        SEARCH => [326, 12, 132, 24],
        MODERN => [466, 12, 126, 24],
        INSTALLED => [600, 12, 124, 24],
        PREV => [12, 566, 112, 24],
        NEXT => [612, 566, 112, 24],
        _ => [
            12 + (i - FIRST) % 3 * 240,
            76 + (i - FIRST) / 3 * 244,
            232,
            236,
        ],
    }
}
pub struct Browser {
    pub display: Display,
    font: ab_glyph::FontVec,
    state: State,
    mods: ModifiersState,
}
#[derive(Default)]
struct State {
    input: String,
    query: String,
    mode: Mode,
    offset: usize,
    loading: bool,
    next: bool,
    focus: usize,
    zoom: Option<usize>,
    selected: bool,
    caret: controls::SearchCaret,
    error: Option<String>,
    entries: Vec<Entry>,
    images: [Option<Option<RgbImage>>; PAGE],
    token: Arc<()>,
}
pub struct Update(Weak<()>, Event);
enum Event {
    Page(Result<Vec<Entry>, String>),
    Preview(usize, Option<RgbImage>),
}

impl Browser {
    pub(crate) fn blink(&mut self, el: &ActiveEventLoop) {
        let s = &mut self.state;
        s.caret
            .blink(&self.display, el, s.focus == 0 && !s.selected);
    }

    pub(crate) fn ready(&self) -> bool {
        !self.state.loading
            && self.display.painted
            && self.state.images[..self.state.entries.len()]
                .iter()
                .all(Option::is_some)
    }

    pub fn update(&mut self, Update(token, event): Update) {
        if token.strong_count() == 0 {
            return;
        }
        let s = &mut self.state;
        match event {
            Event::Page(result) => {
                s.loading = false;
                match result {
                    Err(e) => s.error = Some(e),
                    Ok(mut entries) => {
                        s.next = entries.len() > PAGE;
                        entries.truncate(PAGE);
                        s.entries = entries;
                    }
                }
            }
            Event::Preview(i, image) => s.images[i] = Some(image),
        }
        self.display.window.request_redraw();
    }

    fn load(
        &mut self,
        dir: PathBuf,
        proxy: EventLoopProxy<Message>,
        mode: Mode,
        offset: usize,
        query: String,
    ) {
        self.state = State {
            input: query.clone(),
            query: query.clone(),
            mode: mode.clone(),
            offset,
            loading: true,
            ..Default::default()
        };
        self.display.window.request_redraw();
        let token = Arc::downgrade(&self.state.token);
        std::thread::spawn(move || {
            if token.strong_count() == 0 {
                return;
            }
            let send = |event| {
                proxy
                    .send_event(Message::Museum(Update(token.clone(), event)))
                    .is_ok()
            };
            let rows = match catalog::page(&dir, &mode, &query, offset) {
                Ok(rows) => rows,
                Err(e) => {
                    send(Event::Page(Err(e.to_string())));
                    return;
                }
            };
            if token.strong_count() == 0 || !send(Event::Page(Ok(rows.clone()))) {
                return;
            }
            // Bound simultaneous preview requests and stop scheduling on close or a new search.
            let workers = if mode.online() { 2 } else { 1 };
            std::thread::scope(|scope| {
                for start in 0..workers {
                    let (rows, token, send) = (&rows, &token, &send);
                    scope.spawn(move || {
                        for i in (start..rows.len().min(PAGE)).step_by(workers) {
                            if token.strong_count() == 0
                                || !send(Event::Preview(i, rows[i].preview()))
                            {
                                break;
                            }
                        }
                    });
                }
            });
        });
    }

    fn draw(
        &mut self,
        theme: Palette,
        active: Option<&Path>,
        busy: bool,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let d = &mut self.display;
        let size = d.window.inner_size();
        if size.width == 0 || size.height == 0 {
            return Ok(());
        }
        #[cfg(target_os = "macos")]
        if !d.painted {
            d.theme_titlebar();
        }
        d.surface
            .resize(size.width.try_into()?, size.height.try_into()?)?;
        let fit = crate::windows::PanelFit::new(size, W, H);
        let mut pixels = d.surface.buffer_mut()?;
        pixels.fill(theme.face);
        #[cfg(target_os = "macos")]
        let mut tree = crate::accessibility::Tree::new(W, H);
        #[cfg(target_os = "macos")]
        {
            tree.museum = true;
        }
        self.state.render(
            &mut Paint {
                theme,
                font: &self.font,
                width: size.width as usize,
                pixels: &mut pixels[fit.top * size.width as usize + fit.left..],
                dpi: fit.dpi,
                #[cfg(target_os = "macos")]
                access: Some(&mut tree),
            },
            active,
            busy,
        );
        pixels.present()?;
        #[cfg(target_os = "macos")]
        {
            tree.fit(&fit, size);
            d.accessible(tree);
        }
        d.painted = true;
        Ok(())
    }
}

impl State {
    fn bounds(&self, i: usize) -> [usize; 4] {
        if i == 0 && self.visible(CLEAR) {
            let [x, y, w, h] = rect(0);
            [x, y, w - rect(CLEAR)[2], h]
        } else if self.zoom == Some(i) {
            [12, 76, W - 24, 480]
        } else {
            rect(i)
        }
    }
    fn visible(&self, i: usize) -> bool {
        match i {
            CLEAR => !self.input.is_empty(),
            PREV => self.offset > 0,
            NEXT => self.next,
            FIRST.. => self.zoom.is_none_or(|z| z == i),
            _ => true,
        }
    }

    fn clear_search(&mut self) {
        self.input.clear();
        self.type_text("");
    }

    fn type_text(&mut self, text: &str) {
        if self.selected {
            self.input.clear();
        }
        self.caret.reset();
        self.focus = 0;
        self.zoom = None;
        self.selected = false;
        let space = 96 - self.input.chars().count();
        self.input
            .extend(text.chars().filter(|c| !c.is_control()).take(space));
    }
}

impl App {
    pub(crate) fn open_museum(&mut self, el: &ActiveEventLoop) {
        if let Some(b) = &self.museum {
            b.display.window.set_minimized(false);
            return b.display.window.focus_window();
        }
        let Some(profile) = &self.profile else {
            return profile::warn("Skin Museum requires a writable profile.");
        };
        let Some(font) = controls::font() else {
            return profile::warn("No supported system font found.");
        };
        let attrs = Window::default_attributes()
            .with_title("YarixAmp   ·   Winamp Skin Museum")
            .with_resizable(true);
        let display = self.panel(el, attrs, (W, H), "museum");
        display.window.set_ime_allowed(true);
        let mut browser = Browser {
            display,
            font,
            state: State::default(),
            mods: Default::default(),
        };
        browser.load(
            profile.dir.join("Skins"),
            self.proxy.clone(),
            Mode::Installed,
            0,
            String::new(),
        );
        self.museum = Some(browser);
    }

    pub(crate) fn refresh_museum(&mut self) {
        if let Some(b) = &mut self.museum {
            b.display.painted = false;
            b.display.window.request_redraw();
        }
    }

    pub(crate) fn museum_click(&mut self, x: usize, y: usize) {
        let Some(b) = &mut self.museum else { return };
        let s = &mut b.state;
        if let Some(i) = (0..FIRST + s.entries.len()).find(|&i| {
            if !s.visible(i) {
                return false;
            }
            let [l, t, w, h] = s.bounds(i);
            (l..l + w).contains(&x) && (t..t + h).contains(&y)
        }) {
            if i >= FIRST {
                let [l, t, w, h] = s.bounds(i);
                if y < t + h - 29 {
                    if matches!(s.images[i - FIRST], Some(Some(_))) {
                        s.zoom = if s.zoom.is_some() { None } else { Some(i) };
                        s.selected = false;
                        s.focus = i;
                        b.display.window.request_redraw();
                    }
                    return;
                }
                if x < l + 6 || x >= l + w - 6 || y >= t + h - 5 {
                    return;
                }
                if s.entries[i - FIRST].removable() {
                    if x >= l + w - 82 {
                        return self.delete_skin(i - FIRST);
                    }
                    if x >= l + w - 88 {
                        return;
                    }
                }
            }
            self.museum_action(i);
        }
    }

    fn delete_skin(&mut self, i: usize) {
        let (Some(b), Some(profile)) = (&mut self.museum, &self.profile) else {
            return;
        };
        let s = &b.state;
        let Some(entry) = s.entries.get(i).filter(|e| e.removable()) else {
            return;
        };
        let Some(path) = entry.path.as_deref() else {
            return;
        };
        let dir = profile.dir.join("Skins");
        let active = self.canvas.selection() == Some(path);
        let fallback = if active {
            "\nThe player will switch to Afterglow."
        } else {
            ""
        };
        let question = if cfg!(target_os = "macos") {
            "Move to Trash?"
        } else {
            "Permanently delete this file?"
        };
        if !profile::confirm(format!("{question}\n{}{fallback}", path.display())) {
            return;
        }
        if let Err(error) = remove_download(&dir, path) {
            return profile::warn(format!("Could not remove skin: {error}"));
        }
        let offset = if s.entries.len() == 1 && !s.next {
            s.offset.saturating_sub(PAGE)
        } else {
            s.offset
        };
        b.load(
            dir,
            self.proxy.clone(),
            Mode::Installed,
            offset,
            s.query.clone(),
        );
        if active {
            self.change_skin(None);
        }
    }

    fn museum_action(&mut self, i: usize) {
        let (Some(b), Some(profile)) = (&mut self.museum, &self.profile) else {
            return;
        };
        let s = &mut b.state;
        b.display.window.request_redraw();
        s.selected = false;
        if i == CLEAR {
            s.clear_search();
            return;
        }
        if i == 0 {
            s.caret.reset();
            s.focus = 0;
            return;
        }
        if i >= FIRST {
            let Some(e) = s.entries.get(i - FIRST) else {
                return;
            };
            if e.installed() {
                let path = e.path.clone();
                self.change_skin(path.as_deref());
            } else if let (Some(path), Some(id)) = (e.path.clone(), e.id.clone()) {
                if e.wal.is_some() && !matches!(s.images[i - FIRST], Some(Some(_))) {
                    return;
                }
                let wal = e.wal.clone();
                self.download_skin(path, &id, wal);
            }
            return;
        }
        if s.loading && s.mode.online() && i != INSTALLED {
            return;
        }
        let (mode, offset, query) = match i {
            MODERN => (
                match &s.mode {
                    Mode::Modern(_) => s.mode.clone(),
                    _ => Mode::Modern(Default::default()),
                },
                0,
                s.input.trim().to_owned(),
            ),
            SEARCH => (Mode::Classic, 0, s.input.trim().to_owned()),
            INSTALLED => (Mode::Installed, 0, String::new()),
            PREV if s.offset > 0 => (s.mode.clone(), s.offset - PAGE, s.query.clone()),
            NEXT if s.next => (s.mode.clone(), s.offset + PAGE, s.query.clone()),
            _ => return,
        };
        b.load(
            profile.dir.join("Skins"),
            self.proxy.clone(),
            mode,
            offset,
            query,
        );
    }

    pub(crate) fn museum_event(&mut self, event: WindowEvent) {
        let Some(b) = &mut self.museum else { return };
        let s = &mut b.state;
        match event {
            WindowEvent::CloseRequested => self.museum = None,
            WindowEvent::RedrawRequested => {
                if let Err(e) = b.draw(
                    self.canvas.theme,
                    self.canvas.selection(),
                    self.apply_download.is_some(),
                ) {
                    eprintln!("Skin Museum draw failed: {e}");
                }
            }
            WindowEvent::Occluded(hidden) => b.display.hidden = hidden,
            WindowEvent::CursorMoved { position, .. } => b.display.cursor = position,
            WindowEvent::MouseInput {
                button: MouseButton::Left,
                state: ElementState::Pressed,
                ..
            } => {
                let fit = crate::windows::PanelFit::new(b.display.window.inner_size(), W, H);
                if let Some((x, y)) = fit.point(b.display.cursor)
                    && x < W
                    && y < H
                {
                    self.museum_click(x, y);
                }
            }
            WindowEvent::ModifiersChanged(m) => b.mods = m.state(),
            WindowEvent::Ime(winit::event::Ime::Commit(text)) => {
                s.type_text(&text);
                b.display.window.request_redraw();
            }
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
                let ctrl = b.mods.super_key() || b.mods.control_key();
                b.display.window.request_redraw();
                match event.logical_key.as_ref() {
                    Key::Named(NamedKey::Escape) if s.zoom.is_some() => s.zoom = None,
                    Key::Named(NamedKey::Escape) => self.museum = None,
                    Key::Named(NamedKey::Delete | NamedKey::Backspace)
                        if s.focus >= FIRST && !event.repeat =>
                    {
                        let index = s.focus - FIRST;
                        self.delete_skin(index)
                    }
                    Key::Named(NamedKey::Space) if s.focus >= FIRST && !event.repeat => {
                        s.zoom = if s.zoom.is_some() {
                            None
                        } else {
                            Some(s.focus)
                        };
                    }
                    Key::Character("w" | "W") if ctrl => self.museum = None,
                    Key::Character("a" | "A") if ctrl => {
                        s.focus = 0;
                        s.selected = !s.input.is_empty();
                    }
                    Key::Named(NamedKey::Backspace) => {
                        if !s.selected {
                            s.input.pop();
                        }
                        s.type_text("");
                    }
                    Key::Named(NamedKey::Tab) => {
                        s.selected = false;
                        let n = FIRST + s.entries.len();
                        loop {
                            s.focus = (s.focus + if b.mods.shift_key() { n - 1 } else { 1 }) % n;
                            if s.visible(s.focus) {
                                break;
                            }
                        }
                    }
                    Key::Named(NamedKey::Enter) if !event.repeat => {
                        if s.focus == 0 && !s.mode.online() {
                            if let Some(profile) = &self.profile {
                                let query = s.input.trim().to_string();
                                b.load(
                                    profile.dir.join("Skins"),
                                    self.proxy.clone(),
                                    Mode::Installed,
                                    0,
                                    query,
                                );
                            }
                        } else {
                            let i = if s.focus == 0 {
                                if matches!(s.mode, Mode::Modern(_)) {
                                    MODERN
                                } else {
                                    SEARCH
                                }
                            } else {
                                s.focus
                            };
                            self.museum_action(i);
                        }
                    }
                    Key::Named(NamedKey::Space) if s.focus == CLEAR && !event.repeat => {
                        self.museum_action(CLEAR)
                    }
                    Key::Named(NamedKey::Space) if !ctrl => s.type_text(" "),
                    Key::Character(text) if !ctrl => s.type_text(text),
                    _ => {}
                }
            }
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => {
                b.display.window.request_redraw()
            }
            _ => {}
        }
    }
}
