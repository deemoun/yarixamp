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
        let dpi = d.window.scale_factor();
        let logical = size.to_logical::<u32>(dpi);
        let (w, h) = (logical.width as usize, logical.height as usize);
        if w < 640 || h < 200 {
            return Ok(());
        }
        d.surface
            .resize(size.width.try_into()?, size.height.try_into()?)?;
        let mut pixels = d.surface.buffer_mut()?;
        #[cfg(target_os = "macos")]
        let mut tree = crate::accessibility::Tree::new(w, h);
        self.render(
            &mut Paint {
                #[cfg(target_os = "macos")]
                access: Some(&mut tree),
                font: self.font.as_ref().unwrap(),
                pixels: &mut pixels,
                width: size.width as usize,
                dpi: dpi as f32,
            },
            w,
            h,
            canvas,
        );
        pixels.present()?;
        #[cfg(target_os = "macos")]
        d.accessible(tree);
        d.painted = true;
        Ok(())
    }
    fn render(&self, p: &mut Paint, w: usize, h: usize, canvas: &Canvas) {
        let color = |k: &str, fallback| canvas.skin().colors.get(k).copied().unwrap_or(fallback);
        let bg = color("NORMALBG", 0);
        let fg = color("NORMAL", 0x00ff00);
        let sel = color("SELECTEDBG", 0x0000c6);
        let active = color("CURRENT", WHITE);
        let row_height = self.row_height();
        let rows = (h - TOP - FOOT) / row_height;
        p.pixels.fill(FACE);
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
        p.label(SIDE, 9, 52, "Search", INK);
        let left = SIDE + 58;
        let width = w - left - if cfg!(target_os = "macos") { 217 } else { 132 };
        p.rect(left, 8, width, 24, 0x555555);
        p.rect(
            left + 1,
            9,
            width - 2,
            22,
            if self.select_text { BLUE } else { WHITE },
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
            let font = p.font.as_scaled(14. * p.dpi);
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
                WHITE
            } else if q.is_empty() {
                0x606060
            } else {
                INK
            },
        );
        #[cfg(target_os = "macos")]
        p.button(w - 213, 8, 80, "Servers…");
        p.button(w - 128, 8, 56, "Clear");
        p.button(w - 68, 8, 61, "Save…");
        p.rect(7, 42, SIDE - 13, h - 42 - FOOT, WHITE);
        for (r, i) in (self.sidebar..self.side_len()).take(rows + 1).enumerate() {
            let y = 42 + r * row_height;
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
                    y,
                    SIDE - 13,
                    row_height,
                    if group { 0xe8e8e8 } else { BLUE },
                );
            }
            #[cfg(target_os = "macos")]
            if !group && let Some(tree) = p.access.as_deref_mut() {
                tree.click(label, [7, y, SIDE - 13, row_height]);
            }
            let x = if group || i == 0 { 13 } else { 23 };
            p.label(
                x,
                y,
                SIDE - x - 9,
                label,
                if chosen {
                    WHITE
                } else if group {
                    BLUE
                } else {
                    INK
                },
            );
        }
        let cols = self.columns(w);
        for (i, name) in HEADERS.iter().enumerate() {
            p.button(cols[i], 42, cols[i + 1] - cols[i], name);
            if i == self.filter.column {
                for dy in 0..4 {
                    let span = if self.filter.reverse { 3 - dy } else { dy };
                    p.rect(cols[i + 1] - 10 - span, 52 + dy, 2 * span + 1, 1, INK);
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
        for (r, &idx) in self.hits.iter().skip(self.scroll).take(rows).enumerate() {
            let y = TOP + r * row_height;
            let i = &self.data.items[idx];
            let chosen = self.selected.contains(&(self.scroll + r));
            if chosen {
                p.rect(SIDE, y, w - SIDE - 12, row_height, sel);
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
                    [SIDE, y, w - SIDE - 12, row_height],
                );
            }
            let duration = format!("{}:{:02}", s / 60, s % 60);
            for (j, text) in [&i.artist, &i.title, &i.album, &i.genre, &i.year, &duration]
                .into_iter()
                .enumerate()
            {
                p.sized_label(
                    if self.compact { 11. } else { 14. },
                    cols[j] + 6,
                    y,
                    cols[j + 1] - cols[j] - 9,
                    text,
                    if chosen { active } else { fg },
                );
            }
        }
        if self.hits.len() > rows {
            let len = h - FOOT - TOP;
            let thumb = (rows * len / self.hits.len()).max(12);
            p.rect(
                w - 11,
                TOP + (len - thumb) * self.scroll.min(self.hits.len() - rows)
                    / (self.hits.len() - rows),
                8,
                thumb,
                0x656565,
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
            p.button(SIDE + 102 * i, y, 98, s);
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
            INK,
        );
    }
}

#[test]
fn render_catalog() {
    let Some(font) = font() else { return };
    let canvas = Canvas::new(
        skin::load(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../YarixAmp/Resources/base-2.91.wsz"),
        )
        .unwrap(),
    );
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
    let b = Browser {
        hits: (0..data.items.len()).collect(),
        selected: [1].into(),
        data: Arc::new(data),
        ..Default::default()
    };
    for (w, h, dpi) in [(920, 510, 1), (740, 340, 2)] {
        let mut pixels = vec![0; w * h * dpi * dpi];
        b.render(
            &mut Paint {
                #[cfg(target_os = "macos")]
                access: None,
                font: &font,
                pixels: &mut pixels,
                width: w * dpi,
                dpi: dpi as f32,
            },
            w,
            h,
            &canvas,
        );
        assert!(pixels.contains(&BLUE));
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
