//! Desktop settings. Device discovery never opens an output stream.
use super::*;
use audio::{Sound, Visual};
use controls::{Paint, Palette};
use yarixamp_core::playback;

#[cfg(target_os = "macos")]
mod advanced;
mod pages;
#[cfg(target_os = "macos")]
mod radio;
const SIDE: usize = 146;
const WIDTH: usize = 506 + SIDE;
const HEIGHT: usize = 476;
const ROOMS: [&str; 7] = [
    "Small room",
    "Medium room",
    "Large room",
    "Medium hall",
    "Large hall",
    "Plate reverb",
    "Cathedral",
];
const NAMES: [&str; 10] = [
    "Output",
    "Visualization",
    "Speed",
    "Pitch",
    "Reverb preset",
    "Reverb mix",
    "Fade in",
    "Fade out",
    "Crossfade",
    "Trim silence",
];
const Y: &[usize] = &[
    38,
    121,
    156,
    191,
    226,
    261,
    322,
    349,
    376,
    #[cfg(target_os = "macos")]
    403,
];
const LEFT: usize = 152;
const RIGHT: usize = 372;

#[derive(Default)]
pub struct Setup {
    pub library: library::Options,
    pub(crate) display: Option<Display>,
    #[cfg(target_os = "macos")]
    login: i32,
    page: usize,
    mods: winit::keyboard::ModifiersState,
    #[cfg(target_os = "macos")]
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
        1 => (0, 2),
        2 => (50, 200),
        3 => (-24, 24),
        4 => (0, 6),
        5 => (0, 100),
        9 => (0, 97),
        _ => (0, 600),
    }
}
fn value(s: Sound, row: usize) -> i32 {
    match row {
        1 => s.visual as i32,
        2 => s.speed_percent as i32,
        3 => s.pitch_semitones as i32,
        4 => s.room as i32,
        5 => s.reverb_percent as i32,
        6 => (s.fade_in * 10.).round() as i32,
        7 => (s.fade_out * 10.).round() as i32,
        9 => s.silence_db.map_or(0, |db| 97 + (db * 2.).round() as i32),
        _ => (s.crossfade * 10.).round() as i32,
    }
}
fn set(mut s: Sound, row: usize, n: i32) -> Sound {
    let (lo, hi) = range(row);
    let n = n.clamp(lo, hi);
    match row {
        1 => s.visual = [Visual::Spectrum, Visual::Waveform, Visual::Off][n as usize],
        2 => s.speed_percent = n as u16,
        3 => s.pitch_semitones = n as i8,
        4 => s.room = n as u8,
        5 => s.reverb_percent = n as u8,
        6 => s.fade_in = n as f64 / 10.,
        7 => s.fade_out = n as f64 / 10.,
        8 => s.crossfade = n as f64 / 10.,
        9 => s.silence_db = (n > 0).then_some((n - 97) as f64 / 2.),
        _ => {}
    }
    s
}
fn formatted(row: usize, n: i32) -> String {
    match row {
        1 => ["Spectrum", "Waveform", "Off"][n as usize].into(),
        2 | 5 => format!("{n}%"),
        3 => format!("{n:+} st"),
        4 => ROOMS[n as usize].into(),
        _ if n == 0 => "Off".into(),
        9 => format!("{:.1} dB", (n - 97) as f64 / 2.),
        _ => format!("{:.1} s", n as f64 / 10.),
    }
}

impl Setup {
    fn close(&mut self) {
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
        scale: usize,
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
        scale: usize,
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
        let mut pixels = d.surface.buffer_mut()?;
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
                pixels: &mut pixels,
                width: size.width as usize,
                dpi: d.window.scale_factor() as f32,
            },
            state,
            view,
            scale,
        );
        pixels.present()?;
        #[cfg(target_os = "macos")]
        d.accessible(tree);
        d.painted = true;
        Ok(())
    }
    fn audio(&self, p: &mut Paint, state: &State) {
        for (y, name) in [
            (7, "Playback device"),
            (91, "Display and effects"),
            (296, "Track transitions"),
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
                p.rect(94, y, 214, 24, p.theme.bg);
                p.label(99, y, 204, label, p.theme.ink);
                p.button(311, y, 24, "<");
                #[cfg(target_os = "macos")]
                if let Some(tree) = p.access.as_deref_mut() {
                    tree.describe_last(format!("Previous output, {label}"));
                }
                p.button(337, y, 24, ">");
                #[cfg(target_os = "macos")]
                if let Some(tree) = p.access.as_deref_mut() {
                    tree.describe_last(format!("Next output, {label}"));
                }
                p.action(365, y, 55, "Apply", true);
                p.button(424, y, 72, "Refresh");
                continue;
            }
            let n = value(state.sound, i);
            let label = formatted(i, n);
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
            if i == 1 || i == 4 {
                p.rect(LEFT - 4, y, RIGHT - LEFT + 9, 24, p.theme.bg);
                p.label(LEFT + 6, y, RIGHT - LEFT - 8, &label, p.theme.ink);
            } else {
                let (lo, hi) = range(i);
                let x = LEFT + (n - lo) as usize * (RIGHT - LEFT) / (hi - lo) as usize;
                p.rect(LEFT, y + 10, RIGHT - LEFT, 4, p.theme.edge);
                p.rect(LEFT, y + 10, x - LEFT, 4, p.theme.accent);
                p.rect(x - 5, y + 2, 11, 20, p.theme.bg);
                p.rect(x - 5, y + 2, 10, 19, p.theme.label);
                p.rect(x - 4, y + 3, 9, 18, p.theme.highlight);
                p.label(416, y, 77, &label, p.theme.label);
            }
        }
        let active = match &state.output {
            None => "System default",
            Some(id) => self
                .devices
                .iter()
                .find(|d| d.0 == *id)
                .map_or("Unavailable - choose another output", |d| d.1.as_str()),
        };
        if let Some(e) = self.error.as_ref().or(state.error.as_ref()) {
            p.label(15, 64, 478, e, p.theme.highlight);
        } else {
            p.label(
                15,
                64,
                478,
                &format!("Selected output: {active}"),
                p.theme.label,
            );
        }
        p.rect(10, 430, WIDTH - SIDE - 20, 1, p.theme.edge);
        p.label(
            13,
            441,
            295,
            "Tab selects, arrows adjust, Enter applies.",
            p.theme.label,
        );
        p.button(310, 440, 102, "Reset effects");
        p.button(418, 440, 78, "Close");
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
        let attrs = Window::default_attributes()
            .with_title("YarixAmp Settings")
            .with_inner_size(LogicalSize::new(WIDTH as f64, HEIGHT as f64))
            .with_resizable(false);
        self.setup.display = Some(Display::new(el, attrs));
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
            if row == 1 || row == 4 {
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
        if (440..464).contains(&y) {
            if (310..412).contains(&x) {
                self.send(Command::Effects(Sound {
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
                311..=334 => self.adjust(-1),
                337..=360 => self.adjust(1),
                365..=419 => self.apply_output(),
                424..=495 => self.refresh_outputs(),
                _ => {}
            }
        } else {
            match x {
                118..=142 => self.adjust(-1),
                381..=405 => self.adjust(1),
                148..=376 if i == 1 || i == 4 => self.adjust(1),
                148..=376 => {
                    self.setup.dragging = true;
                    self.slide_effect(x);
                }
                _ => {}
            }
        }
    }
    pub fn setup_event(&mut self, event: WindowEvent) {
        let d = self.setup.display.as_mut().unwrap();
        let dpi = d.window.scale_factor();
        let pos = d.cursor.to_logical::<f64>(dpi);
        match event {
            WindowEvent::RedrawRequested => {
                if let Err(e) =
                    self.setup
                        .draw(self.canvas.theme, &self.state, &self.view, self.scale)
                {
                    eprintln!("Settings draw failed: {e}");
                }
                return;
            }
            WindowEvent::CursorMoved { position, .. } => {
                d.cursor = position;
                if self.setup.dragging {
                    self.slide_effect(
                        (position.to_logical::<f64>(dpi).x as usize).saturating_sub(SIDE),
                    );
                }
                return;
            }
            WindowEvent::MouseInput {
                button: MouseButton::Left,
                state: ElementState::Pressed,
                ..
            } => self.setup_click(pos.x as usize, pos.y as usize),
            WindowEvent::MouseInput {
                button: MouseButton::Left,
                state: ElementState::Released,
                ..
            } => self.setup.dragging = false,
            WindowEvent::Focused(false) => {
                self.setup.dragging = false;
                self.setup.mods = Default::default();
            }
            WindowEvent::ModifiersChanged(mods) => {
                self.setup.mods = mods.state();
                return;
            }
            #[cfg(target_os = "macos")]
            WindowEvent::MouseWheel { delta, .. } if self.setup.page == 2 => {
                let dy = match delta {
                    winit::event::MouseScrollDelta::LineDelta(_, y) => y,
                    winit::event::MouseScrollDelta::PixelDelta(p) => p.y as f32,
                };
                self.setup.radio.step(-dy.signum() as isize);
            }
            WindowEvent::CloseRequested => self.setup.close(),
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
                use NamedKey::*;
                let key = event.logical_key.as_ref();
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
                    #[cfg(target_os = "macos")]
                    key if self.setup.page == 2 => self.radio_key(key, event.repeat),
                    Key::Named(key) if self.setup.move_focus(key) => {}
                    Key::Named(Enter | Space) if !event.repeat => {
                        if self.setup.page != 1 {
                            self.apply_option();
                        } else if self.setup.focus == 0 {
                            self.apply_output();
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

#[test]
fn controls_and_preview() {
    let mut s = Sound::default();
    for i in 1..Y.len() {
        for limit in [range(i).0, range(i).1] {
            s = set(s, i, limit);
            assert_eq!(value(s, i), limit);
            assert!(s.valid());
        }
    }
    let state = State {
        sound: Sound {
            speed_percent: 115,
            pitch_semitones: -2,
            reverb_percent: 24,
            room: 4,
            fade_in: 1.2,
            fade_out: 3.,
            crossfade: 5.,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut setup = Setup::default();
    setup.outputs(Ok(vec![("1".into(), "Test output".into())]), &state);
    assert!(setup.selected_id().is_none());
    setup.selected = 1;
    assert_eq!(setup.selected_id().as_deref(), Some("1"));
    setup.outputs(Ok(vec![]), &state);
    assert!(setup.selected_id().is_none());
    let Some(font) = controls::font() else { return };
    let theme = Canvas::preview().theme;
    let mut pixels = vec![0; WIDTH * HEIGHT];
    for (page, name) in [
        "general",
        "audio",
        #[cfg(target_os = "macos")]
        "radio",
        #[cfg(target_os = "macos")]
        "video",
        "display",
        "playback",
        #[cfg(target_os = "macos")]
        "library-options",
        #[cfg(target_os = "macos")]
        "interface",
        #[cfg(target_os = "macos")]
        "bookmarks",
        #[cfg(target_os = "macos")]
        "radio-filters",
    ]
    .iter()
    .enumerate()
    {
        setup.page = page;
        setup.render(
            &mut Paint {
                theme,
                #[cfg(target_os = "macos")]
                access: None,
                font: &font,
                pixels: &mut pixels,
                width: WIDTH,
                dpi: 1.,
            },
            &state,
            &View::default(),
            1,
        );
        assert!(pixels.contains(&theme.accent));
        if let Some(dir) = std::env::var_os("YARIXAMP_SNAPSHOT_DIR") {
            image::RgbImage::from_fn(WIDTH as u32, HEIGHT as u32, |x, y| {
                let [_, r, g, b] = pixels[y as usize * WIDTH + x as usize].to_be_bytes();
                image::Rgb([r, g, b])
            })
            .save(PathBuf::from(dir).join(format!("desktop-{name}.png")))
            .unwrap();
        }
    }
}
