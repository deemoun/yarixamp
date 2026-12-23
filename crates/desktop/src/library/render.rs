use super::*;
use crate::controls::*;
use ab_glyph::{Font, ScaleFont};
pub const SIDE: usize = 176;
pub const TOP: usize = 68;
pub const ROW: usize = 23;
pub const FOOT: usize = 66;
pub const HEADERS: [&str; 6] = ["Artist", "Title", "Album", "Genre", "Year", "Time"];
pub fn columns(w: usize) -> [usize; 7] {
    let free = w.saturating_sub(SIDE + 126);
    [
        SIDE,
        SIDE + free * 24 / 100,
        SIDE + free * 60 / 100,
        SIDE + free * 84 / 100,
        SIDE + free,
        w - 70,
        w - 12,
    ]
}

impl Browser {
    pub(super) fn row_height(&self) -> usize {
        if self.compact { 18 } else { ROW }
    }
    pub fn draw(&mut self, canvas: &Canvas) -> Result<()> {
        let mut d = self.display.take().unwrap();
        let result = self.paint(&mut d, canvas);
        self.display = Some(d);
        result
    }
    fn paint(&self, d: &mut Display, canvas: &Canvas) -> Result<()> {
        let size = d.window.inner_size();
        let dpi = d.panel_dpi();
        let logical = size.to_logical::<u32>(dpi);
        let (w, h) = (logical.width as usize, logical.height as usize);
        if w < 640 || h < 200 {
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
        let mut tree = crate::accessibility::Tree::new(w, h);
        self.render(
            &mut Paint {
                theme: canvas.theme,
                #[cfg(target_os = "macos")]
                access: Some(&mut tree),
                font: self.font.as_ref().unwrap(),
                pixels: &mut pixels,
                width: size.width as usize,
                dpi: dpi as f32,
            },
            w,
            h,
        );
        pixels.present()?;
        #[cfg(target_os = "macos")]
        d.accessible(tree);
        d.painted = true;
        Ok(())
    }
    fn render(&self, p: &mut Paint, w: usize, h: usize) {
        let Palette {
            bg,
            ink: fg,
            selected: sel,
            selected_text: active,
            ..
        } = p.theme;
        let row_height = self.row_height();
        let rows = (h - TOP - FOOT) / row_height;
        p.pixels.fill(p.theme.face);
        p.button(7, 8, 88, "Add folder");
        p.button(
            99,
            8,
            72,
            if self.job.is_some() {
                "Cancel"
            } else {
                "Rescan"
            },
        );
        p.label(SIDE, 9, 52, "Search", p.theme.label);
        let left = SIDE + 58;
        let width = w - left - if cfg!(target_os = "macos") { 217 } else { 132 };
        p.rect(left, 8, width, 24, p.theme.edge);
        p.rect(
            left + 1,
            9,
            width - 2,
            22,
            if self.select_text { sel } else { p.theme.bg },
        );
        let q = &self.filter.search;
        #[cfg(target_os = "macos")]
        if let Some(tree) = p.access.as_deref_mut() {
            tree.click(&format!("Search library, {q}"), [left, 8, width, 24]);
        }
        let text = if q.is_empty() && !self.select_text {
            if self.filter.artist.is_some() || self.filter.album.is_some() {
                format!(
                    "{} / {}",
                    self.filter.artist.as_deref().unwrap_or("All artists"),
                    self.filter.album.as_deref().unwrap_or("All albums")
                )
            } else {
                "Type to search, or ? for a query".into()
            }
        } else {
            let font = p.font.as_scaled(16. * p.dpi);
            let mut remaining = p.px(width - 18) as f32;
            let mut tail = q.len();
            for (i, c) in q.char_indices().rev() {
                remaining -= font.h_advance(font.glyph_id(c));
                if remaining < 0. {
                    break;
                }
                tail = i;
            }
            format!("{}|", &q[tail..])
        };
        p.label(
            left + 5,
            9,
            width - 9,
            &text,
            if self.select_text {
                active
            } else {
                p.theme.ink
            },
        );
        #[cfg(target_os = "macos")]
        p.button(w - 213, 8, 80, "Servers…");
        p.button(w - 128, 8, 56, "Clear");
        p.button(w - 68, 8, 61, "Save…");
        p.rect(7, 42, SIDE - 13, h - 42 - FOOT, p.theme.bg);
        for (i, y, clip) in self
            .sidebar
            .visible(42..h - FOOT, row_height, self.side_len())
        {
            let n = self.data.folders.len();
            let first = self.side_len() - self.plugin_sources.len();
            let (label, chosen, group) = match i {
                i if i >= first => (self.plugin_sources[i - first].1.as_str(), false, false),
                0 => (
                    "All music",
                    self.filter.folder.is_none()
                        && self.filter.playlist.is_none()
                        && self.filter.view.is_none()
                        && q.is_empty(),
                    false,
                ),
                1 => ("Folders", false, true),
                i if i < n + 2 => {
                    let f = &self.data.folders[i - 2];
                    (
                        Path::new(f)
                            .file_name()
                            .and_then(|s| s.to_str())
                            .unwrap_or(f),
                        self.filter.folder.as_ref() == Some(f),
                        false,
                    )
                }
                i if i == n + 2 => ("Smart views", false, true),
                i if i == n + 3 + self.data.views.len() => ("Playlists", false, true),
                i if i > n + 3 + self.data.views.len() => {
                    let p = &self.data.playlists[i - n - 4 - self.data.views.len()];
                    (
                        p.name.as_str(),
                        self.filter.playlist.as_ref() == Some(&p.id),
                        false,
                    )
                }
                _ => {
                    let v = &self.data.views[i - n - 3];
                    (
                        v.name.as_str(),
                        self.filter.view.as_ref() == Some(&v.id),
                        false,
                    )
                }
            };
            if group || chosen {
                p.rect(
                    7,
                    clip.start,
                    SIDE - 13,
                    clip.len(),
                    if group { p.theme.face } else { sel },
                );
                p.rect(
                    7,
                    clip.start,
                    3,
                    clip.len(),
                    if group {
                        p.theme.highlight
                    } else {
                        p.theme.accent
                    },
                );
            }
            #[cfg(target_os = "macos")]
            if !group && let Some(tree) = p.access.as_deref_mut() {
                tree.click(label, [7, clip.start, SIDE - 13, clip.len()]);
            }
            let x = if group || i == 0 { 15 } else { 23 };
            p.clipped_label(
                16.,
                [x, y, SIDE - x - 9],
                label,
                if chosen {
                    active
                } else if group {
                    p.theme.accent
                } else {
                    p.theme.ink
                },
                clip,
            );
        }
        let cols = self.columns(w);
        for (i, name) in HEADERS.iter().enumerate() {
            p.button(cols[i], 42, cols[i + 1] - cols[i], name);
            if i == self.filter.column {
                for dy in 0..4 {
                    let span = if self.filter.reverse { 3 - dy } else { dy };
                    p.rect(
                        cols[i + 1] - 8 - span,
                        if cols[i + 1] - cols[i] < 60 { 45 } else { 52 } + dy,
                        2 * span + 1,
                        1,
                        p.theme.button_text(false),
                    );
                }
            }
        }
        p.rect(SIDE, TOP, w - SIDE - 12, h - TOP - FOOT, bg);
        if self.hits.is_empty() {
            let hint = if self.searching {
                "Searching..."
            } else if self.data.items.is_empty() {
                "Add a music folder to start."
            } else {
                "No matching tracks."
            };
            p.label(SIDE + 12, TOP + 11, w - SIDE - 26, hint, fg);
        }
        for (r, y, clip) in self
            .scroll
            .visible(TOP..h - FOOT, row_height, self.hits.len())
        {
            let i = &self.data.items[self.hits[r]];
            let chosen = self.selected.contains(&r);
            if chosen {
                p.rect(SIDE, clip.start, w - SIDE - 12, clip.len(), sel);
            }
            let s = i.length as u64;
            #[cfg(target_os = "macos")]
            if let Some(tree) = p.access.as_deref_mut() {
                tree.click(
                    &format!(
                        "{} — {} · {}{}",
                        i.artist,
                        i.title,
                        i.album,
                        if chosen { ", selected" } else { "" }
                    ),
                    [SIDE, clip.start, w - SIDE - 12, clip.len()],
                );
            }
            let duration = format!("{}:{:02}", s / 60, s % 60);
            for (j, text) in [&i.artist, &i.title, &i.album, &i.genre, &i.year, &duration]
                .into_iter()
                .enumerate()
            {
                p.clipped_label(
                    if self.compact {
                        12.
                    } else if cols[j + 1] - cols[j] < 120 {
                        14.
                    } else {
                        16.
                    },
                    [cols[j] + 6, y, cols[j + 1] - cols[j] - 9],
                    text,
                    if chosen { active } else { fg },
                    clip.clone(),
                );
            }
        }
        if self.hits.len() > rows {
            let len = h - FOOT - TOP;
            let thumb = (rows * len / self.hits.len()).max(12);
            p.rect(
                w - 11,
                TOP + self.scroll.thumb(len - thumb, self.hits.len() - rows),
                8,
                thumb,
                p.theme.accent,
            );
        }
        let y = h - FOOT + 6;
        if self.filter.folder.is_some() {
            p.button(7, y, 164, "Forget folder");
        } else if self.filter.playlist.is_some() {
            p.button(7, y, 164, "Remove playlist");
        } else if let Some(view) = self.filter.active(&self.data) {
            if view.built_in() {
                if view.artist_album_browser {
                    p.button(7, y, 164, "Artists and albums…");
                }
            } else if cfg!(target_os = "macos") {
                p.button(7, y, 46, "Edit…");
                if view.artist_album_browser {
                    p.button(55, y, 65, "Browse…");
                }
                p.button(122, y, 50, "Delete");
            } else {
                p.button(7, y, 164, "Delete view");
            }
        }
        #[cfg(target_os = "macos")]
        if w >= 700 {
            p.button(w - 109, y, 100, "Settings…")
        }
        for (i, s) in ["Play", "Enqueue", "Play all", "Enqueue all"]
            .iter()
            .enumerate()
        {
            p.action(SIDE + 102 * i, y, 98, s, i == 0);
        }
        p.label(
            9,
            y + 30,
            w - 16,
            &format!(
                "{} of {} tracks   |   {} selected    {}",
                self.hits.len(),
                self.data.items.len(),
                self.selected.len(),
                if self.status.is_empty() {
                    self.hits
                        .get(self.focus)
                        .map_or("", |&n| self.data.items[n].url.as_str())
                } else {
                    &self.status
                }
            ),
            p.theme.label,
        );
    }
}

#[test]
fn render_catalog() {
    let Some(font) = font() else { return };
    let canvas = Canvas::preview();
    let mut data = Snapshot::default();
    data.folders.push("Music".into());
    data.views.push(SavedView {
        id: "1".into(),
        name: "?year >= 2020".into(),
        query: "?year >= 2020".into(),
        artist_album_browser: false,
    });
    for (n, title) in [
        "Тёплый ветер",
        "Сентябрь",
        "After the Rain",
        "Nocturne",
        "Paper Moon",
        "Aurora",
        "Lines in the Sand",
        "Dawn",
        "Violet",
    ]
    .iter()
    .enumerate()
    {
        data.items.push(Item {
            id: n.to_string(),
            url: String::new(),
            title: title.to_string(),
            artist: if n < 2 { "Волна" } else { "Glass Harbour" }.into(),
            album: if n < 2 { "Дома" } else { "Coastlines" }.into(),
            genre: "Ambient".into(),
            year: "2025".into(),
            track_number: n as i64,
            length: 193. + n as f64,
            comment: String::new(),
            is_video: false,
            modified: None,
        });
    }
    let mut b = Browser {
        hits: (0..data.items.len()).collect(),
        selected: [1].into(),
        data: Arc::new(data),
        ..Default::default()
    };
    crate::controls::panel_preview("library", canvas.theme, &font, 920, 510, |p| {
        b.render(p, 920, 510)
    });
    for (w, h, dpi) in [(920, 510, 1), (740, 340, 2)] {
        let render = |b: &Browser| {
            let mut pixels = vec![0; w * h * dpi * dpi];
            b.render(
                &mut Paint {
                    theme: canvas.theme,
                    #[cfg(target_os = "macos")]
                    access: None,
                    font: &font,
                    pixels: &mut pixels,
                    width: w * dpi,
                    dpi: dpi as f32,
                },
                w,
                h,
            );
            pixels
        };
        b.scroll.set(0);
        b.sidebar.set(0);
        let pixels = render(&b);
        assert!(pixels.contains(&canvas.theme.accent));
        let delta = MouseScrollDelta::PixelDelta(PhysicalPosition::new(0., -5. * dpi as f64));
        b.scroll.wheel(delta, dpi as f64, ROW, 3, 2);
        b.sidebar.wheel(delta, dpi as f64, ROW, 3, 2);
        let shifted = render(&b);
        let stride = w * dpi;
        for (x, width, top) in [(7, SIDE - 13, 42), (SIDE, w - SIDE - 12, TOP)] {
            for y in 0..h * dpi {
                let start = y * stride + x * dpi;
                let old = if (top * dpi..(h - FOOT - 5) * dpi).contains(&y) {
                    start + 5 * dpi * stride
                } else if ((h - FOOT - 5) * dpi..(h - FOOT) * dpi).contains(&y) {
                    continue;
                } else {
                    start
                };
                assert!(
                    shifted[start..start + width * dpi] == pixels[old..old + width * dpi],
                    "y={y}, dpi={dpi}"
                );
            }
        }
        if let Some(dir) = std::env::var_os("YARIXAMP_SNAPSHOT_DIR") {
            image::RgbImage::from_fn((w * dpi) as u32, (h * dpi) as u32, |x, y| {
                let [_, r, g, b] = pixels[y as usize * w * dpi + x as usize].to_be_bytes();
                image::Rgb([r, g, b])
            })
            .save(PathBuf::from(dir).join(format!("desktop-library-{dpi}x.png")))
            .unwrap();
        }
    }
}
