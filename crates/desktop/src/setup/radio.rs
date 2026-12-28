use super::*;
use yarixamp_core::library::{Filter, Library, Station};

pub(super) const SOURCES: [(&str, &str); 4] = [
    ("radiobrowser", "Radio Browser"),
    ("somafm", "SomaFM"),
    ("icecast", "Icecast / Xiph"),
    ("custom", "Custom M3U or PLS"),
];
const ROWS: usize = 15;
const LIST_END: usize = 132 + ROWS * 23;
const SEARCH: [usize; 4] = [75, 99, 417, 24];

impl Setup {
    pub fn blink_search(&mut self, el: &ActiveEventLoop) {
        if let Some(d) = &self.display {
            let caret = if self.page == pages::PODCASTS {
                &mut self.podcasts.caret
            } else if self.page == pages::CATALOG {
                &mut self.catalog.caret
            } else {
                &mut self.radio.caret
            };
            caret.blink(
                d,
                el,
                matches!(self.page, 2 | pages::PODCASTS | pages::CATALOG)
                    && self.dropdown.is_none()
                    && caret.focused,
            );
        }
    }
}

#[derive(Default)]
pub struct Directory {
    pub(super) provider: usize,
    rows: Vec<Station>,
    matches: Vec<usize>,
    query: String,
    pub(super) caret: controls::SearchCaret,
    selected: usize,
    pub busy: bool,
    pending_url: Option<String>,
    disabled: bool,
    error: Option<String>,
}

impl Directory {
    pub fn loaded(&mut self, result: Result<Vec<Station>, String>) {
        self.busy = false;
        let pending = self.pending_url.take();
        match result {
            Ok(rows) => {
                if pending.as_ref() == Some(&self.query) {
                    self.query.clear();
                }
                self.rows = rows;
                self.error = None;
                self.filter();
            }
            Err(e) => self.error = Some(e),
        }
    }
    pub(super) fn edit(&mut self, text: &str) {
        if self.query.len() + text.len() <= 8192 && !text.contains(char::is_control) {
            self.query.push_str(text);
        }
        self.caret.reset();
        self.filter();
    }
    fn click_search(&mut self, x: usize) {
        if x >= controls::clear_rect(SEARCH)[0] && !self.query.is_empty() {
            self.query.clear();
            self.edit("");
        } else {
            self.caret.reset();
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
        self.caret.focused = false;
        self.selected = self
            .selected
            .saturating_add_signed(n)
            .min(self.matches.len().saturating_sub(1));
    }
    fn top(&self) -> usize {
        self.selected / ROWS * ROWS
    }
    fn target(&self) -> Option<&str> {
        if self.query.contains("://") {
            Some(self.query.trim())
        } else {
            self.matches
                .get(self.selected)
                .map(|&i| self.rows[i].url_resolved.as_str())
        }
    }
    pub fn render(&self, p: &mut Paint) {
        p.label(
            15,
            35,
            470,
            "Offline by default. Search only uses saved stations.",
            p.theme.label,
        );
        choices::field(p, 2, 0, "Station source", SOURCES[self.provider].1);
        if self.busy {
            p.label(308, 65, 184, "Loading...", p.theme.label);
        } else if !self.disabled {
            p.button(308, 65, 184, "Download list...");
        }
        p.label(15, 99, 63, "Search", p.theme.label);
        self.caret.draw(
            p,
            SEARCH,
            ["Search stations", "Type a station name or stream URL"],
            &self.query,
            false,
            !self.query.is_empty(),
        );
        p.rect(14, 132, 478, ROWS * 23, p.theme.bg);
        for (i, &idx) in self.matches.iter().enumerate().skip(self.top()).take(ROWS) {
            let s = &self.rows[idx];
            let y = 132 + (i - self.top()) * 23;
            #[cfg(target_os = "macos")]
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
                if self.disabled {
                    "Enable this source in Radio filters to load stations."
                } else if self.query.contains("://") {
                    "Press Enter to review the stream URL."
                } else if self.rows.is_empty() {
                    "No saved stations. Use Download list to get started."
                } else {
                    "No matching stations."
                },
                p.theme.label,
            );
        }
        if let Some(e) = &self.error {
            p.label(15, LIST_END + 12, 470, e, p.theme.highlight);
        } else {
            p.label(
                15,
                LIST_END + 12,
                470,
                &format!(
                    "{} stations   •   Left / Right: source   •   Up / Down: station",
                    self.matches.len()
                ),
                p.theme.label,
            );
        }
        if self.top() > 0 {
            p.button(14, FOOTER, 40, "<");
            #[cfg(target_os = "macos")]
            if let Some(tree) = p.access.as_deref_mut() {
                tree.describe_last("Previous page".into());
            }
        }
        if self.top() + ROWS < self.matches.len() {
            p.button(57, FOOTER, 40, ">");
            #[cfg(target_os = "macos")]
            if let Some(tree) = p.access.as_deref_mut() {
                tree.describe_last("Next page".into());
            }
        }
        if !self.query.contains("://") && self.target().is_some() {
            p.button(105, FOOTER, 144, "Connect...");
        }
        #[cfg(target_os = "macos")]
        p.button(257, FOOTER, 140, "Open URL...");
        #[cfg(not(target_os = "macos"))]
        if self.query.contains("://") {
            p.button(257, FOOTER, 140, "Play URL");
        }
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
        r.disabled = options.disabled_sources.get(r.provider) == Some(&true);
        if r.disabled {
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
        #[cfg(not(target_os = "macos"))]
        if provider == "custom" && download.is_some() {
            r.pending_url = Some(r.query.clone());
        }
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
        self.set_provider((self.setup.radio.provider + step) % SOURCES.len());
    }
    pub(super) fn set_provider(&mut self, provider: usize) {
        let r = &mut self.setup.radio;
        if r.busy {
            return;
        }
        *r = Directory {
            provider,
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
            #[cfg(target_os = "macos")]
            let url = Self::radio_url("", true);
            #[cfg(not(target_os = "macos"))]
            let url = self.confirm_url(&r.query, "Download this station list and store it locally");
            if let Some(url) = url {
                self.load_stations(Some(url.into()));
            }
        } else if profile::confirm(format!(
            "Download {name} once and replace its local station list? Station URLs are stored in your library. No automatic updates."
        )) {
            self.load_stations(Some(String::new()));
        }
    }
    #[cfg(not(target_os = "macos"))]
    fn confirm_url(&self, raw: &str, action: &str) -> Option<url::Url> {
        match yarixamp_core::live::address(raw.trim()) {
            Ok(url) => profile::confirm(format!(
                "{action} from {}?",
                url.origin().ascii_serialization()
            ))
            .then_some(url),
            Err(_) => {
                profile::warn(
                    "Enter an HTTP or HTTPS URL without credentials in the search field.",
                );
                None
            }
        }
    }
    #[cfg(not(target_os = "macos"))]
    pub(crate) fn open_radio(&self, raw: &str) {
        if let Some(url) = self.confirm_url(raw, "Play this radio stream") {
            self.send(Command::Tune(url));
        }
    }
    fn tune_selected(&self) {
        let r = &self.setup.radio;
        if let Some(url) = r.target() {
            self.open_radio(url);
        }
    }
    pub(super) fn radio_click(&mut self, x: usize, y: usize) {
        let r = &mut self.setup.radio;
        r.caret.focused = false;
        match (x, y) {
            (14..294, 65..89) => self.open_dropdown(0),
            (308..492, 65..89) => self.download(),
            (75..492, 99..123) => r.click_search(x),
            (14..492, 132..LIST_END) => {
                let i = r.top() + (y - 132) / 23;
                if i < r.matches.len() {
                    r.selected = i;
                }
            }
            (14..54, FOOTER..FOOTER_END) if r.top() > 0 => r.step(-(ROWS as isize)),
            (57..97, FOOTER..FOOTER_END) if r.top() + ROWS < r.matches.len() => {
                r.step(ROWS as isize)
            }
            (105..249, FOOTER..FOOTER_END) if !r.query.contains("://") => self.tune_selected(),
            (257..397, FOOTER..FOOTER_END)
                if cfg!(target_os = "macos") || r.query.contains("://") =>
            {
                let input = &self.setup.radio.query;
                self.open_radio(if cfg!(target_os = "macos") && !input.contains("://") {
                    ""
                } else {
                    input
                });
            }
            _ => {}
        }
    }
    pub(super) fn radio_key(&mut self, key: Key<&str>, repeat: bool) {
        use NamedKey::*;
        let r = &mut self.setup.radio;
        match key {
            Key::Named(Tab) if !repeat => self.open_dropdown(0),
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
                r.edit("");
            }
            Key::Character(c) => r.edit(c),
            Key::Named(Space) => r.edit(" "),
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
    d.edit("рок");
    d.click_search(463);
    assert_eq!(d.query, "рок");
    d.loaded(Err("offline".into()));
    d.step(1);
    assert_eq!(d.matches, [1]);
    assert_eq!(d.selected, 0);
    d.click_search(464);
    assert!(d.query.is_empty() && d.caret.focused);
    assert_eq!(d.matches, [0, 1]);
}

#[test]
fn radio_targets_and_import_filters() {
    let mut d = Directory::default();
    assert_eq!(d.target(), None);
    d.edit("https://example.org/stations.m3u");
    assert_eq!(d.target(), Some(d.query.as_str()));
    d.pending_url = Some(d.query.clone());
    d.loaded(Err("offline".into()));
    assert!(!d.query.is_empty());
    let rows = || {
        vec![Station {
            name: "Jazz".into(),
            url_resolved: "https://example.org/live".into(),
            ..Default::default()
        }]
    };
    d.pending_url = Some(d.query.clone());
    d.loaded(Ok(rows()));
    assert_eq!(d.target(), Some("https://example.org/live"));
    d.pending_url = Some("https://example.org/stations.m3u".into());
    d.edit("Rock");
    d.loaded(Ok(rows()));
    assert_eq!(d.query, "Rock");
    assert_eq!(d.target(), None);
}
