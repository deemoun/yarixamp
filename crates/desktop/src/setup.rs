//! Desktop settings. Device discovery never opens an output stream.
use super::*;
use audio::{Sound, Visual};
use controls::{Paint, Palette};
use yarixamp_core::playback;

#[cfg(target_os = "macos")]
mod advanced;
pub(crate) mod catalog;
mod choices;
#[cfg(any(windows, target_os = "linux"))]
mod manager;
mod pages;
pub(crate) mod podcasts;
mod radio;
#[cfg(feature = "wasm-plugins")]
pub(crate) mod wasm;
const SIDE: usize = 178;
const WIDTH: usize = 506 + SIDE;
const HEIGHT: usize = 560;
const FOOTER: usize = HEIGHT - 36;
const FOOTER_END: usize = FOOTER + 24;
const VISUALS: [&str; 3] = ["Spectrum", "Waveform", "Off"];
const ROOMS: [&str; 7] = [
    "Small room",
    "Medium room",
    "Large room",
    "Medium hall",
    "Large hall",
    "Plate reverb",
    "Cathedral",
];
const OUTPUT_MODES: [&str; 3] = [
    "System default rate",
    "Match track rate",
    "Bit-perfect · full volume",
];
const MODE: usize = 1;
const NAMES: &[&str] = &[
    "Output",
    "Output mode",
    "Visualization",
    "Speed",
    "Pitch",
    "Reverb room",
    "Reverb mix",
    "Fade in",
    "Fade out",
    "Crossfade",
    "LFE mix",
    #[cfg(target_os = "macos")]
    "Trim silence",
];
const Y: &[usize] = &[
    38,
    67,
    130,
    166,
    202,
    238,
    274,
    343,
    379,
    415,
    451,
    #[cfg(target_os = "macos")]
    488,
];
const LEFT: usize = 152;
const RIGHT: usize = 372;

#[derive(Default)]
pub struct Setup {
    nav_hover: Option<usize>,
    #[cfg(any(windows, target_os = "linux"))]
    pub(crate) manager: manager::Manager,
    #[cfg(windows)]
    formats: windows::file_types::Selection,
    #[cfg(target_os = "linux")]
    defaults: [[bool; 11]; 2],
    #[cfg(target_os = "linux")]
    applying_defaults: bool,
    pub updates: updates::Schedule,
    pub skin_name: Option<String>,
    dropdown: Option<choices::Dropdown>,
    pub library: library::Options,
    pub(crate) display: Option<Display>,
    #[cfg(target_os = "macos")]
    login: i32,
    page: usize,
    mods: winit::keyboard::ModifiersState,
    pub(crate) plugin_catalog: bool,
    podcasts: podcasts::Podcasts,
    catalog: catalog::Catalog,
    #[cfg(feature = "wasm-plugins")]
    wasm_busy: bool,
    pub radio: radio::Directory,
    font: Option<ab_glyph::FontVec>,
    pub(crate) devices: Vec<(String, String)>,
    pub(crate) refresh_again: bool,
    selected: usize,
    loading: bool,
    error: Option<String>,
    focus: usize,
    dragging: bool,
}

fn range(row: usize) -> (i32, i32) {
    match row {
        MODE | 2 => (0, 2),
        3 => (50, 200),
        4 => (-24, 24),
        5 => (0, 6),
        6 | 10 => (0, 100),
        11 => (0, 97),
        _ => (0, 600),
    }
}
fn value(s: Sound, row: usize) -> i32 {
    match row {
        MODE => s.output_mode as i32,
        2 => s.visual as i32,
        3 => s.speed_percent as i32,
        4 => s.pitch_semitones as i32,
        5 => s.room as i32,
        6 => s.reverb_percent as i32,
        7 => (s.fade_in * 10.).round() as i32,
        8 => (s.fade_out * 10.).round() as i32,
        10 => s.lfe_percent as i32,
        11 => s.silence_db.map_or(0, |db| 97 + (db * 2.).round() as i32),
        _ => (s.crossfade * 10.).round() as i32,
    }
}
fn set(mut s: Sound, row: usize, n: i32) -> Sound {
    let (lo, hi) = range(row);
    let n = n.clamp(lo, hi);
    match row {
        MODE => {
            s.output_mode = [
                playback::OutputMode::System,
                playback::OutputMode::Follow,
                playback::OutputMode::BitPerfect,
            ][n as usize]
        }
        2 => s.visual = [Visual::Spectrum, Visual::Waveform, Visual::Off][n as usize],
        3 => s.speed_percent = n as u16,
        4 => s.pitch_semitones = n as i8,
        5 => s.room = n as u8,
        6 => s.reverb_percent = n as u8,
        7 => s.fade_in = n as f64 / 10.,
        8 => s.fade_out = n as f64 / 10.,
        9 => s.crossfade = n as f64 / 10.,
        10 => s.lfe_percent = n as u8,
        11 => s.silence_db = (n > 0).then_some((n - 97) as f64 / 2.),
        _ => {}
    }
    s
}
fn formatted(row: usize, n: i32) -> String {
    match row {
        MODE => OUTPUT_MODES[n as usize].into(),
        2 => VISUALS[n as usize].into(),
        3 | 6 => format!("{n}%"),
        4 => format!("{n:+} st"),
        5 => ROOMS[n as usize].into(),
        _ if n == 0 => "Off".into(),
        10 => format!("{n}%"),
        11 => format!("{:.1} dB", (n - 97) as f64 / 2.),
        _ => format!("{:.1} s", n as f64 / 10.),
    }
}

impl Setup {
    fn close(&mut self) {
        #[cfg(any(windows, target_os = "linux"))]
        {
            self.manager.edit = None;
        }
        self.dropdown = None;
        self.catalog.dismiss();
        self.catalog.folder = None;
        self.display = None;
        self.mods = Default::default();
        self.dragging = false;
    }

    pub fn owns(&self, id: WindowId) -> bool {
        self.display.as_ref().is_some_and(|d| d.window.id() == id)
    }
    pub fn ready(&self) -> bool {
        !self.loading && self.display.as_ref().is_some_and(|d| d.painted)
    }
    pub(crate) fn podcasts_visible(&self) -> bool {
        self.display.is_some() && self.page == pages::PODCASTS
    }
    pub fn redraw(&self) {
        if let Some(d) = &self.display {
            d.window.request_redraw();
        }
    }
    fn selected_id(&self) -> Option<String> {
        self.selected
            .checked_sub(1)
            .and_then(|n| self.devices.get(n))
            .map(|d| d.0.clone())
    }
    pub fn outputs(&mut self, outputs: Result<Vec<(String, String)>, String>, state: &State) {
        if self.page == 1 && self.focus == 0 {
            self.dropdown = None;
        }
        self.loading = false;
        self.error = None;
        match outputs {
            Ok(list) => self.devices = list,
            Err(e) => self.error = Some(e),
        }
        self.active_output(state);
    }
    pub(crate) fn active_output(&mut self, state: &State) {
        self.selected = self
            .devices
            .iter()
            .position(|(id, _)| Some(id) == state.output.as_ref())
            .map_or(0, |i| i + 1);
        self.redraw();
    }
    fn draw(
        &mut self,
        theme: Palette,
        state: &State,
        view: &View,
        scale: f64,
    ) -> Result<(), Box<dyn Error>> {
        let mut d = self.display.take().unwrap();
        let result = self.paint(&mut d, theme, state, view, scale);
        self.display = Some(d);
        result
    }
    fn paint(
        &self,
        d: &mut Display,
        theme: Palette,
        state: &State,
        view: &View,
        scale: f64,
    ) -> Result<(), Box<dyn Error>> {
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
        let fit = crate::windows::PanelFit::new(size, WIDTH, HEIGHT);
        let mut pixels = d.surface.buffer_mut()?;
        pixels.fill(theme.face);
        #[cfg(target_os = "macos")]
        let mut tree = crate::accessibility::Tree::new(WIDTH, HEIGHT);
        #[cfg(target_os = "macos")]
        {
            tree.settings = true;
        }
        self.render(
            &mut Paint {
                theme,
                #[cfg(target_os = "macos")]
                access: Some(&mut tree),
                font: self.font.as_ref().unwrap(),
                pixels: &mut pixels[fit.top * size.width as usize + fit.left..],
                width: size.width as usize,
                dpi: fit.dpi,
            },
            state,
            view,
            scale,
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
    fn audio(&self, p: &mut Paint, state: &State) {
        let error = self.error.as_deref().or(state.error.as_deref());
        for (y, name) in [
            (7, "Playback device"),
            (
                98,
                error.unwrap_or(
                    if state.sound.output_mode == playback::OutputMode::BitPerfect {
                        "Lower DAC volume first. Effects are bypassed."
                    } else {
                        "Display and effects"
                    },
                ),
            ),
            (312, "Track transitions and downmix"),
        ] {
            p.section(y, name);
        }
        for (i, y) in Y.iter().copied().enumerate() {
            if i == self.focus {
                p.rect(10, y, 3, 23, p.theme.accent);
            }
            p.label(19, y, 104, NAMES[i], p.theme.label);
            if i == 0 {
                let label = if self.loading {
                    "Finding outputs..."
                } else if self.selected == 0 {
                    "System default"
                } else {
                    let (id, name) = &self.devices[self.selected - 1];
                    if name.is_empty() { id } else { name }
                };
                choices::field(p, 1, i, NAMES[i], label);
                p.action(365, y, 55, "Apply", true);
                p.button(424, y, 72, "Refresh");
                continue;
            }
            let n = value(state.sound, i);
            let label = formatted(i, n);
            if matches!(i, MODE | 2 | 5) {
                choices::field(p, 1, i, NAMES[i], &label);
                continue;
            }
            p.button(118, y, 25, "-");
            #[cfg(target_os = "macos")]
            if let Some(tree) = p.access.as_deref_mut() {
                tree.describe_last(format!("Decrease {}, {label}", NAMES[i]));
            }
            p.button(381, y, 25, "+");
            #[cfg(target_os = "macos")]
            if let Some(tree) = p.access.as_deref_mut() {
                tree.describe_last(format!("Increase {}, {label}", NAMES[i]));
            }
            {
                let (lo, hi) = range(i);
                let x = LEFT + (n - lo) as usize * (RIGHT - LEFT) / (hi - lo) as usize;
                let t = p.theme;
                p.rounded(
                    [LEFT, y + 10, RIGHT - LEFT, 4],
                    2,
                    controls::mix(t.face, t.edge, 70),
                );
                p.rounded([LEFT, y + 10, x - LEFT, 4], 2, t.accent);
                p.rounded([x - 8, y + 4, 16, 16], 8, t.accent);
                p.rounded([x - 4, y + 8, 8, 8], 4, t.bg);
                p.label(416, y, 77, &label, p.theme.label);
            }
        }
        if let Some(hz) = state.output_hz {
            p.label(406, Y[MODE], 91, &format!("{hz} Hz"), p.theme.highlight);
        }
        let active = match &state.output {
            None => "System default",
            Some(id) => self
                .devices
                .iter()
                .find(|d| d.0 == *id)
                .map_or("Unavailable - choose another output", |d| d.1.as_str()),
        };
        p.rect(10, FOOTER - 10, WIDTH - SIDE - 20, 1, p.theme.edge);
        p.label(13, FOOTER + 1, 295, active, p.theme.label);
        p.button(310, FOOTER, 102, "Reset effects");
        p.button(418, FOOTER, 78, "Close");
    }
}

impl App {
    pub fn show_settings(&mut self, el: &ActiveEventLoop) {
        self.open_settings(el, self.setup.page);
    }
    pub fn open_setup(&mut self, el: &ActiveEventLoop) {
        self.open_settings(el, 1);
    }
    pub fn open_settings(&mut self, el: &ActiveEventLoop, page: usize) {
        if self.setup.display.is_none() || self.setup.page != page {
            self.select_page(page);
        }
        if let Some(d) = &self.setup.display {
            d.window.set_minimized(false);
            d.window.focus_window();
            return;
        }
        if self.setup.font.is_none() {
            self.setup.font = controls::font();
        }
        if self.setup.font.is_none() {
            profile::warn("No supported system font found.");
            return;
        }
        self.setup.nav_hover = None;
        let attrs = Window::default_attributes()
            .with_title("YarixAmp Settings")
            .with_resizable(true);
        self.setup.display = Some(self.panel(el, attrs, (WIDTH, HEIGHT), "settings"));
        self.refresh_outputs();
    }
    pub(crate) fn refresh_outputs(&mut self) {
        if self.setup.loading {
            self.setup.refresh_again = true;
            return;
        }
        self.setup.loading = true;
        let proxy = self.proxy.clone();
        std::thread::spawn(move || {
            let devices = playback::outputs().map_err(|e| e.to_string());
            let _ = proxy.send_event(Message::Outputs(devices));
        });
    }
    fn apply_output(&mut self) {
        if !self.setup.loading {
            self.setup.error = None;
            self.send(Command::Output(self.setup.selected_id()));
        }
    }
    fn adjust(&mut self, delta: i32) {
        let row = self.setup.focus;
        if row == 0 {
            let count = self.setup.devices.len() as i32 + 1;
            self.setup.selected = (self.setup.selected as i32 + delta).rem_euclid(count) as usize;
        } else {
            let mut n = value(self.state.sound, row) + delta;
            if matches!(row, MODE | 2 | 5) {
                n = n.rem_euclid(range(row).1 + 1);
            }
            self.send(Command::Effects(set(self.state.sound, row, n)));
        }
    }
    fn slide_effect(&self, x: usize) {
        let i = self.setup.focus;
        let (lo, hi) = range(i);
        let fraction = (x.clamp(LEFT, RIGHT) - LEFT) as f64 / (RIGHT - LEFT) as f64;
        self.send(Command::Effects(set(
            self.state.sound,
            i,
            lo + (fraction * f64::from(hi - lo)).round() as i32,
        )));
    }
    fn audio_click(&mut self, x: usize, y: usize) {
        if (FOOTER..FOOTER_END).contains(&y) {
            if (310..412).contains(&x) {
                self.send(Command::Effects(Sound {
                    output_mode: self.state.sound.output_mode,
                    visual: self.state.sound.visual,
                    ..Default::default()
                }));
            }
            return;
        }
        let Some(i) = Y.iter().position(|&top| (top..top + 24).contains(&y)) else {
            return;
        };
        self.setup.focus = i;
        if i == 0 {
            match x {
                80..=359 => self.open_dropdown(i),
                365..=419 => self.apply_output(),
                424..=495 => self.refresh_outputs(),
                _ => {}
            }
        } else {
            match x {
                118..=397 if matches!(i, MODE | 2 | 5) => self.open_dropdown(i),
                118..=142 => self.adjust(-1),
                381..=405 => self.adjust(1),
                148..=376 => {
                    self.setup.dragging = true;
                    self.slide_effect(x);
                }
                _ => {}
            }
        }
    }
    pub fn setup_event(&mut self, event: WindowEvent) {
        let d = self.setup.display.as_ref().unwrap();
        let fit = windows::PanelFit::new(d.window.inner_size(), WIDTH, HEIGHT);
        match event {
            WindowEvent::Occluded(hidden) => self.setup.display.as_mut().unwrap().hidden = hidden,
            WindowEvent::RedrawRequested => {
                if let Err(e) =
                    self.setup
                        .draw(self.canvas.theme, &self.state, &self.view, self.scale)
                {
                    eprintln!("Settings draw failed: {e}");
                }
                return;
            }
            WindowEvent::CursorLeft { .. } => {
                if self.setup.nav_hover.take().is_some() {
                    d.window.request_redraw();
                }
                return;
            }
            WindowEvent::CursorMoved { position, .. } => {
                let hover = fit
                    .point(position)
                    .and_then(|(x, y)| self.setup.navigation(x, y));
                if self.setup.nav_hover != hover {
                    self.setup.nav_hover = hover;
                    d.window.request_redraw();
                }
                let d = self.setup.display.as_mut().unwrap();
                d.cursor = position;
                let Some((x, y)) = fit.point(position) else {
                    return;
                };
                if let Some(menu) = &mut self.setup.dropdown {
                    menu.hover(x, y, &d.window);
                } else if self.setup.dragging {
                    self.slide_effect(x.saturating_sub(SIDE));
                }
                return;
            }
            WindowEvent::MouseInput {
                button: MouseButton::Left,
                state: ElementState::Pressed,
                ..
            } => {
                if let Some((x, y)) = fit.point(d.cursor)
                    && x < WIDTH
                    && y < HEIGHT
                {
                    self.setup_click(x, y);
                }
            }
            WindowEvent::MouseInput {
                button: MouseButton::Left,
                state: ElementState::Released,
                ..
            } => self.setup.dragging = false,
            WindowEvent::Focused(false) => {
                self.setup.dropdown = None;
                self.setup.dragging = false;
                self.setup.mods = Default::default();
            }
            WindowEvent::ModifiersChanged(mods) => {
                self.setup.mods = mods.state();
                return;
            }
            WindowEvent::MouseWheel { delta, .. } if self.setup.dropdown.is_some() => {
                let dy = match delta {
                    winit::event::MouseScrollDelta::LineDelta(_, y) => y,
                    winit::event::MouseScrollDelta::PixelDelta(p) => p.y as f32,
                };
                if dy != 0. {
                    self.setup
                        .dropdown
                        .as_mut()
                        .unwrap()
                        .step(if dy > 0. { -1 } else { 1 });
                }
            }
            WindowEvent::MouseWheel { delta, .. }
                if matches!(self.setup.page, 2 | pages::PODCASTS | pages::CATALOG) =>
            {
                let dy = match delta {
                    winit::event::MouseScrollDelta::LineDelta(_, y) => y,
                    winit::event::MouseScrollDelta::PixelDelta(p) => p.y as f32,
                };
                let step = -dy.signum() as isize;
                if self.setup.page == 2 {
                    self.setup.radio.step(step);
                } else if self.setup.page == pages::PODCASTS {
                    self.setup.podcasts.step(step);
                } else {
                    self.setup.catalog.step(step);
                }
            }
            WindowEvent::CloseRequested => self.setup.close(),
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
                use NamedKey::*;
                let key = event.logical_key.as_ref();
                if self.setup.dropdown.is_some() {
                    self.dropdown_key(key, event.repeat);
                    self.setup.redraw();
                    return;
                }
                #[cfg(any(windows, target_os = "linux"))]
                if self.setup.page == pages::PLUGINS && self.plugin_key(key.clone(), event.repeat) {
                    self.setup.redraw();
                    return;
                }
                if let Key::Named(k) = key
                    && let Some(page) = self.setup.page_key(k)
                {
                    if !event.repeat {
                        self.select_page(page);
                    }
                    return;
                }
                match key {
                    Key::Named(Escape) => self.setup.close(),
                    key if self.setup.page == pages::PODCASTS => {
                        self.podcast_key(key, event.repeat)
                    }
                    key if self.setup.page == pages::CATALOG => self.catalog_key(key, event.repeat),
                    key if self.setup.page == 2 => self.radio_key(key, event.repeat),
                    Key::Named(key) if self.setup.move_focus(key) => {}
                    Key::Named(Enter | Space) if !event.repeat => {
                        if self.setup.page != 1 {
                            self.apply_option();
                        } else if self.setup.focus == 0
                            && key == Key::Named(Enter)
                            && self.setup.selected_id() != self.state.output
                        {
                            self.apply_output();
                        } else if matches!(self.setup.focus, 0 | MODE | 2 | 5) {
                            self.open_dropdown(self.setup.focus);
                        }
                    }
                    _ if self.setup.page != 1 => return,
                    Key::Named(ArrowLeft) => self.adjust(-1),
                    Key::Named(ArrowRight) => self.adjust(1),
                    Key::Named(F5) => self.refresh_outputs(),
                    _ => return,
                }
            }
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => {}
            _ => return,
        }
        self.setup.redraw();
    }
}

#[cfg(test)]
mod tests;
