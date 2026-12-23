use super::*;
use yarixamp_core::library::{Filter, Library, Station};

const SOURCES: [(&str, &str); 4] = [
    ("radiobrowser", "Radio Browser"),
    ("somafm", "SomaFM"),
    ("icecast", "Icecast / Xiph"),
    ("custom", "Custom M3U or PLS"),
];
const ROWS: usize = 11;

#[derive(Default)]
pub struct Directory {
    provider: usize,
    rows: Vec<Station>,
    matches: Vec<usize>,
    query: String,
    selected: usize,
    pub busy: bool,
    error: Option<String>,
}

impl Directory {
    pub fn loaded(&mut self, result: Result<Vec<Station>, String>) {
        self.busy = false;
        match result {
            Ok(rows) => {
                self.rows = rows;
                self.error = None;
                self.filter();
            }
            Err(e) => self.error = Some(e),
        }
    }
    fn filter(&mut self) {
        let query = self.query.to_lowercase();
        self.matches = self
            .rows
            .iter()
            .enumerate()
            .filter(|(_, s)| {
                query.is_empty()
                    || [&s.name, &s.tags, &s.country, &s.language, &s.codec]
                        .iter()
                        .any(|v| v.to_lowercase().contains(&query))
            })
            .map(|(i, _)| i)
            .collect();
        self.selected = 0;
    }
    pub fn step(&mut self, n: isize) {
        self.selected = self
            .selected
            .saturating_add_signed(n)
            .min(self.matches.len().saturating_sub(1));
    }
    fn top(&self) -> usize {
        self.selected / ROWS * ROWS
    }
    pub fn render(&self, p: &mut Paint) {
        p.label(
            15,
            35,
            470,
            "Offline by default. Search only uses saved stations.",
            p.theme.label,
        );
        p.button(14, 65, 28, "<");
        if let Some(tree) = p.access.as_deref_mut() {
            tree.describe_last(format!("Previous source, {}", SOURCES[self.provider].1));
        }
        p.rect(45, 65, 204, 24, p.theme.bg);
        p.label(50, 65, 195, SOURCES[self.provider].1, p.theme.ink);
        p.button(252, 65, 28, ">");
        if let Some(tree) = p.access.as_deref_mut() {
            tree.describe_last(format!("Next source, {}", SOURCES[self.provider].1));
        }
        p.button(
            308,
            65,
            184,
            if self.busy {
                "Loading..."
            } else {
                "Download list..."
            },
        );
        p.label(15, 99, 63, "Search", p.theme.label);
        p.rect(75, 99, 350, 24, p.theme.bg);
        if let Some(tree) = p.access.as_deref_mut() {
            tree.add(
                &format!("Search stations, {}", self.query),
                "",
                [tree.offset + 75, 99, 350, 24],
            );
        }
        p.label(
            81,
            99,
            340,
            if self.query.is_empty() {
                "Type a name, genre or country"
            } else {
                &self.query
            },
            p.theme.ink,
        );
        p.button(430, 99, 62, "Clear");
        p.rect(14, 132, 478, ROWS * 23, p.theme.bg);
        for (i, &idx) in self.matches.iter().enumerate().skip(self.top()).take(ROWS) {
            let s = &self.rows[idx];
            let y = 132 + (i - self.top()) * 23;
            if let Some(tree) = p.access.as_deref_mut() {
                tree.click(
                    &format!(
                        "{} {} {}{}",
                        s.name,
                        s.countrycode,
                        s.codec,
                        if i == self.selected { ", selected" } else { "" }
                    ),
                    [14, y, 478, 23],
                );
            }
            let color = if i == self.selected {
                p.rect(14, y, 478, 23, p.theme.selected);
                p.theme.selected_text
            } else {
                p.theme.ink
            };
            p.label(20, y, 340, &s.name, color);
            p.label(
                365,
                y,
                120,
                &format!("{}  {}", s.countrycode, s.codec),
                color,
            );
        }
        if self.matches.is_empty() {
            p.label(
                24,
                144,
                455,
                if self.rows.is_empty() {
                    "No saved stations. Use Download list to get started."
                } else {
                    "No matching stations."
                },
                p.theme.label,
            );
        }
        if let Some(e) = &self.error {
            p.label(15, 397, 470, e, p.theme.highlight);
        } else {
            p.label(
                15,
                397,
                470,
                &format!(
                    "{} stations   •   Left / Right: source   •   Up / Down: station",
                    self.matches.len()
                ),
                p.theme.label,
            );
        }
        p.button(14, 440, 40, "<");
        if let Some(tree) = p.access.as_deref_mut() {
            tree.describe_last("Previous page".into());
        }
        p.button(57, 440, 40, ">");
        if let Some(tree) = p.access.as_deref_mut() {
            tree.describe_last("Next page".into());
        }
        p.button(105, 440, 144, "Connect...");
        p.button(257, 440, 140, "Open URL...");
    }
}

impl App {
    pub(super) fn load_stations(&mut self, download: Option<String>) {
        let r = &mut self.setup.radio;
        if r.busy {
            return;
        }
        let Some(profile) = &self.profile else {
            r.error = Some("Profile unavailable".into());
            return;
        };
        let path = profile.dir.join("library.sqlite");
        let options = &self.setup.library;
        if options.disabled_sources.get(r.provider) == Some(&true) {
            r.rows.clear();
            r.filter();
            r.error = Some("Source disabled in Radio filters.".into());
            return;
        }
        let languages = options
            .languages
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_lowercase)
            .collect();
        let limit = options.limit();
        let provider = SOURCES[r.provider].0;
        let proxy = self.proxy.clone();
        r.busy = true;
        std::thread::spawn(move || {
            let load = || -> Result<Vec<Station>, Box<dyn Error>> {
                let mut db = Library::open(&path)?;
                if let Some(url) = download {
                    let rows = yarixamp_core::live::fetch_directory(provider, &url, limit)?;
                    let now = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)?
                        .as_secs_f64();
                    db.replace_stations(provider, now, &rows)?;
                }
                Ok(db.stations(Filter {
                    providers: vec![provider.into()],
                    languages,
                    ..Default::default()
                })?)
            };
            let _ = proxy.send_event(Message::Stations(load().map_err(|e| e.to_string())));
        });
    }
    fn provider(&mut self, step: usize) {
        let r = &mut self.setup.radio;
        if r.busy {
            return;
        }
        *r = Directory {
            provider: (r.provider + step) % SOURCES.len(),
            ..Default::default()
        };
        self.load_stations(None);
    }
    fn download(&mut self) {
        let r = &self.setup.radio;
        if r.busy {
            return;
        }
        if self.setup.library.disabled_sources.get(r.provider) == Some(&true) {
            return;
        }
        let (id, name) = SOURCES[r.provider];
        if id == "custom" {
            if let Some(url) = Self::radio_url("", true) {
                self.load_stations(Some(url.into()));
            }
        } else if profile::confirm(format!(
            "Download {name} once and replace its local station list? Station URLs are stored in your library. No automatic updates."
        )) {
            self.load_stations(Some(String::new()));
        }
    }
    fn tune_selected(&self) {
        let r = &self.setup.radio;
        if let Some(&idx) = r.matches.get(r.selected) {
            self.open_radio(&r.rows[idx].url_resolved);
        }
    }
    pub(super) fn radio_click(&mut self, x: usize, y: usize) {
        let r = &mut self.setup.radio;
        match (x, y) {
            (14..42, 65..89) => self.provider(SOURCES.len() - 1),
            (252..280, 65..89) => self.provider(1),
            (308..492, 65..89) => self.download(),
            (430..492, 99..123) => {
                r.query.clear();
                r.filter();
            }
            (14..492, 132..385) => {
                let i = r.top() + (y - 132) / 23;
                if i < r.matches.len() {
                    r.selected = i;
                }
            }
            (14..54, 440..464) => r.step(-(ROWS as isize)),
            (57..97, 440..464) => r.step(ROWS as isize),
            (105..249, 440..464) => self.tune_selected(),
            (257..397, 440..464) => self.open_radio(""),
            _ => {}
        }
    }
    pub(super) fn radio_key(&mut self, key: Key<&str>, repeat: bool) {
        use NamedKey::*;
        let r = &mut self.setup.radio;
        match key {
            Key::Named(ArrowLeft) => self.provider(SOURCES.len() - 1),
            Key::Named(ArrowRight) => self.provider(1),
            Key::Named(ArrowDown) => r.step(1),
            Key::Named(ArrowUp) => r.step(-1),
            Key::Named(PageDown) => r.step(ROWS as isize),
            Key::Named(PageUp) => r.step(-(ROWS as isize)),
            Key::Named(Enter) if !repeat => self.tune_selected(),
            Key::Named(F5) if !repeat => self.download(),
            Key::Named(Backspace) => {
                r.query.pop();
                r.filter();
            }
            Key::Character(c) if r.query.len() < 120 => {
                r.query.push_str(c);
                r.filter();
            }
            Key::Named(Space) if r.query.len() < 120 => {
                r.query.push(' ');
                r.filter();
            }
            _ => {}
        }
    }
}

#[test]
fn offline_search_and_failed_refresh() {
    let mut d = Directory::default();
    d.loaded(Ok(vec![
        Station {
            name: "Jazz".into(),
            ..Default::default()
        },
        Station {
            tags: "Рок".into(),
            ..Default::default()
        },
    ]));
    d.query = "рок".into();
    d.filter();
    d.loaded(Err("offline".into()));
    d.step(1);
    assert_eq!(d.matches, [1]);
    assert_eq!(d.selected, 0);
}
