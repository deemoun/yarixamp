//! Draw the Afterglow skin from primitives. No input artwork or system fonts.
mod icons;
use image::{Rgb, RgbImage};
use std::{
    io::{Cursor, Write},
    path::Path,
};
use yarixamp_core::skin::font::bitmap_font;
use zip::{ZipWriter, write::SimpleFileOptions};

const NIGHT: u32 = 0x070c1d;
const BODY: u32 = 0x191e39;
const EDGE: u32 = 0x464e78;
const CYAN: u32 = 0x4cfff2;
const PINK: u32 = 0xff538e;
const LILAC: u32 = 0xb4b9ef;
const WHITE: u32 = 0xe5faff;
const AMBER: u32 = 0xffb45d;

fn mix(a: u32, b: u32, t: f32) -> u32 {
    [0, 8, 16]
        .into_iter()
        .map(|shift| {
            let channel = |v: u32| ((v >> shift) & 255) as f32;
            ((channel(a) + (channel(b) - channel(a)) * t.clamp(0., 1.)) as u32) << shift
        })
        .sum()
}

struct Sheet(RgbImage);
impl Sheet {
    fn new(w: u32, h: u32) -> Self {
        let mut s = Self(RgbImage::new(w, h));
        s.rect(0, 0, w, h, BODY);
        s
    }
    fn rect(&mut self, x: u32, y: u32, w: u32, h: u32, c: u32) {
        for j in y..y + h {
            for i in x..x + w {
                self.0
                    .put_pixel(i, j, Rgb([(c >> 16) as u8, (c >> 8) as u8, c as u8]));
            }
        }
    }
    fn fade(&mut self, x: u32, y: u32, w: u32, h: u32, colors: [u32; 2]) {
        for i in 0..h {
            self.rect(
                x,
                y + i,
                w,
                1,
                mix(colors[0], colors[1], i as f32 / (h - 1) as f32),
            )
        }
    }
    fn box_at(&mut self, x: u32, y: u32, w: u32, h: u32, border: u32, fill: u32) {
        self.rect(x, y, w, h, border);
        self.rect(x + 1, y + 1, w - 2, h - 2, fill);
    }
    fn text(&mut self, x: u32, y: u32, text: &str, c: u32) {
        for (i, ch) in text.chars().enumerate() {
            self.glyph(x + i as u32 * 5, y, ch, c)
        }
    }
    fn glyph(&mut self, x: u32, y: u32, ch: char, c: u32) {
        let bits = match ch {
            'A' => 0x699f9,
            'B' => 0xe9e9e,
            'C' => 0x78887,
            'D' => 0xe999e,
            'E' => 0xf8e8f,
            'F' => 0xf8e88,
            'G' => 0x78b97,
            'H' => 0x99f99,
            'I' => 0xe444e,
            'J' => 0x11196,
            'K' => 0x9aca9,
            'L' => 0x8888f,
            'M' => 0x9ff99,
            'N' => 0x9db99,
            'O' => 0x69996,
            'P' => 0xe9e88,
            'Q' => 0x699b7,
            'R' => 0xe9ea9,
            'S' => 0x7861e,
            'T' => 0xe4444,
            'U' => 0x99996,
            'V' => 0x99964,
            'W' => 0x99ff9,
            'X' => 0x99699,
            'Y' => 0x99644,
            'Z' => 0xf124f,
            '0' => 0x69b96,
            '1' => 0x4c44e,
            '2' => 0xe168f,
            '3' => 0xe161e,
            '4' => 0x99f11,
            '5' => 0xf8e1e,
            '6' => 0x68e96,
            '7' => 0xf1244,
            '8' => 0x69696,
            '9' => 0x69716,
            '.' => 0x00004,
            ',' => 0x00048,
            ':' => 0x04040,
            '-' => 0x00e00,
            '+' => 0x04e40,
            '%' => 0x91249,
            '/' => 0x01248,
            '\\' => 0x08421,
            '(' => 0x24842,
            ')' => 0x84248,
            '[' => 0x64446,
            ']' => 0xc444c,
            '_' => 0x0000f,
            '#' => 0x5f5fa,
            '!' => 0x44404,
            '…' => 0x0000b,
            '*' => 0x09690,
            '=' => 0x0f0f0,
            '@' => 0x69bd6,
            '&' => 0x4a5a5,
            '"' => 0xaa000,
            '\'' => 0x44000,
            '^' => 0x4a000,
            '$' => 0x6ca36,
            ' ' => 0,
            _ => 0xe1240,
        };
        for j in 0..5 {
            for i in 0..4 {
                if bits & (1 << (19 - j * 4 - i)) != 0 {
                    self.rect(x + i, y + j, 1, 1, c)
                }
            }
        }
    }
    fn key(&mut self, x: u32, y: u32, w: u32, h: u32, label: &str, on: bool) {
        let (bg, ink) = if on { (CYAN, NIGHT) } else { (0x323957, WHITE) };
        self.box_at(x, y, w, h, NIGHT, bg);
        self.rect(x + 2, y + 1, w - 4, 1, if on { WHITE } else { 0x59608a });
        self.rect(
            x + 1,
            y + h - 2,
            w - 2,
            1,
            if on { 0x219da9 } else { 0x202541 },
        );
        self.text(
            x + (w + 1 - label.len() as u32 * 5) / 2,
            y + (h - 5) / 2,
            label,
            ink,
        );
    }
    fn rail(&mut self, x: u32, y: u32, w: u32, c: u32) {
        for i in 0..w / 5 {
            for j in 0..5 {
                self.rect(x + i * 5 + 4 - j, y + j, 2, 1, c)
            }
        }
    }
    fn title(&mut self, x: u32, y: u32, name: &str, on: bool) {
        self.fade(x, y, 275, 14, [0x343659, BODY]);
        let c = if on { CYAN } else { 0x727ea5 };
        self.rect(x, y, 275, 1, EDGE);
        self.rect(x + 19, y + 6, 74, 1, 0x646999);
        self.rect(x + 183, y + 6, 56, 1, 0x646999);
        self.rail(x + 74, y + 4, 24, c);
        self.rail(x + 178, y + 4, 24, if on { PINK } else { c });
        self.text(
            x + (276 - name.len() as u32 * 5) / 2,
            y + 4,
            name,
            if on { WHITE } else { c },
        );
    }
    fn frame() -> Self {
        let mut s = Self::new(275, 116);
        s.fade(0, 14, 275, 102, [0x272c4d, 0x11142c]);
        s.rect(0, 14, 1, 102, EDGE);
        s.rect(274, 14, 1, 102, 0x09091c);
        s.rect(1, 113, 273, 2, NIGHT);
        s.rect(9, 113, 71, 1, CYAN);
        s.rect(201, 113, 65, 1, PINK);
        s
    }
}

fn player() -> Sheet {
    let mut s = Sheet::frame();
    s.box_at(20, 19, 84, 45, EDGE, NIGHT);
    s.box_at(107, 19, 163, 35, EDGE, NIGHT);
    for y in (44..59).step_by(2) {
        for x in (24..100).step_by(2) {
            s.rect(x, y, 1, 1, 0x192044)
        }
    }
    for y in [29, 35] {
        s.rect(72, y, 2, 2, PINK)
    }
    s.text(129, 43, "KBPS", LILAC);
    s.text(169, 43, "KHZ", LILAC);
    s.rect(111, 37, 154, 1, 0x24274b);
    s.rail(193, 43, 15, 0x65477b);
    s.rail(24, 21, 15, 0x664268);
    s.rect(20, 66, 84, 1, EDGE);
    s.rect(20, 66, 23, 1, PINK);
    s.rect(20, 68, 41, 1, EDGE);
    for i in 0..6 {
        s.rect(249 + i, 90 + i, 3, 1, CYAN);
        s.rect(262 - i, 90 + i, 3, 1, CYAN)
    }
    for i in 0..8 {
        s.rect(256 - i / 2, 96 + i, 4, 1, PINK)
    }
    s
}

fn transport(s: &mut Sheet, x: u32, y: u32, i: u32, c: u32) {
    let triangle = |s: &mut Sheet, x: u32, rev: bool| {
        for j in 0..4 {
            s.rect(if rev { x + 3 - j } else { x + j }, y + j, 1, 7 - 2 * j, c)
        }
    };
    match i {
        0 => {
            s.rect(x, y, 2, 7, c);
            triangle(s, x + 3, true)
        }
        1 => {
            for j in 0..4 {
                s.rect(x + 2 * j, y + j, if j == 3 { 1 } else { 2 }, 7 - 2 * j, c)
            }
        }
        2 => {
            s.rect(x, y, 2, 7, c);
            s.rect(x + 5, y, 2, 7, c)
        }
        3 => s.rect(x, y, 7, 7, c),
        4 => {
            triangle(s, x, false);
            s.rect(x + 5, y, 2, 7, c)
        }
        _ => {
            for j in 0..4 {
                s.rect(x + j, y + 3 - j, 7 - 2 * j, 1, c)
            }
            s.rect(x, y + 5, 7, 2, c)
        }
    }
}

fn top() -> Sheet {
    let mut s = Sheet::new(344, 87);
    for (y, on) in [(0, true), (15, false)] {
        s.title(27, y, "YARIXAMP", on)
    }
    for y in [29, 42] {
        s.title(27, y, "", y == 29);
        s.text(47, y + 4, "YARIXAMP", CYAN);
        for i in 0..6 {
            transport(&mut s, 195 + 9 * i, y + 3, i, WHITE)
        }
    }
    for x in [0, 9] {
        s.rect(x + 2, 22, 5, 1, CYAN);
        s.box_at(x + 2, 29, 5, 5, CYAN, BODY);
    }
    for y in [0, 9] {
        for j in [2, 4, 6] {
            s.rect(1, y + j, 7, 1, CYAN)
        }
        s.rect(11, y + 6, 5, 1, LILAC);
        s.glyph(21, y + 2, 'X', PINK);
    }
    for (i, ch) in "OAIDV".chars().enumerate() {
        s.glyph(306, 2 + i as u32 * 8, ch, LILAC)
    }
    s
}

fn digits() -> Sheet {
    let mut s = Sheet::new(99, 13);
    s.rect(0, 0, 99, 13, NIGHT);
    for (i, mask) in [63, 6, 91, 79, 102, 109, 125, 7, 127, 111]
        .iter()
        .enumerate()
    {
        for (j, (x, y, w, h)) in [
            (1, 0, 7, 2),
            (7, 1, 2, 5),
            (7, 7, 2, 5),
            (1, 11, 7, 2),
            (0, 7, 2, 5),
            (0, 1, 2, 5),
            (1, 6, 7, 1),
        ]
        .into_iter()
        .enumerate()
        {
            s.rect(
                9 * i as u32 + x,
                y,
                w,
                h,
                if mask & (1 << j) != 0 { CYAN } else { 0x14273d },
            );
        }
    }
    s
}
fn equalizer() -> Sheet {
    let mut s = Sheet::new(275, 315);
    image::imageops::replace(&mut s.0, &Sheet::frame().0, 0, 0);
    s.title(0, 134, "EQUALIZER", true);
    s.title(0, 149, "EQUALIZER", false);
    for y in [116, 125] {
        s.glyph(3, y + 2, 'X', PINK)
    }
    for (x, on) in [(10, false), (69, true), (128, true), (187, false)] {
        s.key(x, 119, 26, 12, "ON", on);
        s.key(x + 26, 119, 32, 12, "AUTO", on);
    }
    s.key(224, 164, 44, 12, "PRESETS", false);
    s.key(224, 176, 44, 12, "PRESETS", true);
    s.rect(0, 294, 113, 19, NIGHT);
    for i in (0..113).step_by(8) {
        s.rect(i, 294, 1, 19, 0x222949)
    }
    for i in (295..313).step_by(4) {
        s.rect(0, i, 113, 1, 0x273353)
    }
    s.text(13, 104, "PREAMP", LILAC);
    for (y, t) in [(39, "+12"), (67, "0DB"), (95, "-12")] {
        s.text(46, y, t, LILAC)
    }
    for (i, t) in [
        "60", "170", "310", "600", "1K", "3K", "6K", "12K", "14K", "16K",
    ]
    .iter()
    .enumerate()
    {
        s.text(85 + i as u32 * 18 - (t.len() as u32 * 5) / 2, 104, t, LILAC)
    }
    for i in 0..28 {
        let x = 13 + 15 * (i % 14);
        let y = 164 + 65 * (i / 14);
        s.rect(x, y, 14, 63, 0x151a32);
        s.rect(x + 5, y, 4, 63, NIGHT);
        for j in (3..61).step_by(4) {
            let c = if j >= 5 + i * 52 / 27 {
                mix(PINK, CYAN, j as f32 / 50.)
            } else {
                EDGE
            };
            s.rect(x + 6, y + j, 2, 3, c);
            if j % 12 == 7 {
                s.rect(x + 1, y + j, 2, 1, EDGE);
                s.rect(x + 11, y + j, 2, 1, EDGE)
            }
        }
        s.rect(x, y + 31, 14, 1, 0x945379);
    }
    for y in [164, 176] {
        s.box_at(0, y, 11, 11, NIGHT, 0x595f8c);
        s.rect(1, y + 1, 9, 2, LILAC);
        s.rect(1, y + 5, 9, 2, if y == 164 { CYAN } else { PINK });
    }
    s
}

fn ledger(video: bool) -> Sheet {
    let mut s = Sheet::new(276, 186);
    for (y, active) in [(0, true), (21, false)] {
        s.fade(0, y, 178, 20, [0x343659, BODY]);
        s.rect(0, y, 178, 1, EDGE);
        let c = if active { CYAN } else { EDGE };
        for x in [0, 127, 153] {
            s.rect(x, y + 7, 25, 1, EDGE)
        }
        s.rail(30, y + 5, 20, c);
        s.rail(101, y + 5, 20, if active { PINK } else { EDGE });
        s.text(
            56,
            y + 5,
            if video { "VIDEO   " } else { "PLAYLIST" },
            if active { WHITE } else { LILAC },
        );
        s.rect(10, y + 5, 9, 5, BODY);
        s.rail(5, y + 5, 15, c);
        if video {
            s.glyph(170, y + 5, 'X', PINK)
        }
    }
    if video {
        for x in [127, 139] {
            s.rect(x, 42, 8, 29, BODY)
        }
        for (i, key) in ["FS", "1X", "2X", "ML", ".."].iter().enumerate() {
            s.key(9 + i as u32 * 15, 51, 15, 18, key, false);
            s.key(158 + i as u32 * 15, 42, 15, 18, key, true);
        }
        s.glyph(150, 44, 'X', WHITE);
        s.rail(108, 110, 15, PINK);
        return s;
    }
    s.rect(0, 42, 1, 29, EDGE);
    s.rect(36, 42, 8, 29, NIGHT);
    for x in [52, 61] {
        s.rect(x, 53, 8, 18, CYAN);
        s.rect(x, 60, 8, 3, 0x1a7688)
    }
    s.glyph(54, 44, 'X', PINK);
    s.rect(64, 46, 5, 1, CYAN);
    s.box_at(152, 44, 5, 5, CYAN, BODY);
    s.rail(111, 46, 12, PINK);
    for (x, label) in [
        (10, "ADD"),
        (39, "REM"),
        (68, "SEL"),
        (97, "MISC"),
        (229, "LIST"),
    ] {
        s.key(x, 80, 27, 20, label, false)
    }
    s.box_at(130, 78, 96, 14, EDGE, NIGHT);
    for i in 0..6 {
        transport(
            &mut s,
            131 + 9 * i,
            95,
            i,
            if i == 1 { CYAN } else { LILAC },
        )
    }
    s.rect(191, 94, 31, 11, NIGHT);
    s.glyph(264, 74, '^', CYAN);
    s.glyph(264, 81, 'V', CYAN);
    s.rail(261, 102, 10, PINK);
    s.rect(8, 108, 104, 1, CYAN);
    s.rect(231, 108, 41, 1, PINK);
    s
}

fn sheets() -> Vec<(&'static str, Sheet)> {
    let mut text = Sheet::new(160, 18);
    text.rect(0, 0, 160, 18, NIGHT);
    for (ch, [row, col]) in bitmap_font().cells {
        if ch.is_ascii() || ch == '…' {
            text.glyph(u32::from(col) * 5, u32::from(row) * 6, ch, CYAN)
        }
    }
    let mut eq = Sheet::new(275, 56);
    for y in [0, 15] {
        eq.rect(62, y + 6, 95, 2, NIGHT);
        eq.rect(165, y + 6, 39, 2, NIGHT);
        eq.text(12, y + 4, "EQ", CYAN);
        eq.text(41, y + 4, "VOL", LILAC);
        eq.glyph(266, y + 5, 'X', PINK);
    }
    eq.rect(4, 30, 3, 7, CYAN);
    eq.rect(14, 30, 3, 7, PINK);
    eq.glyph(13, 40, 'X', PINK);
    let mut buttons = Sheet::new(136, 36);
    for (i, x) in [0, 23, 46, 69, 92, 114].into_iter().enumerate() {
        let h = if i == 5 { 16 } else { 18 };
        for y in [0, h] {
            let on = (i == 1) ^ (y > 0);
            buttons.key(x, y, if i >= 4 { 22 } else { 23 }, h, "", on);
            transport(
                &mut buttons,
                x + 8,
                y + h / 2 - 4 + u32::from(y > 0),
                i as u32,
                if on { NIGHT } else { WHITE },
            );
        }
    }
    let mut switches = Sheet::new(92, 85);
    for y in [0, 15, 30, 45] {
        let on = y == 15 || y == 30;
        switches.key(0, y, 28, 15, "LOOP", on);
        switches.key(28, y, 47, 15, "SHUFFLE", on);
    }
    for (x, y, on) in [
        (0, 61, false),
        (0, 73, true),
        (46, 61, true),
        (46, 73, false),
    ] {
        switches.key(x, y, 23, 12, "EQ", on);
        switches.key(x + 23, y, 23, 12, "PL", on);
    }
    let mut mono = Sheet::new(56, 24);
    for (y, c) in [(0, PINK), (12, 0x6e759c)] {
        mono.rect(0, y, 56, 12, NIGHT);
        mono.text(0, y + 2, "STEREO", c);
        mono.text(32, y + 2, "MONO", c);
    }
    let mut pos = Sheet::new(307, 10);
    pos.box_at(0, 0, 248, 10, EDGE, NIGHT);
    for j in 0..61 {
        pos.rect(
            4 + j * 4,
            4,
            2,
            if j % 5 == 0 { 4 } else { 2 },
            mix(CYAN, PINK, j as f32 / 60.),
        )
    }
    for x in [248, 278] {
        pos.box_at(x, 0, 29, 10, NIGHT, if x == 248 { PINK } else { WHITE });
        pos.rail(x + 5, 2, 20, NIGHT)
    }
    let mut led = Sheet::new(42, 9);
    led.rect(0, 0, 42, 9, NIGHT);
    for i in 0..3 {
        transport(
            &mut led,
            1 + i * 9,
            1,
            i + 1,
            [CYAN, AMBER, PINK][i as usize],
        )
    }
    let mut all = vec![
        ("MAIN", player()),
        ("TITLEBAR", top()),
        ("EQMAIN", equalizer()),
        ("EQ_EX", eq),
        ("CBUTTONS", buttons),
        ("PLAYPAUS", led),
        ("SHUFREP", switches),
        ("POSBAR", pos),
        ("MONOSTER", mono),
        ("NUMBERS", digits()),
        ("PLEDIT", ledger(false)),
        ("VIDEO", ledger(true)),
        ("TEXT", text),
    ];
    for (sheet, x, w, c) in [("VOLUME", 0, 68, CYAN), ("BALANCE", 9, 38, PINK)] {
        let mut s = Sheet::new(68, 433);
        for i in 0..28 {
            s.rect(x, i * 15 + 4, w, 5, NIGHT);
            if x == 0 {
                s.rect(x, i * 15 + 5, i * 2 + 6, 3, c)
            } else {
                s.rect(x + 18, i * 15 + 2, 2, 9, c)
            }
        }
        for j in [0, 15] {
            s.box_at(j, 422, 14, 11, NIGHT, c);
            for k in [4, 7, 10] {
                s.rect(j + k, 425, 1, 5, NIGHT)
            }
        }
        all.push((sheet, s))
    }
    all
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    if std::env::args().nth(1).as_deref() == Some("--icons") {
        icons::generate(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))?;
    }
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let opt = SimpleFileOptions::default();
    for (name, sheet) in sheets() {
        zip.start_file(format!("{name}.BMP"), opt)?;
        let mut buf = Cursor::new(Vec::new());
        sheet.0.write_to(&mut buf, image::ImageFormat::Bmp)?;
        zip.write_all(buf.get_ref())?;
    }
    zip.start_file("PLEDIT.TXT", opt)?;
    write!(
        zip,
        "[Text]\nNormal=#BBC7EF\nCurrent=#4CFFF2\nNormalBG=#070C1D\nSelectedBG=#55305E\nMBFG=#4CFFF2\nMBBG=#070C1D\n"
    )?;
    zip.start_file("VISCOLOR.TXT", opt)?;
    for c in [NIGHT, 0x192044]
        .into_iter()
        .chain((0..16).map(|i| mix(PINK, CYAN, i as f32 / 14.)))
        .chain([PINK, AMBER, WHITE, CYAN, LILAC, WHITE])
    {
        writeln!(zip, "{},{},{}", c >> 16, c >> 8 & 255, c & 255)?;
    }
    zip.start_file("README.TXT", opt)?;
    writeln!(zip, "Afterglow for YarixAmp | Original artwork | MIT")?;
    let bytes = zip.finish()?.into_inner();
    assert_eq!(
        yarixamp_core::skin::load_wsz(&bytes).unwrap().images.len(),
        15
    );
    std::fs::write(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../resources/Afterglow.wsz"),
        bytes,
    )?;
    Ok(())
}
