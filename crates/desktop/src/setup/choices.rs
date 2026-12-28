use super::*;
use updates::Frequency;

fn position(page: usize, row: usize) -> (usize, usize) {
    match page {
        1 => (if row == 0 { 80 } else { 118 }, Y[row]),
        2 => (14, 65),
        pages::DISPLAY => (210, 70 + row * pages::DISPLAY_STEP),
        _ => (210, 70 + row * pages::STEP),
    }
}
const WIDTH: usize = 280;
const ROW: usize = 24;
const VISIBLE: usize = 8;

fn menu_top(y: usize, count: usize) -> usize {
    let height = ROW * if count > VISIBLE { VISIBLE + 1 } else { count };
    if y + ROW + height >= HEIGHT {
        y - height
    } else {
        y + ROW
    }
}

enum Choice {
    Skin(Option<PathBuf>),
    File,
    Classic,
    Modern,
    Updates(Frequency),
    Check,
    Value(usize),
}

pub(super) struct Dropdown {
    left: usize,
    top: usize,
    items: Vec<(String, Choice)>,
    selected: usize,
}

pub(super) fn field(p: &mut Paint, page: usize, row: usize, _name: &str, value: &str) {
    let (left, y) = position(page, row);
    let t = p.theme;
    p.rect(left, y, WIDTH, ROW, t.edge);
    p.rect(left + 2, y + 2, WIDTH - 4, ROW - 4, t.bg);
    p.label(left + 7, y + 1, WIDTH - 36, value, t.ink);
    p.rect(left + WIDTH - 24, y + 2, 22, 20, t.button);
    for i in 0..5 {
        p.rect(
            left + WIDTH - 17 + i,
            y + 10 + i,
            9 - 2 * i,
            1,
            t.button_text(false),
        );
    }
    #[cfg(target_os = "macos")]
    if let Some(tree) = p.access.as_deref_mut() {
        tree.click(&format!("{_name}, {value}, choose"), [left, y, WIDTH, ROW]);
    }
}

impl Dropdown {
    pub(super) fn hover(&mut self, x: usize, y: usize, win: &Window) {
        if let Some(i) = self.hit(x, y)
            && self.selected != i
        {
            self.selected = i;
            win.request_redraw();
        }
    }
    fn hit(&self, x: usize, y: usize) -> Option<usize> {
        let row = y.checked_sub(self.top)? / ROW;
        let i = self.start() + row;
        ((SIDE + self.left..SIDE + self.left + WIDTH).contains(&x)
            && row < VISIBLE
            && i < self.items.len())
        .then_some(i)
    }

    fn start(&self) -> usize {
        (self.selected / VISIBLE) * VISIBLE
    }
    pub(super) fn step(&mut self, by: isize) {
        self.selected = self
            .selected
            .saturating_add_signed(by)
            .min(self.items.len() - 1);
    }
    pub(super) fn paint(&self, p: &mut Paint) {
        let t = p.theme;
        let left = self.left;
        let start = self.start();
        let count = (self.items.len() - start).min(VISIBLE);
        #[cfg(target_os = "macos")]
        if let Some(tree) = p.access.as_deref_mut() {
            *tree = crate::accessibility::Tree::new(super::WIDTH, HEIGHT);
            tree.settings = true;
            tree.offset = SIDE;
        }
        p.rect(left - 1, self.top - 1, WIDTH + 2, count * ROW + 2, t.edge);
        for (i, (name, _)) in self.items.iter().enumerate().skip(start).take(count) {
            let y = self.top + (i - start) * ROW;
            let selected = i == self.selected;
            p.rect(
                left,
                y,
                WIDTH,
                ROW,
                if selected { t.selected } else { t.bg },
            );
            p.label(
                left + 7,
                y + 1,
                WIDTH - 12,
                name,
                if selected { t.selected_text } else { t.ink },
            );
            #[cfg(target_os = "macos")]
            if let Some(tree) = p.access.as_deref_mut() {
                tree.click(name, [left, y, WIDTH, ROW]);
            }
        }
        if self.items.len() > VISIBLE {
            let y = self.top + count * ROW;
            p.button(left, y, WIDTH / 2, "Previous");
            p.button(left + WIDTH / 2, y, WIDTH / 2, "Next");
        }
    }
}

impl Setup {
    pub(super) fn preset(
        &self,
        row: usize,
        state: &State,
        view: &View,
        scale: f64,
    ) -> Option<(&'static [&'static str], usize)> {
        Some(match (self.page, row) {
            (0, 4) => (
                &["1x", "1.25x", "1.5x", "1.75x", "2x", "2.5x", "3x", "4x"],
                SCALES.iter().position(|&value| value == scale)?,
            ),
            (0, 5) => (
                &["90%", "100%", "110%", "125%", "150%"],
                INTERFACE_SCALES
                    .iter()
                    .position(|&v| v == view.display.interface_scale)?,
            ),
            (pages::DISPLAY, pages::LIST_FONT) => {
                (&controls::LIST_FONTS, view.display.playlist_font)
            }
            (pages::DISPLAY, pages::LIST_SIZE) => (
                &[
                    "11 px", "12 px", "13 px", "14 px", "15 px", "16 px", "17 px", "18 px",
                ],
                view.display.playlist_size - 11,
            ),
            (1, MODE) => (&OUTPUT_MODES, value(state.sound, MODE) as usize),
            (1, 2) => (&VISUALS, value(state.sound, 2) as usize),
            (1, 5) => (&ROOMS, value(state.sound, 5) as usize),
            #[cfg(target_os = "macos")]
            (6, 0) => (&["Play", "Enqueue"], self.library.enqueue as usize),
            #[cfg(target_os = "macos")]
            (6, 5) => (&["About", "Library"], self.library.bolt_library as usize),
            #[cfg(target_os = "macos")]
            (6, 7) => (
                &["Adjacent", "Selected", "Proportional"],
                self.library.resize as usize,
            ),
            (pages::DISPLAY, pages::LIB_FONT) => (&controls::LIST_FONTS, self.library.text.font),
            (pages::DISPLAY, pages::LIB_SIZE) => (
                &[
                    "13 px", "14 px", "15 px", "16 px", "17 px", "18 px", "19 px", "20 px",
                ],
                self.library.text.size - 13,
            ),
            (pages::DISPLAY, pages::TITLE_FONT) => (
                &["System", "Bold", "Monospace", "Serif", "Skin bitmap"],
                view.display.title_face(),
            ),
            (pages::DISPLAY, pages::TITLE_SIZE) if view.display.font != 5 => (
                &["8 px", "9 px", "10 px", "11 px", "12 px", "13 px", "14 px"],
                view.display.font_size as usize - 8,
            ),
            _ => return None,
        })
    }
}

impl App {
    fn select_option(&mut self, index: usize) {
        let row = self.setup.focus;
        match (self.setup.page, row) {
            (0, 4) => self.set_zoom(SCALES[index]),
            (0, 5) => {
                self.view.display.interface_scale = INTERFACE_SCALES[index];
                self.scale_panels();
            }
            (pages::DISPLAY, pages::LIST_FONT) => {
                self.view.display.playlist_font = index;
                self.redraw();
            }
            (pages::DISPLAY, pages::LIST_SIZE) => {
                self.view.display.playlist_size = 11 + index;
                self.view.scroll.limit(self.view.max_scroll());
                self.redraw();
            }
            (pages::DISPLAY, pages::LIB_FONT | pages::LIB_SIZE) => {
                if row == pages::LIB_FONT {
                    self.setup.library.text.font = index;
                } else {
                    self.setup.library.text.size = 13 + index;
                }
                self.library.apply_text(&self.setup.library);
            }
            (pages::DISPLAY, pages::TITLE_FONT | pages::TITLE_SIZE) => {
                if row == pages::TITLE_FONT {
                    self.view.display.font = profile::DisplayOptions::TITLE_IDS[index];
                } else {
                    self.view.display.font_size = 8 + index as u8;
                }
                self.redraw();
            }
            (1, 0) => self.setup.selected = index,
            (1, MODE | 2 | 5) => {
                self.send(Command::Effects(set(self.state.sound, row, index as i32)))
            }
            (2, _) => self.set_provider(index),
            #[cfg(any(windows, target_os = "linux"))]
            (pages::PLUGINS, _) => self.plugin_choice(row, index),
            #[cfg(target_os = "macos")]
            _ => self.advanced_choice(row, index),
            #[cfg(not(target_os = "macos"))]
            _ => unreachable!(),
        }
    }

    pub(super) fn open_dropdown(&mut self, row: usize) {
        let mut items = Vec::new();
        let mut selected = 0;
        let page = self.setup.page;
        #[cfg(any(windows, target_os = "linux"))]
        if page == pages::PLUGINS {
            let (options, selected) = self.setup.manager.options(row);
            #[cfg(feature = "wasm-plugins")]
            let options = if row == 0 {
                let Some(profile) = &self.profile else {
                    return profile::warn("A writable profile is required.");
                };
                wasm::actions(&profile.dir)
                    .iter()
                    .map(|s| s.to_string())
                    .collect()
            } else {
                options
            };
            if options.is_empty() {
                return;
            }
            let (left, y) = position(page, row);
            self.setup.dropdown = Some(Dropdown {
                left,
                top: menu_top(y, options.len()),
                items: options
                    .into_iter()
                    .enumerate()
                    .map(|(i, s)| (s, Choice::Value(i)))
                    .collect(),
                selected,
            });
            return;
        }
        if let Some((labels, current)) = self.setup.preset(row, &self.state, &self.view, self.scale)
        {
            selected = current;
            items.extend(
                labels
                    .iter()
                    .enumerate()
                    .map(|(i, s)| (s.to_string(), Choice::Value(i))),
            );
        } else if page == 1 && row == 0 {
            if self.setup.loading {
                return;
            }
            selected = self.setup.selected;
            items.push(("System default".into(), Choice::Value(0)));
            for (i, (id, name)) in self.setup.devices.iter().enumerate() {
                items.push((
                    if name.is_empty() { id } else { name }.clone(),
                    Choice::Value(i + 1),
                ));
            }
        } else if page == 2 {
            if self.setup.radio.busy {
                return;
            }
            selected = self.setup.radio.provider;
            items.extend(
                radio::SOURCES
                    .iter()
                    .enumerate()
                    .map(|(i, (_, name))| (name.to_string(), Choice::Value(i))),
            );
        } else if row == 6 {
            let skins = match self
                .profile
                .as_ref()
                .map(|p| museum::installed(&p.dir.join("Skins")))
            {
                Some(Ok(entries)) => entries,
                result => {
                    if let Some(Err(err)) = result {
                        profile::warn(err);
                    }
                    items.push(("Afterglow".into(), Choice::Skin(None)));
                    vec![]
                }
            };
            let active = self.canvas.selection();
            let mut found = false;
            for skin in skins {
                if skin.path.as_deref() == active {
                    selected = items.len();
                    found = true;
                }
                items.push((skin.name, Choice::Skin(skin.path)));
            }
            if !found && let Some(path) = active {
                selected = items.len();
                items.push((museum::skin_name(path), Choice::Skin(Some(path.into()))));
            }
            items.push(("Open skin file...".into(), Choice::File));
            if self
                .profile
                .as_ref()
                .is_some_and(|p| !p.dir.join(museum::FILE).is_file())
            {
                items.push(("Get Classic online...".into(), Choice::Classic));
            }
            if self
                .profile
                .as_ref()
                .is_some_and(|p| !p.dir.join(museum::MODERN_FILE).is_file())
            {
                items.push(("Get Winamp Modern online...".into(), Choice::Modern));
            }
        } else {
            for freq in [
                Frequency::Off,
                Frequency::Daily,
                Frequency::Weekly,
                Frequency::Monthly,
            ] {
                if self.setup.updates.frequency == Some(freq) {
                    selected = items.len();
                }
                items.push((freq.label().into(), Choice::Updates(freq)));
            }
            items.push(("Check GitHub now...".into(), Choice::Check));
        }
        let (left, y) = position(page, row);
        self.setup.dropdown = Some(Dropdown {
            left,
            top: menu_top(y, items.len()),
            items,
            selected,
        });
    }
    fn choose(&mut self) {
        let Some(mut menu) = self.setup.dropdown.take() else {
            return;
        };
        match menu.items.swap_remove(menu.selected).1 {
            Choice::Skin(path) => self.change_skin(path.as_deref()),
            Choice::File => self.pick_skin(),
            Choice::Classic => self.classic(true),
            Choice::Modern => self.modern(),
            Choice::Updates(frequency) => self.set_updates(frequency),
            Choice::Check => self.check_updates(),
            Choice::Value(i) => self.select_option(i),
        }
    }
    pub(super) fn dropdown_click(&mut self, x: usize, y: usize) {
        let Some(menu) = &mut self.setup.dropdown else {
            return;
        };
        if let Some(i) = menu.hit(x, y) {
            menu.selected = i;
            return self.choose();
        }
        let left = menu.left;
        if (SIDE + left..SIDE + left + WIDTH).contains(&x) && y >= menu.top {
            let row = (y - menu.top) / ROW;
            let count = (menu.items.len() - menu.start()).min(VISIBLE);
            if row == count && menu.items.len() > VISIBLE {
                let next = x >= SIDE + left + WIDTH / 2;
                menu.step(if next {
                    VISIBLE as isize
                } else {
                    -(VISIBLE as isize)
                });
                return;
            }
        }
        self.setup.dropdown = None;
    }
    pub(super) fn dropdown_key(&mut self, key: Key<&str>, repeat: bool) {
        let Some(menu) = &mut self.setup.dropdown else {
            return;
        };
        use NamedKey::*;
        match key {
            Key::Named(ArrowUp) => menu.step(-1),
            Key::Named(ArrowDown) => menu.step(1),
            Key::Named(PageUp) => menu.step(-(VISIBLE as isize)),
            Key::Named(PageDown) => menu.step(VISIBLE as isize),
            Key::Named(Home) => menu.selected = 0,
            Key::Named(End) => menu.selected = menu.items.len() - 1,
            Key::Named(Enter | Space) if !repeat => self.choose(),
            Key::Named(Escape | Tab) => self.setup.dropdown = None,
            _ => {}
        }
    }
}

#[cfg(target_os = "macos")]
impl App {
    pub(crate) fn verify_dropdowns(&mut self) {
        assert!(self.smoke);
        let window = self.setup.display.as_ref().unwrap().window.clone();
        assert!(window.is_resizable());
        let original = window.inner_size();
        let _ = window.request_inner_size(LogicalSize::new(920., HEIGHT as f64 + 60.));
        let fit = windows::PanelFit::new(window.inner_size(), super::WIDTH, HEIGHT);
        assert!(fit.dpi > window.scale_factor() as f32);
        self.select_page(0);
        self.setup_event(WindowEvent::RedrawRequested);
        self.setup.display.as_ref().unwrap().verify_access();
        let _ = window.request_inner_size(original);
        for (page, row) in [
            (0, 4),
            (0, 5),
            (0, 6),
            (0, 8),
            (1, 0),
            (1, MODE),
            (1, 2),
            (1, 5),
            (6, 0),
            (6, 5),
            (6, 7),
            (pages::DISPLAY, pages::LIB_FONT),
            (pages::DISPLAY, pages::LIB_SIZE),
            (pages::DISPLAY, pages::TITLE_FONT),
            (pages::DISPLAY, pages::TITLE_SIZE),
            (pages::DISPLAY, pages::LIST_FONT),
            (pages::DISPLAY, pages::LIST_SIZE),
        ] {
            self.select_page(page);
            let (left, y) = position(page, row);
            self.setup_click(SIDE + left + 20, y + 10);
            assert!(self.setup.dropdown.is_some(), "page {page}, row {row}");
            self.setup_event(WindowEvent::RedrawRequested);
            self.setup.display.as_ref().unwrap().verify_access();
            if (page, row) == (0, 5) {
                let player = self.scale;
                let prior = self.view.display.interface_scale;
                let index = INTERFACE_SCALES.iter().position(|&v| v == prior).unwrap();
                self.dropdown_key(Key::Named(NamedKey::Home), false);
                self.dropdown_key(Key::Named(NamedKey::Enter), false);
                assert_eq!(self.view.display.interface_scale, 90);
                assert_eq!(self.scale, player);
                self.select_option(index);
            } else if (page, row) != (0, 8) {
                self.dropdown_key(Key::Named(NamedKey::Escape), false);
            } else {
                self.dropdown_key(Key::Named(NamedKey::ArrowDown), false);
                self.dropdown_key(Key::Named(NamedKey::Enter), false);
                let dir = &self.profile.as_ref().unwrap().dir;
                assert!(updates::Schedule::read(dir).frequency == Some(Frequency::Daily));
                self.set_updates(Frequency::Off);
            }
            assert!(self.setup.dropdown.is_none());
        }
        self.select_page(6);
        let before = self.setup.library.remember;
        self.setup_click(SIDE + 25, 70 + 3 * pages::STEP + 10);
        assert_ne!(self.setup.library.remember, before);
        self.setup_event(WindowEvent::RedrawRequested);
        self.setup.display.as_ref().unwrap().verify_access();
        self.setup_click(SIDE + 478, 70 + 3 * pages::STEP + 10);
        assert_eq!(self.setup.library.remember, before);
        let prior = self.setup.library.resize;
        let (x, y) = position(6, 7);
        self.setup_click(SIDE + x + 5, y + 5);
        let next = (prior + 1) % 3;
        self.setup_click(SIDE + x + 5, y + ROW * (1 + next as usize) + 5);
        assert_eq!(self.library.column_mode, next);
        self.advanced_choice(7, prior as usize);
        self.select_page(1);
        self.setup_event(WindowEvent::RedrawRequested);
    }
}

#[test]
fn dropdown_navigation_stays_on_valid_items() {
    for (row, count) in [
        (pages::LIST_FONT, 4),
        (pages::LIST_SIZE, 8),
        (pages::LIB_FONT, 4),
        (pages::LIB_SIZE, 8),
        (pages::TITLE_FONT, 5),
        (pages::TITLE_SIZE, 7),
    ] {
        let (_, y) = position(pages::DISPLAY, row);
        let top = menu_top(y, count);
        assert!(top + ROW * count < HEIGHT);
        assert!(top >= y + ROW || top + ROW * count <= y);
    }
    let mut menu = Dropdown {
        left: 210,
        top: 234,
        items: (0..18).map(|i| (i.to_string(), Choice::File)).collect(),
        selected: 0,
    };
    assert_eq!(menu.hit(SIDE + 210, 234), Some(0));
    assert_eq!(menu.hit(SIDE + 210, 233), None);
    assert_eq!(menu.hit(SIDE + 210, 234 + VISIBLE * ROW), None);
    menu.step(-1);
    assert_eq!(menu.selected, 0);
    menu.step(VISIBLE as isize);
    assert_eq!(menu.start(), VISIBLE);
    menu.step(20);
    assert_eq!((menu.start(), menu.selected), (16, 17));
    assert_eq!(menu.hit(SIDE + 211, 234 + ROW), Some(17));
    assert_eq!(menu.hit(SIDE + 211, 234 + 2 * ROW), None);
    menu.step(-(VISIBLE as isize));
    assert_eq!(menu.start(), VISIBLE);
}
