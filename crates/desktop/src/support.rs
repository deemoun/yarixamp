//! Shared skinned About and one-time support windows.
use super::*;
use crate::controls::Paint;
use ab_glyph::{Font, ScaleFont};
use std::{fs::File, path::Path};

pub const URL: &str = "https://yarygintech.com/support-work/";
const REPO: &str = env!("CARGO_PKG_REPOSITORY");
const W: usize = 550;
const H: usize = 250;
const BUTTONS: [[usize; 4]; 3] = [[20, 190, 246, 40], [284, 190, 246, 40], [522, 0, 28, 28]];

pub fn first_offer(dir: &Path) -> bool {
    // Keep the previous marker so upgrades never repeat the invitation.
    File::create_new(dir.join("support-prompt-answered")).is_ok()
}

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Invite,
    Updates,
    About,
}

impl Kind {
    fn lines(self) -> [&'static str; 4] {
        match self {
            Self::Updates => [
                "Check for updates?",
                "Check GitHub now and once a week.",
                "Only new releases will trigger a notice.",
                "Change this in General settings.",
            ],
            Self::Invite => [
                "Support YarixAmp",
                "Enjoying the music? A donation helps me",
                "keep YarixAmp free and open source.",
                "Dmitry Yarygin  ·  yarygintech.com",
            ],
            Self::About => [
                concat!("YarixAmp ", env!("CARGO_PKG_VERSION")),
                concat!("© 2026 ", env!("CARGO_PKG_AUTHORS")),
                "Based on MacAmp by AlexReL",
                REPO,
            ],
        }
    }
    fn buttons(self) -> [&'static str; 3] {
        if self == Self::Updates {
            return ["Keep offline", "Check weekly", "Close"];
        }
        [
            if self == Self::Invite {
                "Don't ask again"
            } else {
                "GitHub"
            },
            "Support YarixAmp",
            "Close",
        ]
    }
    fn url(self, button: usize) -> Option<&'static str> {
        match (self, button) {
            (Self::About, 0) => Some(REPO),
            (Self::Invite | Self::About, 1) => Some(URL),
            _ => None,
        }
    }
}

pub struct Dialog {
    pub display: Display,
    kind: Kind,
    font: ab_glyph::FontVec,
    icon: image::RgbaImage,
    hover: Option<usize>,
    pressed: Option<usize>,
    focus: Option<usize>,
}

impl App {
    pub fn show_dialog(&mut self, el: &ActiveEventLoop, kind: Kind) {
        if let Some(d) = &self.dialog
            && d.kind == kind
        {
            d.display.window.set_minimized(false);
            return d.display.window.focus_window();
        }
        let Some(font) = controls::font() else {
            return profile::warn("No supported system font found.");
        };
        let icon = image::load_from_memory(include_bytes!(
            "../../../assets/macos/AppIcon.appiconset/icon_256x256@1x.png"
        ))
        .expect("bundled app icon")
        .into_rgba8();
        let attrs = Window::default_attributes()
            .with_title(match kind {
                Kind::About => "About YarixAmp",
                Kind::Invite => "Support YarixAmp",
                Kind::Updates => "YarixAmp Updates",
            })
            .with_window_level(self.level())
            .with_decorations(false)
            .with_resizable(false);
        self.dialog = Some(Dialog {
            display: self.panel(
                el,
                attrs,
                (W, H),
                match kind {
                    Kind::About => "about",
                    Kind::Invite => "support",
                    Kind::Updates => "updates",
                },
            ),
            kind,
            font,
            icon,
            hover: None,
            pressed: None,
            focus: None,
        });
    }

    pub fn dialog_button(&mut self, button: usize) {
        let Some(kind) = self.dialog.as_ref().map(|d| d.kind) else {
            return;
        };
        if kind != Kind::About || button == 2 {
            self.dialog = None;
        }
        if kind == Kind::Updates {
            self.set_updates(if button == 1 {
                updates::Frequency::Weekly
            } else {
                updates::Frequency::Off
            });
        }
        if let Some(url) = kind.url(button) {
            open_browser(url);
        }
    }

    #[cfg(target_os = "macos")]
    pub fn verify_dialogs(&mut self, el: &ActiveEventLoop) {
        for kind in [Kind::Updates, Kind::Invite, Kind::About] {
            if kind == Kind::About {
                let main = self.displays[Panel::Main as usize].as_mut().unwrap();
                let size = main.window.inner_size();
                main.cursor = PhysicalPosition::new(
                    size.width as f64 * 259. / 275.,
                    size.height as f64 * 98. / 116.,
                );
                self.press(Panel::Main, el);
                assert!(self.dialog.as_ref().is_some_and(|d| d.kind == Kind::About));
            } else {
                self.show_dialog(el, kind);
            }
            let dialog = &self.dialog.as_ref().unwrap().display;
            let width = |window: &Window| {
                window
                    .inner_size()
                    .to_logical::<u32>(window.scale_factor())
                    .width
            };
            assert_eq!(width(&dialog.window), width(self.win(Panel::Main)));
            if kind == Kind::About {
                let previous = self.scale;
                for scale in [1., 1.25, 1.5, 1.75, previous] {
                    self.set_zoom(scale);
                    assert_eq!(
                        width(&self.dialog.as_ref().unwrap().display.window),
                        width(self.win(Panel::Main))
                    );
                    self.dialog_event(WindowEvent::RedrawRequested);
                }
            }
            self.dialog_event(WindowEvent::RedrawRequested);
            self.dialog.as_ref().unwrap().display.verify_access();
            self.dialog_key(Key::Named(NamedKey::Tab));
            assert_eq!(self.dialog.as_ref().unwrap().focus, Some(0));
            self.dialog_key(Key::Named(if kind == Kind::Invite {
                NamedKey::Enter
            } else {
                NamedKey::Escape
            }));
            assert!(self.dialog.is_none());
            if kind == Kind::Updates {
                assert!(self.setup.updates.frequency == Some(updates::Frequency::Off));
            }
        }
    }

    fn dialog_key(&mut self, key: Key) {
        let Some(d) = &mut self.dialog else { return };
        match key {
            Key::Named(NamedKey::Escape) => self.dialog_button(2),
            Key::Named(NamedKey::Tab | NamedKey::ArrowLeft | NamedKey::ArrowRight) => {
                d.focus = Some(if d.focus == Some(0) { 1 } else { 0 });
                d.display.window.request_redraw();
            }
            Key::Named(NamedKey::Enter | NamedKey::Space) => {
                let button = d.focus.unwrap_or(2);
                self.dialog_button(button);
            }
            _ => {}
        }
    }

    pub fn dialog_event(&mut self, event: WindowEvent) {
        let Some(d) = &mut self.dialog else { return };
        let win = &d.display.window;
        match event {
            WindowEvent::CloseRequested => return self.dialog_button(2),
            WindowEvent::KeyboardInput { event, .. }
                if event.state == ElementState::Pressed && !event.repeat =>
            {
                return self.dialog_key(event.logical_key);
            }
            WindowEvent::CursorMoved { position, .. } => {
                let pt = position.to_logical::<f64>(d.display.panel_dpi());
                let hit = BUTTONS.iter().position(|&[x, y, w, h]| {
                    (x as f64..(x + w) as f64).contains(&pt.x)
                        && (y as f64..(y + h) as f64).contains(&pt.y)
                });
                d.display.cursor = position;
                if hit == d.hover {
                    return;
                }
                d.hover = hit;
            }
            WindowEvent::CursorLeft { .. } => d.hover = None,
            WindowEvent::Focused(false) => {
                d.pressed = None;
                d.focus = None;
            }
            WindowEvent::MouseInput {
                button: MouseButton::Left,
                state: ElementState::Pressed,
                ..
            } => {
                d.pressed = d.hover;
                d.focus = None;
                if d.pressed.is_none() && d.display.cursor.y < 28. * d.display.panel_dpi() {
                    let _ = win.drag_window();
                }
            }
            WindowEvent::MouseInput {
                button: MouseButton::Left,
                state: ElementState::Released,
                ..
            } => {
                if let Some(i) = d.pressed.take()
                    && d.hover == Some(i)
                {
                    self.dialog_button(i);
                    if let Some(d) = &self.dialog {
                        d.display.window.request_redraw();
                    }
                    return;
                }
            }
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => {}
            WindowEvent::RedrawRequested => {
                if let Err(err) = d.draw(&mut self.canvas) {
                    self.dialog = None;
                    profile::warn(format!("Could not draw YarixAmp dialog: {err}"));
                }
                return;
            }
            _ => return,
        }
        win.request_redraw();
    }
}

impl Dialog {
    fn draw(&mut self, canvas: &mut Canvas) -> Result<(), Box<dyn Error>> {
        let size = self.display.window.inner_size();
        if size.width == 0 || size.height == 0 {
            return Ok(());
        }
        let dpi = self.display.panel_dpi() as f32;
        self.display
            .surface
            .resize(size.width.try_into()?, size.height.try_into()?)?;
        let mut pixels = self.display.surface.buffer_mut()?;
        #[cfg(target_os = "macos")]
        let mut tree = accessibility::Tree::new(W, H);
        let mut p = Paint {
            theme: canvas.theme,
            font: &self.font,
            pixels: &mut pixels,
            width: size.width as usize,
            dpi,
            #[cfg(target_os = "macos")]
            access: Some(&mut tree),
        };
        let down = self.pressed.filter(|i| self.hover == Some(*i));
        self.kind
            .paint(canvas, &mut p, &self.icon, self.hover, down, self.focus);
        pixels.present()?;
        #[cfg(target_os = "macos")]
        self.display.accessible(tree);
        Ok(())
    }
}

impl Kind {
    fn paint(
        self,
        canvas: &mut Canvas,
        p: &mut Paint,
        icon: &image::RgbaImage,
        hover: Option<usize>,
        down: Option<usize>,
        focus: Option<usize>,
    ) {
        let controls::Palette {
            bg,
            ink,
            accent,
            face,
            edge,
            highlight,
            ..
        } = p.theme;
        p.rect(0, 0, W, H, edge);
        p.rect(2, 2, W - 4, H - 4, face);
        let height = p.px(28).min(p.pixels.len() / p.width);
        let (title, stride) = canvas.dialog_title(down == Some(2));
        windows::scale_pixels(title, stride, &mut p.pixels[..height * p.width], p.width);
        p.rect(13, 35, W - 26, 141, edge);
        p.rect(15, 37, W - 30, 137, bg);
        p.rect(15, 173, 85, 2, accent);
        p.rect(W - 100, 173, 85, 2, highlight);
        let n = p.px(126);
        for y in 0..n {
            for x in 0..n {
                let [r, g, b, a] = icon
                    .get_pixel(
                        (x * icon.width() as usize / n) as u32,
                        (y * icon.height() as usize / n) as u32,
                    )
                    .0;
                if a != 0
                    && let Some(dst) = p.pixels.get_mut((p.px(42) + y) * p.width + p.px(14) + x)
                {
                    *dst = u32::from_be_bytes([0, r, g, b]);
                }
            }
        }
        #[cfg(not(target_os = "macos"))]
        if self == Self::About {
            p.sized_label(
                14.,
                147,
                157,
                380,
                "© FFmpeg developers · LGPL 2.1+ · See notices",
                ink,
            );
        }
        let lines = self.lines();
        for (i, (size, y)) in [(27., 44), (20., 80), (20., 105), (18., 136)]
            .into_iter()
            .enumerate()
        {
            p.sized_label(
                size,
                147,
                y,
                380,
                lines[i],
                if i == 0 { accent } else { ink },
            );
        }
        #[cfg(target_os = "macos")]
        if let Some(t) = p.access.as_deref_mut() {
            t.add(&lines.join(". "), "", [15, 37, W - 30, 137]);
        }
        for (i, [x, y, w, h]) in BUTTONS.into_iter().enumerate() {
            let label = self.buttons()[i];
            #[cfg(target_os = "macos")]
            if let Some(t) = p.access.as_deref_mut() {
                t.add(
                    label,
                    ["dialog-left", "dialog-right", "dialog-close"][i],
                    [x, y, w, h],
                );
            }
            if i == 2 {
                continue;
            }
            let shift = usize::from(down == Some(i)) * 2;
            let x = x + shift;
            let y = y + shift;
            let fill = if i == 1 { accent } else { p.theme.button };
            let text = p.theme.button_text(i == 1);
            if focus == Some(i) {
                p.rect(x - 4, y - 4, w + 8, h + 8, highlight);
            }
            p.rect(x, y, w, h, bg);
            p.rect(
                x + 2,
                y + 2,
                w - 4,
                h - 5,
                if hover == Some(i) { highlight } else { edge },
            );
            p.rect(x + 4, y + 4, w - 6, h - 7, fill);
            let font = p.font.as_scaled(20. * p.dpi);
            let width = label
                .chars()
                .map(|c| font.h_advance(font.glyph_id(c)))
                .sum::<f32>()
                / p.dpi;
            p.sized_label(
                20.,
                x + w.saturating_sub(width.round() as usize) / 2,
                y + 6,
                w - 10,
                label,
                text,
            );
        }
    }
}
#[test]
fn invitation_is_once_per_writable_profile() {
    for _ in 0..2 {
        let profile = tempfile::tempdir().unwrap();
        let dir = profile.path();
        assert!(first_offer(dir));
        assert!(!first_offer(dir));
        assert!(!first_offer(&dir.join("missing")));
    }
}

#[test]
fn about_matches_release_version() {
    let version = std::env::var("YARIXAMP_EXPECTED_VERSION")
        .unwrap_or_else(|_| env!("CARGO_PKG_VERSION").to_owned());
    assert_eq!(Kind::About.lines()[0], format!("YarixAmp {version}"));
}

#[test]
fn support_and_about_actions_and_layout() {
    assert_eq!(Kind::Invite.buttons()[0], "Don't ask again");
    assert_eq!(Kind::Invite.url(0), None);
    assert_eq!(
        Kind::About.url(0),
        Some("https://github.com/deemoun/yarixamp")
    );
    let Some(font) = controls::font() else { return };
    let icon = image::load_from_memory(include_bytes!(
        "../../../assets/macos/AppIcon.appiconset/icon_256x256@1x.png"
    ))
    .unwrap()
    .into_rgba8();
    let mut canvas = Canvas::preview();
    for (kind, name) in [
        (Kind::Updates, "updates"),
        (Kind::Invite, "support"),
        (Kind::About, "about"),
    ] {
        assert_eq!(
            kind.url(1),
            (kind != Kind::Updates).then_some("https://yarygintech.com/support-work/")
        );
        assert_eq!(kind.url(2), None);
        controls::panel_preview(name, canvas.theme, &font, W, H, |p| {
            kind.paint(&mut canvas, p, &icon, None, None, None);
            assert_ne!(
                p.pixels[p.px(210) * p.width + p.px(40)],
                p.pixels[p.px(210) * p.width + p.px(300)]
            );
            for [x, y, w, h] in &BUTTONS[..2] {
                let fill = p.pixels[p.px(y + 10) * p.width + p.px(x + 10)];
                assert!(
                    (p.px(y + 8)..p.px(y + h - 8)).any(|row| p.pixels
                        [row * p.width + p.px(x + 10)..row * p.width + p.px(x + w - 10)]
                        .iter()
                        .any(|&c| c != fill)),
                    "{name} missing button label at DPI {}",
                    p.dpi
                );
            }
        });
    }
}
