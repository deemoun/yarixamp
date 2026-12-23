use super::{
    catalog::{self, Entry, PAGE},
    *,
};
use crate::{
    Display,
    controls::{self, Paint, Palette},
};
use image::RgbImage;
use std::sync::{Arc, Weak};
use winit::{
    dpi::LogicalSize,
    event::{ElementState, MouseButton, WindowEvent},
    event_loop::{ActiveEventLoop, EventLoopProxy},
    keyboard::{Key, ModifiersState, NamedKey},
    window::Window,
};

const W: usize = 736;
const H: usize = 602;
const FIRST: usize = 5;
const SEARCH: usize = 1;
const INSTALLED: usize = 2;
const PREV: usize = 3;
const NEXT: usize = 4;
fn rect(i: usize) -> [usize; 4] {
    match i {
        0 => [12, 12, 432, 24],
        SEARCH => [452, 12, 140, 24],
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
    online: bool,
    offset: usize,
    loading: bool,
    next: bool,
    focus: usize,
    zoom: Option<usize>,
    selected: bool,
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
        online: bool,
        offset: usize,
        query: String,
    ) {
        self.state = State {
            input: query.clone(),
            query: query.clone(),
            online,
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
            let rows = match catalog::page(&dir, online, &query, offset) {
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
            let workers = if online { 2 } else { 1 };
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
        let mut pixels = d.surface.buffer_mut()?;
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
                pixels: &mut pixels,
                dpi: d.window.scale_factor() as f32,
                #[cfg(target_os = "macos")]
                access: Some(&mut tree),
            },
            active,
            busy,
        );
        pixels.present()?;
        #[cfg(target_os = "macos")]
        d.accessible(tree);
        d.painted = true;
        Ok(())
    }
}

impl State {
    fn bounds(&self, i: usize) -> [usize; 4] {
        if self.zoom == Some(i) {
            [12, 76, W - 24, 480]
        } else {
            rect(i)
        }
    }
    fn visible(&self, i: usize) -> bool {
        match i {
            PREV => self.offset > 0,
            NEXT => self.next,
            FIRST.. => self.zoom.is_none_or(|z| z == i),
            _ => true,
        }
    }

    fn render(&self, p: &mut Paint, active: Option<&Path>, busy: bool) {
        let t = p.theme;
        p.pixels.fill(t.face);
        let [x, y, w, h] = self.bounds(self.focus);
        p.rect(x - 2, y - 2, w + 4, h + 4, t.highlight);
        p.rect(
            12,
            12,
            432,
            24,
            if self.selected { t.selected } else { t.bg },
        );
        let text = if self.input.is_empty() {
            "Search skins by name or keyword".into()
        } else {
            let start = self.input.chars().count().saturating_sub(48);
            self.input.chars().skip(start).collect::<String>()
        };
        p.label(
            19,
            13,
            416,
            &text,
            if self.selected {
                t.selected_text
            } else {
                t.ink
            },
        );
        #[cfg(target_os = "macos")]
        if let Some(tree) = p.access.as_deref_mut() {
            tree.click(&format!("Search skins, {}", self.input), rect(0));
        }
        for (i, title, primary) in [
            (SEARCH, "Search online", self.online),
            (INSTALLED, "Installed", !self.online),
            (PREV, "Previous", false),
            (NEXT, "Next", false),
        ] {
            let [x, y, w, _] = rect(i);
            if !self.visible(i) {
                continue;
            }
            p.action(x, y, w, title, primary);
        }
        let hint = if self.online {
            "Online   /   Click a preview to enlarge it. Choose Installed to return offline."
        } else {
            "Offline   /   Search online sends your query to the Winamp Skin Museum and loads previews."
        };
        p.label(13, 44, W - 26, hint, t.label);
        for (i, e) in self.entries.iter().enumerate() {
            if !self.visible(i + FIRST) {
                continue;
            }
            let [x, y, w, h] = self.bounds(i + FIRST);
            let current = e.path.as_deref() == active;
            p.rect(x, y, w, h, t.bg);
            if current {
                p.rect(x, y, w, 3, t.accent);
            }
            p.label(
                x + 8,
                y + 3,
                w - 16,
                &e.name,
                if current { t.accent } else { t.ink },
            );
            match &self.images[i] {
                Some(Some(img)) => {
                    let (width, height) = if self.zoom.is_some() {
                        (330, 418)
                    } else {
                        (140, 178)
                    };
                    thumbnail(p, x + (w - width) / 2, y + 24, width, height, img);
                    #[cfg(target_os = "macos")]
                    if let Some(tree) = p.access.as_deref_mut() {
                        tree.click(&format!("Toggle preview of {}", e.name), [x, y, w, h - 30]);
                    }
                }
                Some(None) => p.label(x + 55, y + 102, 160, "Preview unavailable", t.ink),
                None => p.label(x + 72, y + 102, 160, "Loading…", t.ink),
            }
            let action = if current {
                "Active"
            } else if e.installed() {
                "Apply"
            } else {
                "Install & apply"
            };
            p.action(x + 6, y + h - 29, w - 12, action, current);
            #[cfg(target_os = "macos")]
            if let Some(tree) = p.access.as_deref_mut() {
                tree.describe_last(format!("{action} {}", e.name));
            }
        }
        if !self.online && self.entries.len() == 1 && self.query.is_empty() && self.offset == 0 {
            p.sized_label(20., 275, 134, 430, "Discover classic skins", t.accent);
            p.label(
                275,
                171,
                430,
                "Choose Search online to browse the museum.",
                t.label,
            );
            p.label(
                275,
                194,
                430,
                "You can also type a name or style before connecting.",
                t.label,
            );
            p.label(
                275,
                228,
                430,
                "Installed skins stay available offline.",
                t.label,
            );
        }
        if self.entries.is_empty() {
            let hint = self.error.as_deref().unwrap_or(if self.loading {
                "Loading skins…"
            } else {
                "No matching skins. Try a different search."
            });
            p.rect(12, 76, W - 24, 480, t.bg);
            p.sized_label(18., 36, 267, W - 72, hint, t.ink);
        }
        let status = if busy {
            "Installing skin…".to_owned()
        } else if self.zoom.is_some() {
            "Click the preview or press Esc to return".into()
        } else if self.loading {
            "Loading…".into()
        } else {
            format!(
                "Page {}     ·     {}     ·     Enter to search, Tab to navigate",
                self.offset / PAGE + 1,
                if self.online { "Online" } else { "Offline" }
            )
        };
        p.label(180, 567, 420, &status, t.label);
    }

    fn type_text(&mut self, text: &str) {
        if self.selected {
            self.input.clear();
        }
        self.focus = 0;
        self.zoom = None;
        self.selected = false;
        let space = 96 - self.input.chars().count();
        self.input
            .extend(text.chars().filter(|c| !c.is_control()).take(space));
    }
}

fn thumbnail(p: &mut Paint, x: usize, y: usize, width: usize, height: usize, img: &RgbImage) {
    let (w, h) = (p.px(width), p.px(height));
    let (left, top) = (p.px(x), p.px(y));
    for dy in 0..h.min((p.pixels.len() / p.width).saturating_sub(top)) {
        for dx in 0..w.min(p.width.saturating_sub(left)) {
            let [r, g, b] = img
                .get_pixel(
                    (dx * img.width() as usize / w) as u32,
                    (dy * img.height() as usize / h) as u32,
                )
                .0;
            p.pixels[(top + dy) * p.width + left + dx] = u32::from_be_bytes([0, r, g, b]);
        }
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
            .with_inner_size(LogicalSize::new(W as u32, H as u32))
            .with_resizable(false);
        let display = Display::new(el, attrs);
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
            false,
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
                        s.focus = i;
                        b.display.window.request_redraw();
                    }
                    return;
                }
                if x < l + 6 || x >= l + w - 6 || y >= t + h - 5 {
                    return;
                }
            }
            self.museum_action(i);
        }
    }

    fn museum_action(&mut self, i: usize) {
        let (Some(b), Some(profile)) = (&mut self.museum, &self.profile) else {
            return;
        };
        let s = &mut b.state;
        b.display.window.request_redraw();
        s.selected = false;
        if i == 0 {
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
                self.download_skin(path, &id);
            }
            return;
        }
        if s.loading && s.online && i != INSTALLED {
            return;
        }
        let (online, offset, query) = match i {
            SEARCH => (true, 0, s.input.trim().to_owned()),
            INSTALLED => (false, 0, String::new()),
            PREV if s.offset > 0 => (s.online, s.offset - PAGE, s.query.clone()),
            NEXT if s.next => (s.online, s.offset + PAGE, s.query.clone()),
            _ => return,
        };
        b.load(
            profile.dir.join("Skins"),
            self.proxy.clone(),
            online,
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
            WindowEvent::CursorMoved { position, .. } => b.display.cursor = position,
            WindowEvent::MouseInput {
                button: MouseButton::Left,
                state: ElementState::Pressed,
                ..
            } => {
                let point = b
                    .display
                    .cursor
                    .to_logical::<f64>(b.display.window.scale_factor());
                self.museum_click(point.x as usize, point.y as usize);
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
                        s.selected = true;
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
                        if s.focus == 0 && !s.online {
                            if let Some(profile) = &self.profile {
                                let query = s.input.trim().to_string();
                                b.load(
                                    profile.dir.join("Skins"),
                                    self.proxy.clone(),
                                    false,
                                    0,
                                    query,
                                );
                            }
                        } else {
                            let i = if s.focus == 0 { SEARCH } else { s.focus };
                            self.museum_action(i);
                        }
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
