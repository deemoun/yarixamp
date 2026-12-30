use super::*;
use crate::editor::Dialog;

pub(super) struct RowLabel {
    label: String,
    time: String,
    top: usize,
    ink: u32,
    clip: std::ops::Range<usize>,
}

impl RowLabel {
    pub(super) fn draw(
        self,
        paint: &mut crate::controls::Paint,
        w: usize,
        line: crate::controls::TextLine,
    ) {
        let size = line.size;
        let scaled = paint.font.as_scaled(size);
        let time = self.time.trim_start();
        let width = time
            .chars()
            .map(|c| scaled.h_advance(scaled.glyph_id(c)))
            .sum::<f32>()
            .ceil() as usize
            + 1;
        let width = width.min(w - 50);
        let x = w - 24 - width;
        let y = self.top;
        paint.clipped_label(
            line,
            [16, y, x - 21],
            &self.label,
            self.ink,
            self.clip.clone(),
        );
        paint.clipped_label(line, [x, y, width], time, self.ink, self.clip);
    }
}

impl Canvas {
    pub(super) fn playlist(
        &mut self,
        s: &State,
        v: &View,
        (w, h): (usize, usize),
        clock: &str,
        mut labels: Option<&mut Vec<RowLabel>>,
    ) {
        let t = self.theme;
        let (bg, selected, normal, current) = (t.bg, t.selected, t.ink, t.accent);
        let foot = h - 38;
        self.rect(0, 20, w, foot - 20, bg);
        let ed = &v.editor;
        let list = &ed.list;
        let online = s.station.is_some();
        let scroll = if online { v.stream_scroll } else { v.scroll };
        let count = if online {
            s.streams.len()
        } else {
            list.rows.len()
        };
        let first = scroll.row();
        let height = v.display.playlist_size;
        let font = crate::controls::music_font(v.display.playlist_font);
        let metrics = font
            .filter(|_| labels.is_none())
            .map(|f| crate::controls::TextLine::music(f, height, height));
        let shift = scroll.offset(height);
        let area = v.playlist_area();
        for (row, top, clip) in scroll.visible(area.clone(), height, count) {
            let (mut label, duration, selected_row, playing) = if online {
                let active = row == s.stream_index;
                (
                    if active {
                        s.title.clone()
                    } else {
                        s.streams[row].clone()
                    },
                    if active && s.podcast {
                        s.duration as usize
                    } else {
                        0
                    },
                    active,
                    active,
                )
            } else {
                let item = &list.rows[row];
                (
                    item.label(),
                    item.duration as usize,
                    list.selected[row] != 0,
                    ed.opening.as_ref().map_or(s.current, |v| v.0) == item.id,
                )
            };
            let paper = if selected_row { selected } else { bg };
            let ink = if playing {
                if selected_row {
                    t.selected_text
                } else {
                    current
                }
            } else if selected_row {
                t.selected_ink
            } else {
                normal
            };
            let time = if online && playing && !s.podcast && s.duration > 0. {
                if s.duration - s.position > 1.5 {
                    format!("-{}s", (s.duration - s.position).round() as usize)
                } else {
                    "LIVE".into()
                }
            } else if duration > 0 {
                format!("{:>3}:{:02}", duration / 60, duration % 60)
            } else {
                "  --:--".to_owned()
            };
            self.rect(13, top, w - 34, height - 1, paper);
            if v.display.underscores {
                label = label.replace('_', " ");
            }
            if v.display.spaces {
                label = label.replace("%20", " ");
            }
            if !online
                && v.display.extensions
                && let Some(ext) = list.rows[row]
                    .track
                    .path
                    .extension()
                    .and_then(|e| e.to_str())
                && !label
                    .to_lowercase()
                    .ends_with(&format!(".{}", ext.to_lowercase()))
            {
                label.push_str(&format!(" [{ext}]"));
            }
            if v.display.numbers {
                label = format!("{}. {label}", row + 1);
            }
            if let Some(font) = font {
                let line = RowLabel {
                    label,
                    time,
                    top,
                    ink,
                    clip,
                };
                if let Some(queue) = &mut labels {
                    queue.push(line);
                } else if let Some(metrics) = metrics {
                    line.draw(
                        &mut crate::controls::Paint {
                            theme: self.theme,
                            #[cfg(target_os = "macos")]
                            access: None,
                            font,
                            pixels: &mut self.pixels,
                            width: self.stride,
                            dpi: self.density as f32,
                        },
                        w,
                        metrics,
                    );
                }
            } else {
                let y = top + (height - 6) / 2;
                self.label(&label, 16, y, (w - 74) / 5, (paper, ink));
                self.label(&time, w - 54, y, 6, (paper, ink));
            }
            if !online && row == list.focus {
                self.rect(13, top + 1, 2, height - 3, ink);
            }
        }
        if !online
            && let Some(mark) = ed.marker
            && (first..=first + v.rows()).contains(&mark)
        {
            self.rect(
                13,
                area.start - 1 + (mark - first) * height - shift,
                w - 34,
                1,
                current,
            );
        }
        // Clip the partially visible rows before painting the skin frame.
        if shift > 0 {
            self.rect(13, area.start - height, w - 34, height, bg);
            self.rect(13, area.end, w - 34, height, bg);
        }
        if v.modern {
            self.modern_playlist(s, v, w, h, count);
        } else {
            for x in (0..w - 25).step_by(25) {
                self.sprite(
                    if v.display.dim && v.inactive[2] {
                        "PL_TOP_TILE"
                    } else {
                        "PL_TOP_TILE_S"
                    },
                    x,
                    0,
                );
            }
            self.sprite(
                if v.display.dim && v.inactive[2] {
                    "PL_TOP_LEFT"
                } else {
                    "PL_TOP_LEFT_S"
                },
                0,
                0,
            );
            self.sprite(
                if v.display.dim && v.inactive[2] {
                    "PL_TOP_TITLE"
                } else {
                    "PL_TOP_TITLE_S"
                },
                (w - 100) / 2,
                0,
            );
            self.sprite(
                if v.display.dim && v.inactive[2] {
                    "PL_TOP_RIGHT"
                } else {
                    "PL_TOP_RIGHT_S"
                },
                w - 25,
                0,
            );
            self.sprite("PL_CLOSE", w - 11, 3);
            self.sprite("PL_SHADE", w - 21, 3);
            for y in (20..foot).step_by(29) {
                self.sprite("PL_LEFT_TILE", 0, y);
                self.sprite("PL_RIGHT_TILE", w - 20, y);
            }
            let max = count.saturating_sub(v.rows());
            if max > 0 {
                let offset = scroll.thumb(foot - 38, max);
                self.sprite("PL_SCROLL_THUMB", w - 15, 20 + offset);
            }
            self.sprite("PL_BOT_LEFT", 0, foot);
            for x in (125..w - 150).step_by(25) {
                self.sprite("PL_BOT_TILE", x, foot);
            }
            self.sprite("PL_BOT_RIGHT", w - 150, foot);
        }
        if online {
            let speed = format!("SPEED {}X", s.sound.speed_percent as f32 / 100.);
            for (x, width, label) in [
                (10, 26, "ADD"),
                (
                    39,
                    84,
                    if s.can_set_stream_speed() {
                        speed.as_str()
                    } else {
                        "SPEED 1X"
                    },
                ),
                (w - 47, 26, "BACK"),
            ] {
                self.rect(x, foot + 8, width, 20, t.edge);
                self.rect(x + 1, foot + 9, width - 2, 18, t.face);
                self.label(
                    label,
                    x + (width - label.len() * 5) / 2,
                    foot + 15,
                    label.len(),
                    (t.face, t.label),
                );
            }
            if s.can_set_stream_speed() {
                for i in 0..3 {
                    self.rect(113 + i, foot + 17 + i, 5 - 2 * i, 1, t.label);
                }
            }
        }
        if !v.modern || online {
            let count = if online {
                if s.can_set_stream_speed() && s.stream_speed != s.sound.speed_percent {
                    format!("{}/{} LIVE 1X", s.stream_index + 1, count)
                } else {
                    format!("{}/{} STREAMS", s.stream_index + 1, count)
                }
            } else if ed.busy {
                "LOADING...".to_owned()
            } else {
                format!(
                    "{} / {} TRACKS",
                    list.selected.iter().filter(|&&x| x != 0).count(),
                    list.rows.len()
                )
            };
            self.text(&count, w - 143, foot + 10, 18, 0);
            self.text(clock, w - 83, foot + 24, 5, 0);
        }
        if !online && v.editor.list.rows.is_empty() {
            self.label(
                "DROP MEDIA FILES HERE",
                18,
                area.start + 3,
                45,
                (bg, normal),
            );
        }
        if online {
            return;
        }
        if let Some(dialog) = &ed.dialog {
            let text = |s: &str| {
                s.chars()
                    .rev()
                    .take(33)
                    .collect::<Vec<_>>()
                    .into_iter()
                    .rev()
                    .collect::<String>()
            };
            let caption = (t.face, t.accent);
            match dialog {
                Dialog::Menu(_) => {}
                Dialog::Jump(query) => {
                    self.rect(24, 22, 227, 49, t.face);
                    self.label(
                        "JUMP TO TRACK   UP/DOWN MATCH   ESC CLOSE",
                        30,
                        26,
                        43,
                        caption,
                    );
                    self.label(&format!("{}_", text(query)), 30, 38, 43, (t.bg, t.ink));
                    let found = list
                        .find(query, list.focus, false)
                        .map(|i| list.rows[i].label())
                        .unwrap_or_else(|| "NO MATCH".into());
                    self.label(&found, 30, 47, 43, (t.selected, t.selected_text));
                    self.label("PREV   NEXT    PLAY           CANCEL", 33, 60, 42, caption);
                }
            }
        }
    }
}
