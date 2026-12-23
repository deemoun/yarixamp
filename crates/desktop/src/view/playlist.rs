use super::*;
use crate::editor::{Dialog, MENUS, menu_rect};
impl Canvas {
    pub(super) fn playlist(&mut self, s: &State, v: &View, w: usize, h: usize, clock: &str) {
        let skin = self.custom.as_ref().unwrap_or(&self.base);
        let color = |key: &str, default| skin.colors.get(key).copied().unwrap_or(default);
        let (bg, selected, normal, current) = (
            color("NORMALBG", 0),
            color("SELECTEDBG", 0xc6),
            color("NORMAL", 0xff00),
            color("CURRENT", 0xffffff),
        );
        let foot = h - 38;
        self.rect(0, 20, w, foot - 20, bg);
        let ed = &v.editor;
        let list = &ed.list;
        let first = v.scroll.row();
        let shift = v.scroll.offset(11);
        let area = v.playlist_area();
        for (row, top, _) in v.scroll.visible(area.clone(), 11, list.rows.len()) {
            let y = top + 2;
            let item = &list.rows[row];
            let selected_row = list.selected[row] != 0;
            let paper = if selected_row { selected } else { bg };
            let ink = if s.station.is_none() && item.id == s.current {
                current
            } else {
                normal
            };
            let duration = item.duration as usize;
            let time = if duration > 0 {
                format!("{:>3}:{:02}", duration / 60, duration % 60)
            } else {
                "  --:--".to_owned()
            };
            self.rect(13, y - 2, w - 34, 10, paper);
            let mut label = item.label();
            if v.display.underscores {
                label = label.replace('_', " ");
            }
            if v.display.spaces {
                label = label.replace("%20", " ");
            }
            if v.display.extensions
                && let Some(ext) = item.track.path.extension().and_then(|e| e.to_str())
                && !label
                    .to_lowercase()
                    .ends_with(&format!(".{}", ext.to_lowercase()))
            {
                label.push_str(&format!(" [{ext}]"));
            }
            if v.display.numbers {
                label = format!("{}. {label}", row + 1);
            }
            self.label(&label, 16, y, (w - 74) / 5, (paper, ink));
            self.label(&time, w - 54, y, 6, (paper, ink));
            if row == list.focus {
                self.rect(13, y - 1, 2, 8, ink);
            }
        }
        if let Some(mark) = ed.marker
            && (first..=first + v.rows()).contains(&mark)
        {
            self.rect(13, 21 + (mark - first) * 11 - shift, w - 34, 1, current);
        }
        // Clip the partially visible rows before painting the skin frame.
        if shift > 0 {
            self.rect(13, area.start - 11, w - 34, 11, bg);
            self.rect(13, area.end, w - 34, 11, bg);
        }
        for x in (0..w).step_by(25) {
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
        let max = v.max_scroll();
        if max > 0 {
            let offset = v.scroll.thumb(foot - 38, max);
            self.sprite("PL_SCROLL_THUMB", w - 15, 20 + offset);
        }
        self.sprite("PL_BOT_LEFT", 0, foot);
        for x in (125..w - 150).step_by(25) {
            self.sprite("PL_BOT_TILE", x, foot);
        }
        self.sprite("PL_BOT_RIGHT", w - 150, foot);
        let count = if ed.busy {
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
        if v.editor.list.rows.is_empty() {
            self.label("DROP MEDIA FILES HERE", 18, 25, 45, (bg, normal));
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
            match dialog {
                Dialog::Menu(n) => {
                    let (x, y) = menu_rect(*n, w, h);
                    self.rect(x - 1, y - 1, 128, MENUS[*n].len() * 12 + 2, 0xbdbdbd);
                    self.rect(x, y, 126, MENUS[*n].len() * 12, bg);
                    for (i, (label, _)) in MENUS[*n].iter().enumerate() {
                        self.label(label, x + 5, y + 3 + i * 12, 23, (bg, normal));
                    }
                }
                Dialog::Jump(query) => {
                    self.rect(24, 22, 227, 49, 0xc0c0c0);
                    self.label(
                        "JUMP TO TRACK   UP/DOWN MATCH   ESC CLOSE",
                        30,
                        26,
                        43,
                        (0xc0c0c0, 0),
                    );
                    self.label(&format!("{}_", text(query)), 30, 38, 43, (bg, normal));
                    let found = list
                        .find(query, list.focus, false)
                        .map(|i| list.rows[i].label())
                        .unwrap_or_else(|| "NO MATCH".into());
                    self.label(&found, 30, 47, 43, (selected, current));
                    self.label(
                        "PREV   NEXT    PLAY           CANCEL",
                        33,
                        60,
                        42,
                        (0xc0c0c0, 0),
                    );
                }
                #[cfg(not(target_os = "macos"))]
                Dialog::Tags {
                    title,
                    artist,
                    field,
                    replace,
                    ..
                } => {
                    self.rect(20, 23, 235, 71, 0xc0c0c0);
                    self.label(
                        "TRACK INFO    TAB FIELD   ESC CANCEL",
                        26,
                        28,
                        44,
                        (0xc0c0c0, 0),
                    );
                    for (i, (key, value)) in
                        [("TITLE", title), ("ARTIST", artist)].iter().enumerate()
                    {
                        let y = 43 + 15 * i;
                        self.label(key, 26, y, 6, (0xc0c0c0, 0));
                        let cursor = if i == *field { "_" } else { "" };
                        self.label(
                            &format!("{}{cursor}", text(value)),
                            65,
                            y,
                            36,
                            if i == *field && *replace {
                                (selected, current)
                            } else {
                                (bg, normal)
                            },
                        );
                    }
                    self.label(
                        "LIST ONLY        WRITE FILE        CANCEL",
                        30,
                        80,
                        43,
                        (0xc0c0c0, 0),
                    );
                }
            }
        }
    }
}
