//! Skinned file info for Windows and Linux. Only the worker touches media files.
use super::*;
use crate::controls::Paint;

const WIDTH: usize = 552;
const TOP: usize = 80;
const STEP: usize = 28;
const BUTTONS: usize = TOP + STEP * NAMES.len() + 6;
const HEIGHT: usize = BUTTONS + 36;

#[derive(Default)]
pub struct PanelState {
    pub window: Option<TagWindow>,
    pub busy: bool,
}

pub struct TagWindow {
    pub display: Display,
    font: ab_glyph::FontVec,
    data: Box<Dialog>,
    field: usize,
    caret: usize,
    replace: bool,
    mods: winit::keyboard::ModifiersState,
}

impl TagWindow {
    fn select(&mut self, field: usize) {
        self.field = field;
        self.caret = self.data.values[field].len();
        self.replace = true;
    }

    fn draw(&mut self, theme: controls::Palette, busy: bool) -> Result<(), Box<dyn Error>> {
        let size = self.display.window.inner_size();
        if size.width == 0 || size.height == 0 {
            return Ok(());
        }
        let dpi = self.display.panel_dpi() as f32;
        self.display
            .surface
            .resize(size.width.try_into()?, size.height.try_into()?)?;
        let mut pixels = self.display.surface.buffer_mut()?;
        pixels.fill(theme.face);
        let mut p = Paint {
            theme,
            font: &self.font,
            pixels: &mut pixels,
            width: size.width as usize,
            dpi,
        };
        p.label(
            12,
            7,
            WIDTH - 24,
            &self.data.path.to_string_lossy(),
            theme.label,
        );
        for (i, line) in self.data.details.lines().take(2).enumerate() {
            p.label(12, 28 + i * 20, WIDTH - 24 - 142 * i, line, theme.label);
        }
        if !self.data.cover.is_empty() {
            p.label(
                398,
                48,
                142,
                if self.data.embedded {
                    "Embedded cover"
                } else {
                    "Folder cover"
                },
                theme.label,
            );
        }
        for (i, name) in NAMES.iter().enumerate() {
            let y = TOP + i * STEP;
            let active = self.field == i;
            let (bg, ink) = if active && self.replace {
                (theme.selected, theme.selected_text)
            } else {
                (theme.bg, theme.ink)
            };
            if let Some(batch) = &self.data.batch {
                controls::checkbox(&mut p, 8, y, batch.checked[i]);
                p.label(32, y + 3, 86, name, theme.label);
            } else {
                p.label(12, y + 3, 106, name, theme.label);
            }
            p.rect(120, y, 420, 24, bg);
            let value = &self.data.values[i];
            if active && !self.replace {
                let (head, x) = p.visible_query(&value[..self.caret], 396);
                let shown = &value[self.caret - head.len()..];
                p.label(126, y + 3, 408, shown, ink);
                p.rect(126 + x, y + 3, 1, 17, ink);
            } else {
                p.label(126, y + 3, 408, value, ink);
            }
        }
        if busy {
            p.label(12, BUTTONS, 520, "Verifying tags and audio…", theme.label);
        } else {
            if self.data.id.is_some() {
                p.button(12, BUTTONS, 170, "List only (title / artist)");
            }
            p.button(244, BUTTONS, 120, "Cancel");
            if self.data.edit.is_some() || self.data.batch.is_some() {
                p.action(376, BUTTONS, 164, "Write tags", true);
            }
        }
        pixels.present()?;
        Ok(())
    }
}

impl App {
    pub fn tag_update(&mut self, el: &ActiveEventLoop, update: Update) {
        self.tags.busy = false;
        match update {
            Update::BatchDone(report) => {
                self.tags.window = None;
                self.batch_done(report);
            }
            Update::Open(data) => {
                let Some(font) = controls::font() else {
                    return profile::warn("No supported system font found.");
                };
                let attrs = Window::default_attributes()
                    .with_title("YarixAmp — File info / Tags")
                    .with_resizable(false)
                    .with_window_level(self.level());
                let display = self.panel(el, attrs, (WIDTH, HEIGHT), "tags");
                let mut panel = TagWindow {
                    display,
                    font,
                    data,
                    field: 0,
                    caret: 0,
                    replace: true,
                    mods: Default::default(),
                };
                panel.select(0);
                self.tags.window = Some(panel);
            }
            Update::Failed(edit, reason) => {
                if let Some(w) = &mut self.tags.window {
                    w.data.edit = Some(*edit);
                    w.display.window.request_redraw();
                }
                profile::warn(reason);
            }
            Update::Saved(path, title, artist) => {
                self.tags.window = None;
                if labels(
                    &mut self.view.editor.list.rows,
                    &path,
                    None,
                    &title,
                    &artist,
                ) {
                    self.changed(false);
                }
                self.refresh_tags(path);
            }
        }
    }

    fn save_tags(&mut self, disk: bool) {
        let Some(w) = &mut self.tags.window else {
            return;
        };
        let d = &mut w.data;
        if d.batch.is_some() {
            if disk && let Some(work) = d.confirmed_batch() {
                self.tags.busy = true;
                w.display.window.request_redraw();
                self.info_work(work);
            }
            return;
        }
        let title = d.values[0].clone();
        let artist = d.values[1].clone();
        if !disk {
            if d.id.is_some()
                && labels(
                    &mut self.view.editor.list.rows,
                    &d.path,
                    d.id,
                    &title,
                    &artist,
                )
            {
                self.changed(false);
            }
            self.tags.window = None;
            return;
        }
        if d.edit.is_none()
            || rfd::MessageDialog::new()
                .set_parent(w.display.window.as_ref())
                .set_title("Write audio tags?")
                .set_description(format!("Save the edited tags to {}?", d.path.display()))
                .set_buttons(rfd::MessageButtons::YesNo)
                .show()
                != rfd::MessageDialogResult::Yes
        {
            return;
        }
        let mut edit = d.edit.take().unwrap();
        edit.values = d.values.clone();
        self.tags.busy = true;
        w.display.window.request_redraw();
        self.info_work(move || match edit.save(|tmp| verify(&edit.path, tmp)) {
            Ok(()) => Update::Saved(edit.path, title, artist),
            Err(e) => Update::Failed(Box::new(edit), e.to_string()),
        });
    }

    pub fn tag_event(&mut self, event: WindowEvent) {
        let Some(w) = &mut self.tags.window else {
            return;
        };
        match event {
            WindowEvent::RedrawRequested => {
                if let Err(e) = w.draw(self.canvas.theme, self.tags.busy) {
                    eprintln!("File info: {e}");
                }
                return;
            }
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => {}
            _ if self.tags.busy => return,
            WindowEvent::CloseRequested => {
                self.tags.window = None;
                return;
            }
            WindowEvent::ModifiersChanged(m) => {
                w.mods = m.state();
                return;
            }
            WindowEvent::CursorMoved { position, .. } => {
                w.display.cursor = position;
                return;
            }
            WindowEvent::MouseInput {
                button: MouseButton::Left,
                state: ElementState::Pressed,
                ..
            } => {
                let pos = w.display.cursor.to_logical::<f64>(w.display.panel_dpi());
                let y = pos.y as usize;
                if (TOP..TOP + NAMES.len() * STEP).contains(&y) {
                    w.select((y - TOP) / STEP);
                    if pos.x < 120.
                        && let Some(batch) = &mut w.data.batch
                    {
                        batch.checked[w.field] ^= true;
                    }
                } else if (BUTTONS..BUTTONS + 24).contains(&y) {
                    match pos.x as usize {
                        12..182 if w.data.id.is_some() => return self.save_tags(false),
                        244..364 => {
                            self.tags.window = None;
                            return;
                        }
                        376..540 => return self.save_tags(true),
                        _ => return,
                    }
                }
            }
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
                use NamedKey::*;
                let key = event.logical_key.as_ref();
                let ctrl = w.mods.control_key();
                match key {
                    Key::Named(Escape) => {
                        self.tags.window = None;
                        return;
                    }
                    Key::Named(Enter) if !event.repeat => return self.save_tags(true),
                    Key::Named(Tab | ArrowUp | ArrowDown) => {
                        let back = key == Key::Named(ArrowUp)
                            || (key == Key::Named(Tab) && w.mods.shift_key());
                        let n = NAMES.len();
                        w.select((w.field + if back { n - 1 } else { 1 }) % n);
                    }
                    Key::Character("a" | "A") if ctrl => w.select(w.field),
                    Key::Named(Space) if ctrl && w.data.batch.is_some() && !event.repeat => {
                        if let Some(batch) = &mut w.data.batch {
                            batch.checked[w.field] ^= true;
                        }
                    }
                    _ if w.data.batch.is_none()
                        && w.data.edit.is_none()
                        && (w.field > 1 || w.data.id.is_none()) =>
                    {
                        return;
                    }
                    _ => {
                        if edit_text(
                            &mut w.data.values[w.field],
                            &mut w.caret,
                            &mut w.replace,
                            key,
                            ctrl,
                        ) && let Some(batch) = &mut w.data.batch
                        {
                            batch.checked[w.field] = true;
                        }
                    }
                }
            }
            _ => return,
        }
        w.display.window.request_redraw();
    }
}

fn edit_text(
    text: &mut String,
    caret: &mut usize,
    replace: &mut bool,
    key: Key<&str>,
    ctrl: bool,
) -> bool {
    use NamedKey::*;
    let left = text[..*caret]
        .char_indices()
        .next_back()
        .map_or(0, |(i, _)| i);
    let right = *caret + text[*caret..].chars().next().map_or(0, char::len_utf8);
    let n = text.len();
    let typing = matches!(key, Key::Named(Space) | Key::Character(_));
    match key {
        Key::Named(Home) => *caret = 0,
        Key::Named(End) => *caret = text.len(),
        Key::Named(ArrowLeft) => *caret = if *replace { 0 } else { left },
        Key::Named(ArrowRight) => *caret = right,
        Key::Named(Backspace | Delete) if *replace => {
            text.clear();
            *caret = 0
        }
        Key::Named(Backspace) => {
            text.drain(left..*caret);
            *caret = left
        }
        Key::Named(Delete) => {
            text.drain(*caret..right);
        }
        Key::Named(Space) | Key::Character(_) if !ctrl => {
            let s = if let Key::Character(s) = key { s } else { " " };
            if s.contains(char::is_control)
                || s.len() + if *replace { 0 } else { text.len() } > 65536
            {
                return false;
            }
            if *replace {
                text.clear();
                *caret = 0;
            }
            text.insert_str(*caret, s);
            *caret += s.len();
        }
        _ => return false,
    }
    *replace = false;
    typing || n != text.len()
}

#[test]
fn unicode_field_editing() {
    let mut s = "Title".to_owned();
    let mut pos = s.len();
    let mut replace = true;
    for k in [
        Key::Character("Кино"),
        Key::Named(NamedKey::ArrowLeft),
        Key::Named(NamedKey::Backspace),
        Key::Character("т"),
    ] {
        edit_text(&mut s, &mut pos, &mut replace, k, false);
    }
    assert_eq!(s, "Кито");
}
