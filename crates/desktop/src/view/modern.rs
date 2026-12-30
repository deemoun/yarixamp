//! Native coordinates for the Winamp Modern player, configuration drawer and playlist.
use super::*;
use crate::audio::Visual;

const TRANSPORT: [&str; 6] = ["previous", "play", "pause", "stop", "next", "eject"];
pub(crate) const NORMAL: [(usize, usize, usize, usize); 6] = [
    (4, 128, 30, 26),
    (34, 128, 30, 29),
    (64, 128, 30, 29),
    (94, 128, 30, 29),
    (124, 128, 30, 26),
    (268, 110, 19, 13),
];
pub(crate) const SHADE: [(usize, usize, usize, usize); 6] = [
    (29, 6, 14, 13),
    (49, 4, 17, 17),
    (71, 4, 17, 17),
    (93, 4, 17, 17),
    (116, 6, 14, 13),
    (229, 10, 14, 9),
];
pub(crate) const BANDS: [usize; 11] = [99, 151, 169, 187, 205, 223, 241, 259, 277, 295, 313];
#[derive(Debug, PartialEq, Copy, Clone)]
pub(crate) enum Heading {
    File,
    Play,
    Options,
    View,
    Help,
    Playlist,
    Sort,
}

const MAIN_MENU: [(&str, usize, Heading); 5] = [
    ("file", 31, Heading::File),
    ("play", 35, Heading::Play),
    ("options", 51, Heading::Options),
    ("view", 38, Heading::View),
    ("help", 37, Heading::Help),
];
const LIST_MENU: [(&str, usize, Heading); 4] = [
    ("file", 31, Heading::File),
    ("playlist", 47, Heading::Playlist),
    ("sort", 34, Heading::Sort),
    ("help", 37, Heading::Help),
];
const LIST_BUTTONS: [(&str, usize, usize); 4] = [
    ("add", 5, 46),
    ("rem", 51, 47),
    ("sel", 98, 41),
    ("misc", 139, 48),
];

impl Canvas {
    pub(crate) fn modern(&self) -> bool {
        self.skin().images.contains_key("player.main.left")
    }

    fn part(&mut self, id: &str, x: usize, y: usize) {
        self.stretch(id, x, y, 0, 0);
    }

    // Tile the original strips and composite translucent edges over the current layer.
    fn stretch(&mut self, id: &str, x: usize, y: usize, w: usize, h: usize) {
        self.region(id, x, y, w, h, (0, 0));
    }

    fn region(
        &mut self,
        id: &str,
        x: usize,
        y: usize,
        w: usize,
        h: usize,
        (sx, sy): (usize, usize),
    ) {
        let skin = self.custom.as_ref().unwrap_or(&self.base);
        let tint = if self.modern_theme == 0 {
            None
        } else {
            skin.modern_themes
                .get(self.modern_theme)
                .zip(skin.gamma_groups.get(id))
        };
        let Some(img) = skin.images.get(id) else {
            return;
        };
        let (iw, ih) = (img.width() as usize, img.height() as usize);
        let w = if w == 0 { iw } else { w };
        let h = if h == 0 { ih } else { h };
        for j in 0..h.min((self.pixels.len() / self.stride).saturating_sub(y)) {
            let row = (y + j) * self.stride + x;
            for i in 0..w.min(self.stride.saturating_sub(x)) {
                let [r, g, b, a] = img
                    .get_pixel(((sx + i) % iw) as u32, ((sy + j) % ih) as u32)
                    .0;
                let [r, g, b] = tint.map_or([r, g, b], |(t, gamma)| t.tint(gamma, [r, g, b]));
                let c = u32::from_be_bytes([0, r, g, b]);
                let dest = &mut self.pixels[row + i];
                *dest = match a {
                    0 => *dest,
                    255 => c,
                    _ => crate::controls::mix(*dest, c, u32::from(a) * 100 / 255),
                };
            }
        }
    }

    fn title_bar(&mut self, w: usize, p: Panel) {
        self.rect(0, 0, w, 18, 0x293955);
        self.part("wasabi.frame.top.left", 0, 0);
        self.stretch("wasabi.frame.top", 10, 0, w - 20, 18);
        self.part("wasabi.frame.top.right", w - 10, 0);
        let title = match p {
            Panel::Main => "WINAMP",
            Panel::Eq => "EQUALIZER",
            Panel::Playlist => "PLAYLIST EDITOR",
        };
        let left = (w - title.len() * 5) / 2;
        for y in [5, 11] {
            self.rect(24, y, left - 30, 1, 0xa0a9bb);
            self.rect(w - left + 6, y, left - 54, 1, 0xa0a9bb);
        }
        self.label(title, left, 6, title.len(), (0x273652, 0xffffff));
        self.part("wasabi.button.sysmenu", 6, 4);
        for (key, x) in [("exit", 17), ("winshade", 29), ("minimize", 41)] {
            if x != 41 || p == Panel::Main {
                self.part(&format!("wasabi.button.{key}"), w - x, 4);
            }
        }
    }

    fn menu_bar(&mut self, w: usize, p: Panel) {
        self.title_bar(w, p);
        self.rect(0, 18, w, 17, 0xe4e6eb);
        self.part("wasabi.menubar.left", 0, 18);
        self.stretch("wasabi.menubar.center", 5, 18, w - 50, 17);
        self.part("wasabi.menubar.right", w - 45, 18);
        let mut x = 5;
        for &(name, width, _) in menus(p) {
            self.part(&format!("button.menu.{name}"), x, 18);
            x += width;
        }
    }

    fn transport_buttons(&mut self, v: &View, shade: bool) {
        let group = if shade { "shade" } else { "player" };
        for (i, (x, y, _, _)) in (if shade { SHADE } else { NORMAL }).into_iter().enumerate() {
            let id = format!("{group}.button.{}", TRANSPORT[i]);
            if !shade && i < 5 {
                self.part(&format!("{id}.bg"), x, y);
            }
            if v.pressed == Some(i) {
                self.part(&format!("{id}.pressed"), x, y)
            } else {
                self.part(&id, x, y)
            }
        }
    }

    pub(super) fn modern_shade(&mut self, s: &State, v: &View, p: Panel, w: usize) {
        self.rect(0, 0, w, 25, 0x8993a0);
        if p == Panel::Playlist {
            self.part("shade.pl.bg.left", 0, 0);
            self.stretch("shade.pl.bg.center", 30, 0, w - 104, 25);
            self.part("shade.pl.bg.right", w - 74, 0);
            self.part("shade.pl.display.left", 23, 4);
            self.stretch("shade.pl.display.center", 33, 4, w - 105, 14);
            self.part("shade.pl.display.right", w - 72, 4);
            self.part("shade.pl.button.list", w - 59, 5);
            for (id, x) in [("sysmenu", 6), ("winshade", w - 29), ("close", w - 17)] {
                self.part(&format!("shade.button.{id}"), x, 4);
            }
            self.label(
                Self::title(s, v),
                30,
                8,
                (w - 101) / 5,
                (0x223458, 0xffffff),
            );
            if s.duration > 0. {
                self.part(
                    "shade.pl.seek",
                    22 + ((w - 111) as f64 * (v.position(s) / s.duration).clamp(0., 1.)) as usize,
                    15,
                );
            }
            return;
        }
        if p != Panel::Main {
            self.title_bar(w, p);
            return;
        }
        self.part("shade.bg.left", 0, 0);
        self.part("shade.bg.center", 303, 0);
        self.part("shade.bg.right", 305, 0);
        self.part("shade.bg.overlay", 128, 5);
        self.transport_buttons(v, true);
        self.part("shade.button.sysmenu", 6, 4);
        self.part(
            "shade.button.volume",
            164 + (40. * s.volume).round() as usize,
            12,
        );
        self.part(
            if s.volume == 0. {
                "shade.button.mute.on"
            } else {
                "shade.button.mute.off"
            },
            148,
            8,
        );
        self.part(
            if v.visible[2] {
                "shade.button.pl.active"
            } else {
                "shade.button.pl"
            },
            249,
            10,
        );
        self.part("shade.button.ml", 267, 10);
        for (id, x) in [("minimize", 313), ("winshade", 325), ("exit", 337)] {
            self.part(&format!("wasabi.button.{id}"), x, 4);
        }
    }

    pub(super) fn modern_player(&mut self, s: &State, v: &View, clock: &str, defer: bool) {
        self.pixels.fill(0x9098aa);
        self.menu_bar(354, Panel::Main);
        self.part("player.main.left", 0, 35);
        self.stretch("player.main.center", 180, 35, 84, 126);
        self.part("player.main.right", 264, 35);
        self.part("player.main.bg2.left", 138, 130);
        self.stretch("player.main.bg2.center", 198, 130, 66, 31);
        self.part("player.main.bg2.right", 264, 130);
        for prefix in ["player.display.bg", "player.display"] {
            self.part(&format!("{prefix}.left"), 5, 38);
            self.stretch(&format!("{prefix}.center"), 65, 38, 185, 67);
            self.part(&format!("{prefix}.right"), 250, 38);
        }

        let status = match s.status {
            Status::Playing => "play",
            Status::Paused => "pause",
            Status::Stopped => "stop",
        };
        self.part(&format!("player.status.{status}"), 24, 53);
        for (i, c) in clock.bytes().take(6).enumerate() {
            let x = 33 + i * 11;
            if c == b':' {
                for y in [60, 67] {
                    self.rect(x + 4, y, 2, 2, 0xffffff);
                }
            } else if c.is_ascii_digit() {
                self.region(
                    "bitmapfont.player.bignum",
                    x,
                    54,
                    13,
                    20,
                    ((c - b'0') as usize * 13, 20),
                );
            }
        }
        if v.remaining && (s.station.is_none() || s.podcast) {
            self.rect(31, 64, 4, 1, 0xffffff);
        }
        for (name, x, n) in [
            ("kbps", 101, s.bitrate as usize),
            ("khz", 151, s.rate as usize),
        ] {
            self.part(&format!("player.songinfo.{name}"), x, 55);
            if n > 0 {
                self.label(
                    &format!("{:3}", n.min(999)),
                    x + 23,
                    56,
                    3,
                    (0x263c69, 0xffffff),
                );
            }
        }
        self.part(
            match s.channels {
                1 => "player.songinfo.mono",
                2.. => "player.songinfo.stereo",
                _ => "player.songinfo.stereomono",
            },
            101,
            65,
        );
        self.part(
            if s.eq {
                "player.songinfo.eq.on"
            } else {
                "player.songinfo.eq.off"
            },
            194,
            55,
        );
        self.part("player.visualization.background", 211, 50);
        if s.status != Status::Stopped {
            match s.sound.visual {
                Visual::Off => {}
                Visual::Waveform => {
                    for (i, a) in s.wave.iter().enumerate() {
                        self.rect(
                            216 + i,
                            (66. + a.clamp(-1., 1.) * 11.) as usize,
                            1,
                            1,
                            0xffffff,
                        );
                    }
                }
                _ => {
                    for (i, a) in s.bars.iter().enumerate() {
                        let h = (a.clamp(0., 1.) * 24.) as usize;
                        self.rect(216 + i * 4, 78 - h, 3, h, 0xc6eaff);
                        if v.display.peaks {
                            self.rect(
                                216 + i * 4,
                                77 - (s.peaks[i].clamp(0., 1.) * 24.) as usize,
                                3,
                                1,
                                0xffffff,
                            );
                        }
                    }
                }
            }
        }
        self.part("player.visualization.overlay", 211, 50);
        self.part("player.display.left.overlay", 5, 38);
        self.part("player.display.right.overlay", 289, 38);
        for (key, y, led, on) in [
            ("repeat", 53, 177, s.repeat),
            ("shuffle", 76, 192, s.shuffle),
        ] {
            self.part(
                &format!("player.songinfo.{key}.{}", if on { "on" } else { "off" }),
                led,
                65,
            );
            self.part(&format!("player.button.{key}.bg"), 310, y);
            self.part(&format!("player.button.{key}"), 314, y + 4);
            self.led(on, 335, y + 4);
        }
        if s.repeat_one {
            self.rect(336, 59, 10, 10, 0x163a82);
            self.label("1", 339, 61, 1, (0x163a82, 0xffffff));
        }
        self.part("player.seekbar.left", 6, 110);
        self.stretch("player.seekbar.center", 16, 110, 233, 13);
        self.part("player.seekbar.right", 249, 110);
        if s.duration > 0. {
            let n = (218. * (v.position(s) / s.duration).clamp(0., 1.)) as usize;
            self.rect(10, 115, n, 3, 0x79abfa);
            self.part("player.button.seek", 6 + n, 110);
        }
        self.part("player.button.mlpl.bg", 260, 104);
        self.part(
            if v.visible[2] {
                "player.button.pl.active"
            } else {
                "player.button.pl"
            },
            294,
            110,
        );
        self.part("player.button.ml", 320, 110);
        self.transport_buttons(v, false);
        self.part(&format!("player.button.status.{status}"), 34, 128);
        self.part("player.button.mute.bg", 160, 134);
        self.part(
            if s.volume == 0. {
                "player.button.mute.on"
            } else {
                "player.button.mute.off"
            },
            164,
            139,
        );
        self.part("player.volume.bg", 183, 135);
        let vol = (65. * s.volume.clamp(0., 1.)).round() as usize;
        self.rect(185, 150, vol + 7, 2, 0x6395d6);
        self.part("player.button.volume", 183 + vol, 145);
        self.part("player.button.bolt.bg", 323, 136);
        self.part("player.button.bolt", 323, 136);
        self.part("drawer.button.close.bg", 274, 149);
        self.part(
            if v.visible[1] {
                "drawer.button.close"
            } else {
                "drawer.button.open"
            },
            282,
            154,
        );
        if v.large_visual {
            let offset = v.visual_height();
            self.pixels
                .copy_within(35 * 354..164 * 354, (35 + offset) * 354);
            self.rect(0, 35, 354, offset, 0xb0b9ca);
            self.rect(5, 39, 344, offset - 8, 0x0c1528);
            match s.sound.visual {
                Visual::Waveform => {
                    for (i, a) in s.wave.iter().enumerate() {
                        self.rect(
                            24 + 4 * i,
                            (93. + a.clamp(-1., 1.) * 47.) as usize,
                            4,
                            2,
                            0xb6d7fc,
                        );
                    }
                }
                Visual::Spectrum => {
                    for (i, a) in s.bars.iter().enumerate() {
                        let h = (a.clamp(0., 1.) * 91.) as usize;
                        for dy in (0..h).step_by(4) {
                            self.rect(
                                16 + 17 * i,
                                139 - dy,
                                15,
                                3,
                                crate::controls::mix(0x4366b0, 0xe9f8ff, dy as u32),
                            );
                        }
                    }
                }
                Visual::Off => self.label("VISUALIZATION OFF", 132, 90, 17, (0x0c1528, 0xb6d7fc)),
            }
        }
        self.part("player.button.videoavs.up.bg", 309, 35);
        self.part(
            if v.large_visual {
                "player.button.videoavs.up"
            } else {
                "player.button.videoavs"
            },
            317,
            37,
        );
        if !defer && !Self::draw_title(s, v, self.theme, &mut self.pixels, self.stride, 1.) {
            self.label(
                Self::title(s, v),
                16,
                89 + v.visual_height(),
                57,
                (0x223458, 0xffffff),
            );
        }
    }
    fn led(&mut self, on: bool, x: usize, y: usize) {
        self.part(
            if on {
                "player.led.on"
            } else {
                "player.led.off"
            },
            x,
            y,
        );
    }
    pub(super) fn modern_eq(&mut self, s: &State, v: &View) {
        self.pixels.fill(0x99a3b4);
        self.part("drawer.main.left", 0, 0);
        self.stretch("drawer.main.center", 20, 0, 314, 116);
        self.part("drawer.main.right", 334, 0);
        if v.drawer_tab == 1 {
            for (i, (name, on)) in [
                ("PLAYER TOOLTIPS", v.display.tips),
                ("SCROLL LONG TITLES", v.display.marquee),
                ("SHOW ANALYZER PEAKS", v.display.peaks),
                ("SNAP WINDOWS", v.display.snap),
                ("PLAYLIST NUMBERS", v.display.numbers),
                ("REMAINING TIME", v.remaining),
            ]
            .into_iter()
            .enumerate()
            {
                let x = 19 + i % 2 * 159;
                let y = 10 + i / 2 * 27;
                self.led(on, x, y);
                self.label(name, x + 19, y + 4, name.len(), (0xd7dbe4, 0x1e2738));
            }
        } else if v.drawer_tab == 2 {
            for i in 0..self.skin().modern_themes.len() {
                let name = self.skin().modern_themes[i].name.clone();
                let x = 18 + i % 2 * 159;
                let y = 6 + i / 2 * 22;
                let colors = if i == self.modern_theme {
                    (0x263d68, 0xffffff)
                } else {
                    (0xe1e4eb, 0x152137)
                };
                self.rect(x, y, 155, 20, colors.0);
                self.label(&name, x + 6, y + 7, name.len().min(28), colors);
            }
        } else {
            self.part("drawer.eq.bg", 17, 4);
            self.part("drawer.eq.txtoverlay.dark", 17, 4);
            self.part("drawer.eq.txtoverlay.bright", 17, 86);
            self.part("drawer.eq.balance.bg", 22, 5);
            self.part(
                "drawer.eq.button.balance",
                18 + ((s.balance + 1.) * 27.).round() as usize,
                13,
            );
            self.part("drawer.eq.button.on", 28, 31);
            self.part("drawer.eq.button.auto", 28, 51);
            self.part("drawer.eq.button.presets", 28, 74);
            self.led(s.eq, 57, 27);
            self.led(s.auto_eq, 68, 47);
            for (i, x) in BANDS.into_iter().enumerate() {
                self.part(
                    "player.main.eq.button",
                    x,
                    5 + ((12. - s.gains[i].clamp(-12., 12.)) * 57. / 24.).round() as usize,
                );
            }
        }
        for (i, (x, width, name)) in [
            (18, 82, "EQUALIZER"),
            (102, 65, "OPTIONS"),
            (169, 91, "COLOR THEMES"),
        ]
        .into_iter()
        .enumerate()
        {
            let bg = if i == v.drawer_tab {
                0xe1e4eb
            } else {
                0x8995a9
            };
            self.rect(x, 96, width, 17, bg);
            self.label(
                name,
                x + (width - name.len() * 5) / 2,
                101,
                name.len(),
                (bg, 0x152137),
            );
        }
        self.part("drawer.button.close.bg", 274, 99);
        self.part("drawer.button.close", 282, 104);
    }
    pub(super) fn modern_playlist(
        &mut self,
        s: &State,
        v: &View,
        w: usize,
        h: usize,
        count: usize,
    ) {
        self.rect(6, h - 38, w - 12, 13, self.theme.bg);
        self.menu_bar(w, Panel::Playlist);
        self.part("player.pl.topleft", 0, 35);
        self.stretch("player.pl.topcenter", 6, 35, w - 12, 5);
        self.part("player.pl.topright", w - 6, 35);
        self.stretch("player.pl.left", 0, 40, 6, h - 65);
        self.stretch("player.pl.right", w - 6, 40, 6, h - 65);
        self.part("player.pl.bottomleft", 0, h - 67);
        self.stretch("player.pl.bottomcenter", 20, h - 25, w - 40, 25);
        self.part("player.pl.bottomright", w - 20, h - 67);
        self.rect(w - 19, 41, 12, h - 67, 0xc4cad5);
        let max = count.saturating_sub(v.rows());
        if max > 0 {
            let scroll = if s.station.is_some() {
                v.stream_scroll
            } else {
                v.scroll
            };
            let y = 41 + scroll.thumb(h - 85, max);
            self.rect(w - 19, y, 12, 18, 0x68768b);
            for dy in [6, 9, 12] {
                self.rect(w - 17, y + dy, 8, 1, 0xe6eaf0);
            }
        }
        if s.station.is_none() {
            for (id, x, _) in LIST_BUTTONS.into_iter().chain([("list", w - 126, 99)]) {
                self.part(&format!("player.pl.button.{id}.bg"), x, h - 23);
                self.part(&format!("player.pl.button.{id}"), x + 4, h - 19);
            }
        }
        self.part("player.pl.resizer", w - 20, h - 19);
    }
}
fn menus(p: Panel) -> &'static [(&'static str, usize, Heading)] {
    if p == Panel::Main {
        &MAIN_MENU
    } else {
        &LIST_MENU
    }
}

#[derive(Debug, PartialEq, Copy, Clone)]
pub(crate) enum Hit {
    Move,
    Close,
    Shade,
    Minimize,
    Menu,
    Dropdown(Heading, usize),
    About,
    Tab(usize),
    Theme(usize),
    Option(usize),
    Transport(usize),
    Volume,
    Balance,
    Seek,
    Mute,
    Shuffle,
    Repeat,
    Clock,
    Visual,
    Expand,
    Library,
    Playlist,
    Drawer,
    Eq,
    Auto,
    Presets,
    Gain(usize),
    List(usize),
    Resize,
    Scroll,
    Blank,
}

impl View {
    pub(crate) fn visual_height(&self) -> usize {
        if self.modern && self.large_visual && !self.shade[0] {
            116
        } else {
            0
        }
    }
    pub(crate) fn modern_hit(&self, p: Panel, x: i32, y: i32) -> Hit {
        use Hit::*;
        let (w, h) = self.size(p);
        if x < 0 || y < 0 || x >= w as i32 || y >= h as i32 {
            return Blank;
        }
        let (x, y) = (x as usize, y as usize);
        let short = self.shade[p as usize];
        let y = if p == Panel::Main && !short && y >= 35 {
            if (317..=345).contains(&x) && y < 50 {
                return Expand;
            }
            if y < 35 + self.visual_height() {
                return Visual;
            }
            y - self.visual_height()
        } else {
            y
        };
        if p == Panel::Main
            && let Some(i) = (if short { SHADE } else { NORMAL })
                .iter()
                .position(|&(l, t, w, h)| (l..l + w).contains(&x) && (t..t + h).contains(&y))
        {
            return Transport(i);
        }
        if (p != Panel::Eq || short) && y < 18 {
            match w - x {
                6..=18 => return Close,
                19..=30 => return Shade,
                31..=42 if p == Panel::Main => return Minimize,
                _ if (4..19).contains(&x) => return Menu,
                _ if !short => return Move,
                _ => {}
            }
        }
        if short {
            return match (p, x, y) {
                (Panel::Playlist, _, 15..=23) if (22..w - 65).contains(&x) => Seek,
                (Panel::Playlist, _, 5..=19) if (45..=59).contains(&(w - x)) => List(4),
                (Panel::Main, 146..=162, 6..) => Mute,
                (Panel::Main, 164..=220, 9..) => Volume,
                (Panel::Main, 228..=245, 7..) => Transport(5),
                (Panel::Main, 248..=265, 7..) => Playlist,
                (Panel::Main, 266..=285, 7..) => Library,
                _ => Move,
            };
        }
        if p != Panel::Eq && y < 35 {
            let mut left = 5;
            for &(_, width, heading) in menus(p) {
                if (left..left + width).contains(&x) {
                    return Dropdown(heading, left);
                }
                left += width;
            }
            return Move;
        }
        match p {
            Panel::Main => match (x, y) {
                (211..=295, 50..=81) => Visual,
                (24..=100, 50..=78) => Clock,
                (193..=207, 53..=64) => Eq,
                (177..=191, 65..=76) | (310..=349, 53..=75) => Repeat,
                (192..=205, 65..=76) | (310..=349, 76..=98) => Shuffle,
                (6..=259, 110..=122) => Seek,
                (294..=315, 110..=122) => Playlist,
                (320..=341, 110..=122) => Library,
                (160..=182, 134..=157) => Mute,
                (183..=268, 135..=157) => Volume,
                (274..=314, 139..=163) => Drawer,
                (323..=341, 136..=156) => About,
                _ => Move,
            },
            Panel::Eq => match (x, y) {
                (18..=99, 96..=112) => Tab(0),
                (102..=166, 96..=112) => Tab(1),
                (169..=259, 96..=112) => Tab(2),
                (18..=335, 6..=93) if self.drawer_tab == 2 => {
                    Theme((y - 6) / 22 * 2 + (x - 18) / 159)
                }
                (19..=336, 10..=90) if self.drawer_tab == 1 => {
                    Option((y - 10) / 27 * 2 + (x - 19) / 159)
                }
                (_, 0..=95) if self.drawer_tab != 0 => Move,
                (18..=94, 5..=26) => Balance,
                (28..=70, 27..=44) => Eq,
                (28..=81, 47..=64) => Auto,
                (28..=81, 74..=87) => Presets,

                (274..=314, 99..) => Drawer,
                (_, 5..=84) => BANDS
                    .iter()
                    .position(|l| (*l..*l + 13).contains(&x))
                    .map_or(Move, Gain),
                _ => Move,
            },
            Panel::Playlist => {
                if w - x <= 21 && h - y <= 20 {
                    return Resize;
                }
                if (4..=23).contains(&(h - y)) {
                    if (28..=126).contains(&(w - x)) {
                        return List(4);
                    }
                    return LIST_BUTTONS
                        .iter()
                        .position(|&(_, left, width)| (left..left + width).contains(&x))
                        .map_or(Blank, List);
                }
                if (7..=19).contains(&(w - x)) && (41..h - 26).contains(&y) {
                    Scroll
                } else {
                    Blank
                }
            }
        }
    }
}

impl Hit {
    pub(crate) fn tip(self) -> &'static str {
        use Hit::*;
        match self {
            Close => "Close",
            Shade => "Toggle compact view",
            Minimize => "Minimize",
            Menu => "Player menu",
            Dropdown(heading, _) => heading.title(),
            About => "About YarixAmp",
            Tab(i) => ["Equalizer", "Options", "Color themes"][i],
            Theme(_) => "Apply color theme",
            Option(_) => "Toggle option",
            Transport(i) => ["Previous", "Play", "Pause", "Stop", "Next", "Open files"][i],
            Volume => "Volume",
            Balance => "Balance",
            Seek => "Seek",
            Mute => "Mute",
            Shuffle => "Shuffle",
            Repeat => "Repeat playlist / one track / off",
            Clock => "Elapsed or remaining time",
            Expand => "Expand or collapse visualization",
            Visual => "Change visualization",
            Library => "Media library",
            Playlist => "Playlist",
            Drawer => "Show or hide equalizer",
            Eq => "Enable or bypass equalizer",
            Auto => "Load presets by genre",
            Presets => "Equalizer presets",
            Gain(i) => [
                "Preamp", "60 Hz", "170 Hz", "310 Hz", "600 Hz", "1 kHz", "3 kHz", "6 kHz",
                "12 kHz", "14 kHz", "16 kHz",
            ][i],
            List(i) => [
                "Add files or folders",
                "Remove from playlist",
                "Selection",
                "Track actions and sorting",
                "Open or save playlist",
            ][i],
            Resize => "Resize playlist",
            Scroll => "Scroll playlist",
            Move | Blank => "",
        }
    }
}

#[test]
fn layout_targets_and_seek() {
    use Hit::*;
    let mut v = View {
        modern: true,
        ..Default::default()
    };
    let s = State {
        status: Status::Playing,
        duration: 180.,
        position: 90.,
        ..Default::default()
    };
    assert_eq!(v.size(Panel::Main), (354, 164));
    assert_eq!(v.size(Panel::Eq), (354, 116));
    assert_eq!(v.size(Panel::Playlist), (354, 280));
    for (i, x) in BANDS.iter().enumerate() {
        assert_eq!(v.modern_hit(Panel::Eq, *x as i32 + 6, 44), Gain(i));
    }
    assert_eq!(v.modern_hit(Panel::Eq, 45, 80), Presets);
    assert_eq!(v.modern_hit(Panel::Main, 294, 154), Drawer);
    assert_eq!(v.modern_hit(Panel::Main, 320, 63), Repeat);
    assert_eq!(v.modern_hit(Panel::Main, 341, 63), Repeat);
    assert_eq!(v.modern_hit(Panel::Main, 320, 85), Shuffle);
    assert_eq!(v.modern_hit(Panel::Main, 44, 115), Seek);
    let grab = v.seek_grab(&s, 124.).unwrap();
    assert_eq!(v.preview_seek(124., grab), 0.5);
    assert_eq!(v.preview_seek(233., grab), 1.);
    for (short, buttons) in [(false, NORMAL), (true, SHADE)] {
        v.shade[0] = short;
        for (i, (x, y, w, h)) in buttons.into_iter().enumerate() {
            assert_eq!(
                v.modern_hit(Panel::Main, (x + w / 2) as i32, (y + h / 2) as i32),
                Transport(i)
            );
        }
    }
    v.shade[0] = false;
    v.large_visual = true;
    assert_eq!(v.modern_hit(Panel::Main, 45, 254), Transport(1));
    assert_eq!(v.modern_hit(Panel::Main, 325, 40), Expand);
    assert_eq!(v.modern_hit(Panel::Main, 47, 114), Visual);
    v.extra = (200, 88);
    assert_eq!(v.modern_hit(Panel::Playlist, 464, 352), List(4));
    assert_eq!(v.modern_hit(Panel::Playlist, 550, 366), Resize);
    assert_eq!(v.playlist_area().start, 41);
}
