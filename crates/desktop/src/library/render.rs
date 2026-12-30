use super::*;
use crate::controls::*;
use ab_glyph::{Font, ScaleFont};
use std::ops::Range;

pub(super) fn toolbar(w: usize) -> [Range<usize>; 7] {
    [
        7..95,
        102..169,
        SIDE..w - 286,
        w - 279..w - 231,
        w - 228..w - 160,
        w - 153..w - 75,
        w - 68..w - 7,
    ]
}

pub(super) fn settings(w: usize) -> Range<usize> {
    w - 98..w - 7
}

pub(super) const ACTIONS: [(usize, usize, &str); 4] = [
    (SIDE, 68, "Play"),
    (SIDE + 75, 82, "Enqueue"),
    (SIDE + 171, 74, "Play all"),
    (SIDE + 252, 94, "Enqueue all"),
];

fn button(p: &mut Paint, span: Range<usize>, y: usize, label: &str, primary: bool) {
    let (x, w) = (span.start, span.len());
    #[cfg(target_os = "macos")]
    if let Some(tree) = p.access.as_deref_mut() {
        tree.click(label, [x, y, w, 24]);
    }
    let t = p.theme;
    let fill = if primary {
        t.accent
    } else {
        mix(t.face, t.label, 14)
    };
    let ink = if primary {
        t.button_text(true)
    } else {
        readable(t.ink, fill)
    };
    p.rounded([x, y, w, 24], 5, fill);
    let font = p.font.as_scaled(14.);
    let width = label
        .chars()
        .map(|c| font.h_advance(font.glyph_id(c)))
        .sum::<f32>();
    let pad = (w.saturating_sub(width.round() as usize) / 2).max(3);
    p.sized_label(14., x + pad, y + 2, w - pad - 2, label, ink);
}

pub const SIDE: usize = 176;
pub const TOP: usize = 68;
pub const FOOT: usize = 66;
pub const HEADERS: [&str; 6] = ["Artist", "Title", "Album", "Genre", "Year", "Time"];
pub fn search_rect(w: usize) -> [usize; 4] {
    let search = &toolbar(w)[2];
    [search.start, 8, search.len(), 24]
}
pub fn columns(w: usize, size: usize) -> [usize; 7] {
    // Reserve four year digits and a three-digit minute count before splitting the rest.
    let time = (size * 7 / 2 + 10).max(58);
    let year = (size * 5 / 2 + 10).max(56);
    let free = w.saturating_sub(SIDE + 12 + time + year);
    [
        SIDE,
        SIDE + free * 24 / 100,
        SIDE + free * 60 / 100,
        SIDE + (free * 84 / 100).min(free.saturating_sub(60)),
        SIDE + free,
        w - 12 - time,
        w - 12,
    ]
}

impl Browser {
    pub(super) fn row_height(&self) -> usize {
        self.text.size + if self.compact { 3 } else { 10 }
    }
    pub(crate) fn apply_text(&mut self, options: &Options) {
        self.text = options.text;
        self.compact = options.compact;
        if let Some(d) = &self.display {
            let h = d
                .window
                .inner_size()
                .to_logical::<u32>(d.panel_dpi())
                .height
                .max(200) as usize;
            self.limit_scroll(h);
            self.redraw();
        }
    }
    pub(super) fn limit_scroll(&mut self, h: usize) {
        let row = self.row_height();
        if !self.gallery.enabled {
            self.scroll
                .limit(self.hits.len().saturating_sub((h - TOP - FOOT) / row));
        }
        self.sidebar
            .limit(self.side_len().saturating_sub((h - 42 - FOOT) / row));
    }
    pub(super) fn present(&mut self, canvas: &Canvas) {
        let Some(mut d) = self.display.take() else {
            return;
        };
        if let Err(e) = self.paint(&mut d, canvas) {
            eprintln!("Library draw failed: {e}");
        }
        self.display = Some(d);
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
        d.window.pre_present_notify();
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
        let grid = self.grid(w, h);
        let (total, rows) = if self.gallery.enabled {
            (grid.total, grid.rows)
        } else {
            (self.hits.len(), (h - TOP - FOOT) / row_height)
        };
        p.pixels.fill(p.theme.face);
        let [add, scan, _, list, albums, info, save] = toolbar(w);
        button(p, list, 8, "List", !self.gallery.enabled);
        button(p, albums, 8, "Albums", self.gallery.enabled);
        button(p, add, 8, "Add folder", false);
        button(
            p,
            scan,
            8,
            if self.job.is_some() {
                "Cancel"
            } else {
                "Rescan"
            },
            false,
        );
        let rect = search_rect(w);
        let [x, y, width, h_field] = rect;
        if self.caret.focused {
            p.rounded([x - 1, y - 1, width + 2, h_field + 2], 6, p.theme.accent);
        }
        let placeholder = if self.filter.artist.is_some() || self.filter.album.is_some() {
            format!(
                "{} / {}",
                self.filter.artist.as_deref().unwrap_or("All artists"),
                self.filter.album.as_deref().unwrap_or("All albums")
            )
        } else {
            if width < 280 {
                "Search music".into()
            } else {
                "Search music or type ? for a query".into()
            }
        };
        self.caret.draw(
            p,
            rect,
            ["Search library", &placeholder],
            &self.filter.search,
            self.select_text,
            self.can_clear(),
        );
        button(
            p,
            info,
            8,
            if cfg!(target_os = "macos") {
                "Servers…"
            } else {
                "File info"
            },
            false,
        );
        button(p, save, 8, "Save…", false);
        let rail = mix(p.theme.face, bg, 35);
        let rail_ink = readable(fg, rail);
        p.rect(7, 42, SIDE - 14, h - 42 - FOOT, rail);
        let ui = p.font;
        let face = music_font(self.text.font).unwrap_or(ui);
        let section = TextLine::music(ui, 12, row_height);
        let line = TextLine::music(face, self.text.size, row_height);
        p.font = face;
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
                        && self.filter.search.is_empty(),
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
            if chosen {
                p.rect(7, clip.start, SIDE - 14, clip.len(), sel);
                p.rect(7, clip.start, 3, clip.len(), readable(p.theme.accent, sel));
            }
            #[cfg(target_os = "macos")]
            if !group && let Some(tree) = p.access.as_deref_mut() {
                tree.click(label, [7, clip.start, SIDE - 14, clip.len()]);
            }
            if group {
                p.font = ui;
                p.clipped_label(
                    section,
                    [16, y, SIDE - 28],
                    &label.to_uppercase(),
                    readable(mix(rail, rail_ink, 72), rail),
                    clip,
                );
                p.font = face;
            } else {
                p.clipped_label(
                    line,
                    [17, y, SIDE - 28],
                    label,
                    if chosen { active } else { rail_ink },
                    clip,
                );
            }
        }
        p.font = ui;
        let cols = self.columns(w);
        let header = mix(p.theme.face, p.theme.label, 10);
        p.rect(SIDE, 42, w - SIDE - 12, TOP - 42, header);
        if self.gallery.enabled {
            let count = self.gallery.albums.len();
            p.sized_label(
                14.,
                SIDE + 8,
                45,
                w - SIDE - 30,
                &format!(
                    "{count} {}   ·   {} {}",
                    if count == 1 { "album" } else { "albums" },
                    self.hits.len(),
                    if self.hits.len() == 1 {
                        "track"
                    } else {
                        "tracks"
                    }
                ),
                readable(p.theme.ink, header),
            );
        } else {
            for (i, name) in HEADERS.iter().enumerate() {
                let x = cols[i];
                let width = cols[i + 1] - x;
                let sorted = i == self.filter.column;
                #[cfg(target_os = "macos")]
                if let Some(tree) = p.access.as_deref_mut() {
                    tree.click(name, [x, 42, width, TOP - 42]);
                }
                if i > 0 {
                    p.rect(x, 48, 1, 14, mix(header, p.theme.label, 32));
                }
                let color = readable(
                    if sorted {
                        p.theme.accent
                    } else {
                        p.theme.label
                    },
                    header,
                );
                p.sized_label(
                    13.,
                    x + 7,
                    46,
                    width - if sorted { 22 } else { 12 },
                    name,
                    color,
                );
                if sorted {
                    p.rect(x, TOP - 2, width, 2, color);
                    for dy in 0..4 {
                        let span = if self.filter.reverse { 3 - dy } else { dy };
                        p.rect(cols[i + 1] - 9 - span, 53 + dy, 2 * span + 1, 1, color);
                    }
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
        p.font = face;
        if self.gallery.enabled {
            self.draw_albums(p, &grid);
        } else {
            let stripe = mix(bg, fg, 4);
            let stripe_ink = readable(fg, stripe);
            for (r, y, clip) in self
                .scroll
                .visible(TOP..h - FOOT, row_height, self.hits.len())
            {
                let i = &self.data.items[self.hits[r]];
                let chosen = self.selected.contains(&r);
                let (fill, ink) = if chosen {
                    (sel, active)
                } else if r % 2 == 1 {
                    (stripe, stripe_ink)
                } else {
                    (bg, fg)
                };
                if fill != bg {
                    p.rect(SIDE, clip.start, w - SIDE - 12, clip.len(), fill);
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
                    if text.is_empty() {
                        continue;
                    }
                    // Let long filenames use consecutive empty metadata cells.
                    let end = if j == 1 {
                        [&i.album, &i.genre, &i.year]
                            .into_iter()
                            .take_while(|s| s.is_empty())
                            .count()
                            + 2
                    } else {
                        j + 1
                    };
                    p.clipped_label(
                        line,
                        [cols[j] + 7, y, cols[end] - cols[j] - 10],
                        text,
                        ink,
                        clip.clone(),
                    );
                }
            }
        }
        p.font = ui;
        if total > rows {
            let len = h - FOOT - TOP;
            let thumb = (rows * len / total).max(12);
            p.rect(
                w - 11,
                TOP + self.scroll.thumb(len - thumb, total - rows),
                8,
                thumb,
                p.theme.accent,
            );
        }
        let y = h - FOOT + 6;
        if self.filter.folder.is_some() {
            button(p, 7..169, y, "Forget folder", false);
        } else if self.filter.playlist.is_some() {
            button(p, 7..169, y, "Remove playlist", false);
        } else if let Some(view) = self.filter.active(&self.data) {
            if view.built_in() {
                if view.artist_album_browser {
                    button(p, 7..169, y, "Artists and albums…", false);
                }
            } else if cfg!(target_os = "macos") {
                button(p, 7..50, y, "Edit…", false);
                if view.artist_album_browser {
                    button(p, 54..117, y, "Browse…", false);
                }
                button(p, 121..169, y, "Delete", false);
            } else {
                button(p, 7..169, y, "Delete view", false);
            }
        }
        #[cfg(target_os = "macos")]
        button(p, settings(w), y, "Settings…", false);
        for (i, (x, width, name)) in ACTIONS.iter().enumerate() {
            button(p, *x..x + width, y, name, i == 0);
        }
        p.rect(7, y + 30, w - 14, 1, mix(p.theme.face, p.theme.label, 20));
        p.sized_label(
            13.,
            9,
            y + 34,
            w - 18,
            &format!(
                "{} of {} tracks    ·    {} selected        {}",
                self.hits.len(),
                self.data.items.len(),
                self.selected.len(),
                if self.status.is_empty() {
                    self.hits
                        .get(self.entry(self.focus).start)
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
fn library_buttons_fit_minimum_width() {
    let bars = toolbar(640);
    assert!(bars.windows(2).all(|pair| pair[0].end + 3 <= pair[1].start));
    let mut end = SIDE;
    for (x, width, _) in ACTIONS {
        assert!(x >= end);
        end = x + width + 7;
    }
    assert!(end <= settings(640).start);
}

#[test]
fn compact_columns_fit_headers_and_times() {
    for size in 13..=20 {
        let cols = columns(640, size);
        assert!(cols[4] - cols[3] >= 60);
        assert!(cols[5] - cols[4] >= size * 5 / 2 + 9);
        assert!(cols[6] - cols[5] >= size * 7 / 2 + 9);
    }
}

#[cfg(test)]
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
            length: if n == 0 { 7401. } else { 193. + n as f64 },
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
    if std::env::var_os("YARIXAMP_SNAPSHOT_DIR").is_some() {
        let item = &mut Arc::get_mut(&mut b.data).unwrap().items[0];
        item.artist.clear();
        item.title = "Кино — Последний герой • Полная запись альбома".into();
        item.album.clear();
        item.genre.clear();
        item.year.clear();
        panel_preview("library-album", canvas.theme, &font, 740, 340, |p| {
            b.render(p, 740, 340)
        });
        b.text.size = 20;
        b.text.font = 2;
        b.compact = true;
        panel_preview("library-compact", canvas.theme, &font, 640, 360, |p| {
            b.render(p, 640, 360)
        });
        b.text = Default::default();
        b.compact = false;
    }
    b.filter.search = "Новый запрос ".repeat(8);
    b.caret.tick(std::time::Instant::now(), true);
    panel_preview("library-search", canvas.theme, &font, 640, 360, |p| {
        b.render(p, 640, 360)
    });
    for (w, h, dpi, size, face, compact) in [
        (920, 510, 1, 16, 0, false),
        (740, 340, 2, 20, 2, true),
        (640, 360, 1, 13, 3, false),
    ] {
        b.text.size = size;
        b.text.font = face;
        b.compact = compact;
        let row_height = b.row_height();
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
        b.scroll.wheel(delta, dpi as f64, row_height, 3, 2);
        b.sidebar.wheel(delta, dpi as f64, row_height, 3, 2);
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
            .save(PathBuf::from(dir).join(if w == 640 {
                "desktop-library-small.png".to_owned()
            } else {
                format!("desktop-library-{dpi}x.png")
            }))
            .unwrap();
        }
    }
}

#[test]
fn album_previews() {
    let Some(font) = font() else { return };
    let mut data = Snapshot::default();
    data.folders.push("Music".into());
    let mut b = Browser::default();
    b.gallery.enabled = true;
    for (n, (title, artist)) in [
        ("Coastlines", "Glass Harbour"),
        ("Тёплый ветер", "Волна"),
        ("After the Rain", "Julian Lane"),
        ("Nocturne", "Slow Motion"),
        ("Paper Moon", "Lumen"),
        ("Aurora", "North"),
        ("Lines in the Sand", "The Bearings"),
        ("Dawn", "Hana"),
        ("Violet", "Vista"),
        ("Quiet Hours", "The Lights"),
    ]
    .iter()
    .enumerate()
    {
        for j in 0..(6 + n % 7) {
            data.items.push(Item {
                id: data.items.len().to_string(),
                url: String::new(),
                title: format!("Track {j}"),
                artist: artist.to_string(),
                album: title.to_string(),
                genre: String::new(),
                year: String::new(),
                track_number: j as i64,
                length: 210.,
                comment: String::new(),
                is_video: false,
                modified: None,
            });
        }
        if n % 3 != 1 {
            let art = image::RgbImage::from_fn(160, 160, |x, y| {
                let c = [
                    0x0e8d94, 0xff8956, 0x6658be, 0xbf4965, 0x347394, 0x9e5534, 0x408aba, 0x924571,
                    0x48765c, 0x635796,
                ][n];
                let sun = (x as i32 - 48 - n as i32 * 6).pow(2) + (y as i32 - 56).pow(2) < 1300;
                let color = if y > 94 + (x + n as u32 * 12) % 50 / 3 {
                    mix(c, 0x0c1126, (y - 80) + 10)
                } else if sun {
                    0xffe5ae
                } else {
                    mix(c, 0xffbaa0, y * 2 / 3)
                };
                let [_, r, g, b] = color.to_be_bytes();
                image::Rgb([r, g, b])
            });
            b.gallery.covers.insert(n, Some(art));
        }
    }
    b.hits = (0..data.items.len()).collect();
    b.gallery.albums = albums::group(&data, &mut b.hits);
    b.data = Arc::new(data);
    b.selected.extend(b.entry(0));
    let canvas = Canvas::preview();
    for (name, w, h) in [
        ("albums", 920, 510),
        ("albums-small", 640, 200),
        ("albums-medium", 740, 340),
    ] {
        panel_preview(name, canvas.theme, &font, w, h, |p| b.render(p, w, h));
    }
}
