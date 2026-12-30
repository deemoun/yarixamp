use super::*;
use crate::controls::{Paint, mix, readable};
use image::RgbImage;
use render::{FOOT, SIDE, TOP};
use std::{collections::HashMap, ops::Range};

pub(super) fn group(data: &Snapshot, hits: &mut Vec<usize>) -> Vec<Range<usize>> {
    let mut index = HashMap::new();
    let mut groups: Vec<Vec<usize>> = Vec::new();
    for n in hits.drain(..) {
        let i = &data.items[n];
        let key = if i.album.trim().is_empty() {
            (String::new(), folder(i).to_string_lossy().into_owned())
        } else {
            (i.album.to_lowercase(), i.artist.to_lowercase())
        };
        let pos = index.entry(key).or_insert_with(|| {
            groups.push(Vec::new());
            groups.len() - 1
        });
        groups[*pos].push(n);
    }
    groups
        .into_iter()
        .map(|mut group| {
            group.sort_by_key(|&n| data.items[n].track_number);
            let start = hits.len();
            hits.extend(group);
            start..hits.len()
        })
        .collect()
}

fn folder(i: &Item) -> &Path {
    Path::new(&i.url).parent().unwrap_or(Path::new(""))
}

fn decode(bytes: &[u8]) -> Option<RgbImage> {
    let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    limits.max_alloc = Some(64 << 20);
    reader.limits(limits);
    Some(
        reader
            .decode()
            .ok()?
            .resize_to_fill(320, 320, image::imageops::FilterType::Triangle)
            .to_rgb8(),
    )
}

fn cover(i: &Item) -> Option<RgbImage> {
    let path = Path::new(&i.url);
    path.is_file()
        .then(|| metadata::read_local(path, true))
        .flatten()
        .and_then(|m| decode(&m.cover))
        .or_else(|| decode(&yarixamp_core::tag_edit::folder_art(folder(i))?))
}

#[derive(Default)]
pub(super) struct Gallery {
    pub enabled: bool,
    pub albums: Vec<Range<usize>>,
    pub covers: HashMap<usize, Option<RgbImage>>,
    pub loading: bool,
}

pub(super) struct Grid {
    pub columns: usize,
    pub rows: usize,
    pub total: usize,
    width: usize,
    height: usize,
}

impl Grid {
    pub fn at(&self, x: usize, y: usize, first: usize) -> Option<usize> {
        let col = (x - SIDE) / self.width;
        let row = (y - TOP) / self.height;
        (col < self.columns && row < self.rows).then_some((row + first) * self.columns + col)
    }
    fn visible(&self, first: usize, count: usize) -> Range<usize> {
        first * self.columns..((first + self.rows) * self.columns).min(count)
    }
}

impl Browser {
    pub(super) fn grid(&self, w: usize, h: usize) -> Grid {
        let space = w - SIDE - 12;
        let available = h - TOP - FOOT;
        let columns = (space / 138).max(1);
        let width = space / columns;
        let rows = (available / (width + 22)).max(1);
        Grid {
            columns,
            rows,
            total: self.gallery.albums.len().div_ceil(columns),
            width,
            height: (available / rows).min(width + 50),
        }
    }
    pub(super) fn entries(&self) -> usize {
        if self.gallery.enabled {
            self.gallery.albums.len()
        } else {
            self.hits.len()
        }
    }
    pub(super) fn entry(&self, n: usize) -> Range<usize> {
        self.gallery.albums.get(n).cloned().unwrap_or(n..n + 1)
    }
    pub(super) fn request_covers(
        &mut self,
        grid: &Grid,
        proxy: &winit::event_loop::EventLoopProxy<Message>,
    ) {
        let gallery = &mut self.gallery;
        if !gallery.enabled || gallery.loading {
            return;
        }
        let visible = grid.visible(self.scroll.row(), gallery.albums.len());
        let keep = visible.start.saturating_sub(12)..visible.end + 12;
        gallery.covers.retain(|n, _| keep.contains(n));
        let pending: Vec<_> = visible
            .filter(|n| !gallery.covers.contains_key(n))
            .take(4)
            .map(|n| (n, self.hits[gallery.albums[n].start]))
            .collect();
        if pending.is_empty() {
            return;
        }
        gallery.loading = true;
        let (data, g, proxy) = (self.data.clone(), self.generation, proxy.clone());
        std::thread::spawn(move || {
            let images = pending
                .into_iter()
                .map(|(n, i)| (n, cover(&data.items[i])))
                .collect();
            let _ = proxy.send_event(Message::Library(Update::Covers(g, images)));
        });
    }

    pub(super) fn draw_albums(&self, p: &mut Paint, grid: &Grid) {
        let t = p.theme;
        let first = self.scroll.row();
        let size = self.text.size;
        for n in grid.visible(first, self.gallery.albums.len()) {
            let group = &self.gallery.albums[n];
            let item = &self.data.items[self.hits[group.start]];
            let title = if !item.album.is_empty() {
                &item.album
            } else if group.len() == 1 {
                &item.title
            } else {
                folder(item)
                    .file_name()
                    .and_then(|v| v.to_str())
                    .unwrap_or("Unknown album")
            };
            let artist = if item.artist.is_empty() {
                "Unknown artist"
            } else {
                &item.artist
            };
            #[cfg(target_os = "macos")]
            let detail = format!(
                "{} · {} {}",
                artist,
                group.len(),
                if group.len() == 1 { "track" } else { "tracks" }
            );
            let x = SIDE + n % grid.columns * grid.width + 3;
            let y = TOP + (n / grid.columns - first) * grid.height + 3;
            let w = grid.width - 6;
            let h = grid.height - 6;
            let chosen = self.selected.contains(&group.start);
            let bg = if chosen {
                t.selected
            } else {
                mix(t.bg, t.ink, 6)
            };
            let ink = readable(t.ink, bg);
            p.rounded([x, y, w, h], 6, bg);
            #[cfg(target_os = "macos")]
            if let Some(tree) = p.access.as_deref_mut() {
                tree.click(
                    &format!(
                        "{title}, {detail}{}",
                        if chosen { ", selected" } else { "" }
                    ),
                    [x, y, w, h],
                );
            }
            let compact = h < 106;
            let side = if compact {
                h - 12
            } else {
                (w - 14).min(h - size - 37)
            };
            let left = if compact { x + 6 } else { x + (w - side) / 2 };
            let top = y + 7;
            let art = self.gallery.covers.get(&n).and_then(Option::as_ref);
            draw_cover(p, left, top, side, art, title);
            let tx = if compact { left + side + 5 } else { x + 7 };
            let ty = if compact { y + 2 } else { top + side + 1 };
            p.sized_label(size as f32, tx, ty, x + w - tx - 5, title, ink);
            let sub = ty + size + 2;
            let mut right = x + w - 6;
            if !compact {
                let count = group.len().to_string();
                let badge = count.len() * 7 + 9;
                right -= badge;
                let fill = mix(bg, ink, 13);
                p.rounded([right, sub + 2, badge, 15], 5, fill);
                p.sized_label(12., right + 5, sub, badge - 5, &count, readable(ink, fill));
                right -= 4;
            }
            p.sized_label(
                13.,
                tx,
                sub,
                right - tx,
                artist,
                readable(mix(bg, ink, 76), bg),
            );
        }
    }
}

fn draw_cover(p: &mut Paint, x: usize, y: usize, side: usize, art: Option<&RgbImage>, title: &str) {
    let left = p.px(x);
    let top = p.px(y);
    let width = p.px(x + side) - left;
    let height = p.px(y + side) - top;
    let colors = [0x416cb0, 0x9b476e, 0x27776f, 0xb35b38, 0x6953af, 0x356789];
    let color = colors[title.bytes().map(usize::from).sum::<usize>() % colors.len()];
    for row in 0..height {
        let start = (top + row) * p.width + left;
        for (col, pixel) in p.pixels[start..start + width].iter_mut().enumerate() {
            *pixel = if let Some(image) = art {
                let [r, g, b] = image
                    .get_pixel(
                        (col * image.width() as usize / width) as u32,
                        (row * image.height() as usize / height) as u32,
                    )
                    .0;
                u32::from_be_bytes([0, r, g, b])
            } else {
                // A vinyl sleeve for albums without local artwork.
                let dx = (col as f32 + 0.5) * 100. / width as f32 - 50.;
                let dy = (row as f32 + 0.5) * 100. / height as f32 - 50.;
                match (dx * dx + dy * dy) as usize {
                    0..=4 => 0xf5f3df,
                    5..=169 => color,
                    170..=324 | 401..=729 | 842..=1156 | 1297..=1681 => 0x101420,
                    325..=400 | 730..=841 | 1157..=1296 => 0x222737,
                    _ => mix(color, 0x101420, ((row + col) * 40 / width) as u32),
                }
            };
        }
    }
}

#[test]
fn local_art_and_album_order() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let path = temp.path().join("song.flac");
    std::fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/fixtures/tone.flac"),
        &path,
    )?;
    let mut data = Snapshot::default();
    for (artist, album, number) in [
        ("A", "Record", 2),
        ("B", "Record", 1),
        ("A", "Record", 1),
        ("A", "", 1),
        ("B", "", 2),
    ] {
        let mut item = read_item(&scan::File {
            path: text(&path)?,
            modified: None,
            changed: true,
        })
        .unwrap();
        item.artist = artist.into();
        item.album = album.into();
        item.track_number = number;
        data.items.push(item);
    }
    let mut hits = vec![0, 1, 2, 3, 4];
    assert_eq!(group(&data, &mut hits), [0..2, 2..3, 3..5]);
    assert_eq!(hits, [2, 0, 1, 3, 4]);
    let item = &data.items[0];
    let jpg = temp.path().join("Folder.jpg");
    std::fs::write(&jpg, b"broken")?;
    assert!(cover(item).is_none());
    RgbImage::from_pixel(32, 32, image::Rgb([255, 0, 0])).save(&jpg)?;
    assert!(cover(item).unwrap()[(0, 0)][0] > 240);
    let mut png = std::io::Cursor::new(Vec::new());
    RgbImage::from_pixel(32, 32, image::Rgb([0, 255, 0]))
        .write_to(&mut png, image::ImageFormat::Png)?;
    let mut edit = yarixamp_core::tag_edit::Edit::open(&path)?;
    edit.artwork = Some(png.into_inner());
    edit.save(|tmp| {
        assert!(!metadata::read_local(tmp, true).unwrap().cover.is_empty());
        Ok(())
    })?;
    assert_eq!(cover(item).unwrap()[(0, 0)][1], 255);
    Ok(())
}
