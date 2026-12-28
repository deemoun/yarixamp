//! Desktop coordinates in macOS points or physical pixels elsewhere. Skin coordinates are local to each window.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    fn right(self) -> i32 {
        self.x + self.w
    }
    fn bottom(self) -> i32 {
        self.y + self.h
    }
    fn gaps(self, b: Self) -> (i32, i32) {
        (
            self.x.max(b.x) - self.right().min(b.right()),
            self.y.max(b.y) - self.bottom().min(b.bottom()),
        )
    }
    fn touches(self, b: Self) -> bool {
        let (x, y) = self.gaps(b);
        (x == 0 && y < 0) || (y == 0 && x < 0)
    }
}

pub type Frames = [Option<Rect>; 3];

/// The player carries every visible skin panel, even across gaps.
pub fn drag(
    start: Frames,
    index: usize,
    delta: (i32, i32),
    threshold: i32,
    screen: Option<Rect>,
) -> Frames {
    let moves = |i| index == 0 || i == index;
    let mut result = start;
    let mut snap = [None::<i32>; 2];
    let mut edge = [None::<i32>; 2];
    let consider = |slot: &mut Option<i32>, d: i32| {
        if d.abs() <= threshold && slot.is_none_or(|old| d.abs() < old.abs()) {
            *slot = Some(d);
        }
    };
    for (i, a) in result.iter_mut().enumerate() {
        let Some(a) = a else { continue };
        if !moves(i) {
            continue;
        }
        a.x += delta.0;
        a.y += delta.1;
        if let Some(s) = screen {
            if a.y < s.bottom() && a.bottom() > s.y {
                consider(&mut edge[0], s.x - a.x);
                consider(&mut edge[0], s.right() - a.right());
            }
            if a.x < s.right() && a.right() > s.x {
                consider(&mut edge[1], s.y - a.y);
                consider(&mut edge[1], s.bottom() - a.bottom());
            }
        }
        for (j, b) in start.iter().enumerate() {
            let Some(b) = b else { continue };
            if moves(j) {
                continue;
            }
            let (gx, gy) = a.gaps(*b);
            if gy <= threshold {
                for x in [b.x, b.right()] {
                    consider(&mut snap[0], x - a.x);
                    consider(&mut snap[0], x - a.right());
                }
            }
            if gx <= threshold {
                for y in [b.y, b.bottom()] {
                    consider(&mut snap[1], y - a.y);
                    consider(&mut snap[1], y - a.bottom());
                }
            }
        }
    }
    // A nearby screen edge must not pull an auxiliary panel off a player seam.
    for (i, a) in result.iter_mut().enumerate() {
        if moves(i)
            && let Some(a) = a
        {
            a.x += snap[0].or(edge[0]).unwrap_or(0);
            a.y += snap[1].or(edge[1]).unwrap_or(0);
        }
    }
    result
}

/// Open the Modern drawer below the transport, moving only an attached playlist.
pub fn drawer(mut frames: Frames, old: Option<Rect>) -> Frames {
    let Some(main) = frames[0] else { return frames };
    let mut seam = main.bottom();
    if let Some(eq) = &mut frames[1] {
        eq.x = main.x;
        eq.y = seam;
        seam = eq.bottom();
    }
    if let Some(list) = &mut frames[2]
        && list.x == main.x
        && (list.y == main.bottom()
            || old.is_some_and(|eq| eq.x == list.x && list.y == eq.bottom()))
    {
        list.y = seam;
    }
    frames
}

#[test]
fn modern_drawer_keeps_playlist_seam() {
    let r = |y, h| {
        Some(Rect {
            x: -440,
            y,
            w: 443,
            h,
        })
    };
    let start = [r(30, 205), r(800, 145), r(235, 350)];
    let mut opened = drawer(start, None);
    assert_eq!(opened, [start[0], r(235, 145), r(380, 350)]);
    let old = opened[1].take();
    assert_eq!(drawer(opened, old)[2], start[2]);
    opened[2] = r(700, 350);
    assert_eq!(drawer(opened, old)[2], opened[2]);
}

/// Rebuild connected components from their original seams after zoom or shade.
pub fn reflow(old: Frames, mut new: Frames) -> Frames {
    let mut placed = [false; 3];
    for root in 0..3 {
        if placed[root] {
            continue;
        }
        placed[root] = true;
        for _ in 0..2 {
            for i in 0..3 {
                let (Some(a), Some(anchor)) = (old[i], new[i]) else {
                    continue;
                };
                if !placed[i] {
                    continue;
                }
                for j in 0..3 {
                    let (Some(b), Some(target)) = (old[j], &mut new[j]) else {
                        continue;
                    };
                    if placed[j] || !a.touches(b) {
                        continue;
                    }
                    placed[j] = true;
                    target.x = anchor.x
                        + if b.x == a.right() {
                            anchor.w
                        } else if b.right() == a.x {
                            -target.w
                        } else if b.x == a.x {
                            0
                        } else if b.right() == a.right() {
                            anchor.w - target.w
                        } else {
                            b.x - a.x
                        };
                    target.y = anchor.y
                        + if b.y == a.bottom() {
                            anchor.h
                        } else if b.bottom() == a.y {
                            -target.h
                        } else if b.y == a.y {
                            0
                        } else if b.bottom() == a.bottom() {
                            anchor.h - target.h
                        } else {
                            b.y - a.y
                        };
                }
            }
        }
    }
    // A panel can share one seam with the player and another with its sibling.
    for i in 0..2 {
        let (Some(a), Some(anchor)) = (old[i], new[i]) else {
            continue;
        };
        for j in i + 1..3 {
            if let (Some(b), Some(target)) = (old[j], &mut new[j])
                && a.touches(b)
            {
                if a.right() == b.x {
                    target.x = anchor.right();
                }
                if b.right() == a.x {
                    target.x = anchor.x - target.w;
                }
                if a.bottom() == b.y {
                    target.y = anchor.bottom();
                }
                if b.bottom() == a.y {
                    target.y = anchor.y - target.h;
                }
            }
        }
    }
    new
}

#[test]
fn dock_detach_move_and_fold() {
    let r = |x, y| {
        Some(Rect {
            x,
            y,
            w: 275,
            h: 116,
        })
    };
    let start = [r(0, 0), r(0, 116), r(0, 232)];
    let moved = drag(start, 0, (-300, 16), 10, None);
    assert_eq!(moved, [r(-300, 16), r(-300, 132), r(-300, 248)]);
    let away = drag(start, 2, (40, 25), 10, None);
    assert_eq!(away, [r(0, 0), r(0, 116), r(40, 257)]);
    assert_eq!(
        drag(away, 0, (30, 20), 10, None),
        [r(30, 20), r(30, 136), r(70, 277)]
    );
    assert_eq!(
        drag([r(0, 0), None, r(0, 232)], 0, (30, 20), 10, None),
        [r(30, 20), None, r(30, 252)]
    );
    assert_eq!(drag(away, 2, (-37, -21), 10, None), start);
    let mut folded = start;
    folded[0].as_mut().unwrap().h = 14;
    let result = reflow(start, folded);
    assert_eq!(result[2], r(0, 130));
    assert_eq!(reflow(result, start), start);
    assert_eq!(
        drag([r(0, 0), None, r(500, 0)], 2, (-218, 2), 10, None)[2],
        r(275, 0)
    );
}

#[test]
fn zoom_and_screen_edges() {
    let frame = |x, y, w, h| Some(Rect { x, y, w, h });
    let old = [
        frame(-550, 100, 275, 116),
        frame(-275, 100, 275, 116),
        frame(-275, 216, 325, 145),
    ];
    let scaled = old.map(|r| {
        r.map(|r| Rect {
            w: r.w * 2,
            h: r.h * 2,
            ..r
        })
    });
    let new = reflow(old, scaled);
    assert_eq!(new[1], frame(0, 100, 550, 232));
    assert_eq!(new[2], frame(0, 332, 650, 290));
    let screen = frame(-1280, 0, 1280, 960);
    assert_eq!(
        drag(old, 0, (-723, -96), 10, screen)[0],
        frame(-1280, 0, 275, 116)
    );
}

/// Keep a usable piece of the title bar accessible after a display disappears.
pub fn recover(frames: Frames, screens: &[Rect]) -> Frames {
    let reachable = |f: Rect| {
        screens.iter().any(|s| {
            f.x.max(s.x) + 48 <= f.right().min(s.right()) && f.y >= s.y && f.y + 14 <= s.bottom()
        })
    };
    let closest = |f: Rect| {
        screens.iter().min_by_key(|s| {
            f.x.abs_diff(f.x.clamp(s.x, s.right()))
                .saturating_add(f.y.abs_diff(f.y.clamp(s.y, s.bottom())))
        })
    };
    // Preserve spacing when the entire player was on a disconnected display.
    if !frames.into_iter().flatten().any(reachable)
        && let Some(anchor) = frames[0]
        && let Some(s) = closest(anchor)
    {
        let mut left = anchor.x;
        let mut top = anchor.y;
        let mut right = anchor.right();
        let mut bottom = anchor.bottom();
        for f in frames.into_iter().flatten() {
            left = left.min(f.x);
            top = top.min(f.y);
            right = right.max(f.right());
            bottom = bottom.max(f.bottom());
        }
        if right - left <= s.w && bottom - top <= s.h {
            let dx = 0.clamp(s.x - left, s.right() - right);
            let dy = 0.clamp(s.y - top, s.bottom() - bottom);
            return drag(frames, 0, (dx, dy), 0, None);
        }
    }
    let mut result = frames;
    for (i, frame) in frames.iter().enumerate() {
        let Some(mut f) = *frame else { continue };
        if reachable(f) {
            continue;
        }
        let Some(s) = closest(f) else {
            continue;
        };
        f.x = f.x.clamp(s.x, (s.right() - f.w).max(s.x));
        f.y = f.y.clamp(s.y, (s.bottom() - f.h).max(s.y));
        let others = || {
            result
                .iter()
                .enumerate()
                .filter_map(|(j, r)| if i == j { None } else { *r })
        };
        let free = |r: Rect| {
            !others().any(|a| {
                let (dx, dy) = r.gaps(a);
                dx < 0 && dy < 0
            })
        };
        if !free(f) {
            for anchor in others() {
                if let Some(candidate) = [
                    Rect {
                        x: anchor.x,
                        y: anchor.bottom(),
                        ..f
                    },
                    Rect {
                        x: anchor.right(),
                        y: anchor.y,
                        ..f
                    },
                    Rect {
                        x: anchor.x - f.w,
                        y: anchor.y,
                        ..f
                    },
                    Rect {
                        x: anchor.x,
                        y: anchor.y - f.h,
                        ..f
                    },
                ]
                .into_iter()
                .find(|r| {
                    r.x >= s.x
                        && r.y >= s.y
                        && r.right() <= s.right()
                        && r.bottom() <= s.bottom()
                        && free(*r)
                }) {
                    f = candidate;
                    break;
                }
            }
        }
        result[i] = Some(f);
    }
    result
}

#[test]
fn mixed_dpi_and_monitor_removal() {
    let panel = |x, y, w, h| Some(Rect { x, y, w, h });
    let screens = [
        Rect {
            x: -1920,
            y: -60,
            w: 1920,
            h: 1080,
        },
        Rect {
            x: 0,
            y: 0,
            w: 1600,
            h: 900,
        },
    ];
    let start = [
        panel(-550, 40, 550, 232),
        panel(0, 40, 275, 116),
        panel(0, 156, 275, 116),
    ];
    assert_eq!(recover(start, &screens), start);
    let mut scaled = start;
    scaled[1] = panel(0, 40, 413, 174);
    let adjusted = reflow(start, scaled);
    assert_eq!(adjusted[2], panel(0, 214, 275, 116));
    let recovered = recover(start, &screens[..1]);
    assert_eq!(recovered[0], start[0]);
    assert_eq!(recovered[1], panel(-550, 272, 275, 116));
    assert_ne!(recovered[1], recovered[2]);
    assert!(recovered.iter().flatten().all(|w| w.right() <= 0));
    assert_eq!(recover(start, &[]), start);
    let docked = [
        panel(-1110, 14, 413, 174),
        panel(-697, 14, 413, 174),
        panel(-1110, 188, 826, 550),
    ];
    assert_eq!(
        recover(docked, &screens[1..]),
        [
            panel(0, 14, 413, 174),
            panel(413, 14, 413, 174),
            panel(0, 188, 826, 550)
        ]
    );
    let split = [
        panel(160, 160, 413, 174),
        panel(3, -450, 413, 174),
        panel(-605, 5, 413, 174),
    ];
    assert_eq!(drag(split, 0, (0, 0), 10, Some(screens[1])), split);
}

#[test]
fn drag_across_gap_and_release_above_work_area() {
    let screens = [
        Rect {
            x: -1600,
            y: -200,
            w: 1440,
            h: 900,
        },
        Rect {
            x: 0,
            y: 30,
            w: 1920,
            h: 1000,
        },
    ];
    let start = [
        Some(Rect {
            x: 100,
            y: 100,
            w: 550,
            h: 232,
        }),
        Some(Rect {
            x: 100,
            y: 332,
            w: 550,
            h: 232,
        }),
        None,
    ];
    let moved = drag(start, 0, (-1100, -170), 20, Some(screens[0]));
    assert_eq!(moved[0].unwrap().x, -1000);
    assert_eq!(moved[1].unwrap().y, 162);
    assert_eq!(recover(moved, &screens), moved);
    let lost = drag(start, 0, (-170, -230), 20, None);
    let saved = recover(lost, &screens);
    assert_ne!(lost, saved);
    assert_eq!(recover(saved, &screens), saved);
}

#[test]
fn panel_seam_wins_over_nearby_monitor_edge() {
    for dpi in [1., 1.25, 1.5, 2.] {
        let scale = |n: i32| (n as f64 * 1.5 * dpi).round() as i32;
        let screen = Some(Rect {
            x: -1920,
            y: 0,
            w: 1920,
            h: 1080,
        });
        let main = Rect {
            x: -1920 + scale(6),
            y: 100,
            w: scale(275),
            h: scale(116),
        };
        let eq = Rect {
            x: -1920,
            y: main.bottom() + scale(4),
            ..main
        };
        let start = [Some(main), Some(eq), None];
        let docked = drag(start, 1, (0, 0), scale(10), screen);
        assert_eq!(
            docked[1],
            Some(Rect {
                x: main.x,
                y: main.bottom(),
                ..eq
            })
        );
        assert_eq!(drag(start, 1, (0, 0), 0, screen), start);
        let moved = drag(docked, 0, (100, 20), scale(10), screen);
        assert!(moved[1].unwrap().touches(moved[0].unwrap()));
    }
}

/// Round shared boundaries once, including at fractional output scales.
pub fn stack(sizes: [(f64, f64); 3], width: u32, height: u32) -> Frames {
    let widest = sizes.iter().map(|s| s.0).fold(0., f64::max);
    let total = sizes.iter().map(|s| s.1).sum::<f64>();
    let mut y = 0;
    let mut cumulative = 0.;
    sizes.map(|(w, h)| {
        if h == 0. {
            return None;
        }
        cumulative += h;
        let bottom = (cumulative / total * height as f64).round() as i32;
        let rect = Rect {
            x: 0,
            y,
            w: (w / widest * width as f64).round() as i32,
            h: bottom - y,
        };
        y = bottom;
        Some(rect)
    })
}

#[test]
fn fractional_stack_has_no_gaps() {
    for height in [435, 653, 871, 1044] {
        let [Some(main), Some(eq), Some(list)] =
            stack([(412.5, 174.), (275., 14.), (600., 348.)], 750, height)
        else {
            panic!()
        };
        assert_eq!(main.bottom(), eq.y);
        assert_eq!(eq.bottom(), list.y);
        assert_eq!(list.bottom(), height as i32);
        assert_eq!((main.w, eq.w, list.w), (516, 344, 750));
    }
    let frames = stack([(275., 116.), (0., 0.), (275., 116.)], 413, 349);
    assert_eq!(frames[1], None);
    assert_eq!(frames[2].unwrap().y, 175);
}

/// Rebuild from the mouse-down seams even when each panel gets its DPI event separately.
pub fn drag_dpi(start: Frames, index: usize, sizes: [(i32, i32); 3], cursor: (f64, f64)) -> Frames {
    let mut next = start;
    for (frame, (w, h)) in next.iter_mut().zip(sizes) {
        if let Some(r) = frame {
            r.w = w;
            r.h = h;
        }
    }
    if index == 0 {
        next = reflow(start, next);
    }
    if let (Some(old), Some(new)) = (start[index], next[index]) {
        let adjust = |pointer: f64, origin: i32, before: i32, after: i32| {
            ((pointer - origin as f64) * (1. - after as f64 / before.max(1) as f64)).round() as i32
        };
        let dx = adjust(cursor.0, old.x, old.w, new.w);
        let dy = adjust(cursor.1, old.y, old.h, new.h);
        for (i, r) in next.iter_mut().enumerate() {
            if (index == 0 || i == index)
                && let Some(r) = r
            {
                r.x += dx;
                r.y += dy;
            }
        }
    }
    next
}

#[test]
fn dpi_events_during_drag_preserve_pointer_and_seams() {
    let start = [0, 116, 232].map(|y| {
        Some(Rect {
            x: -275,
            y,
            w: 275,
            h: 116,
        })
    });
    for sizes in [
        [(413, 174), (275, 116), (275, 116)],
        [(413, 174), (413, 174), (275, 116)],
        [(413, 174); 3],
    ] {
        let frames = drag_dpi(start, 0, sizes, (-175., 8.));
        let [Some(main), Some(eq), Some(list)] = drag(frames, 0, (400, 20), 0, None) else {
            panic!()
        };
        assert_eq!((main.x, main.y), (75, 16));
        assert_eq!(eq.y, main.bottom());
        assert_eq!(list.y, eq.bottom());
    }
    let detached = drag_dpi(
        start,
        1,
        [(275, 116), (550, 232), (275, 116)],
        (-175., 124.),
    );
    assert_eq!((detached[0], detached[2]), (start[0], start[2]));
}
