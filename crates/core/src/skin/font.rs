use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Serialize, Default)]
pub struct Font {
    pub cells: BTreeMap<char, [u8; 2]>,
    pub tall: BTreeMap<char, [u8; 6]>,
    pub short: BTreeMap<char, [u8; 6]>,
}

pub fn bitmap_font() -> Font {
    let mut font = Font::default();
    let cells = &mut font.cells;
    for (row, line) in [
        "ABCDEFGHIJKLMNOPQRSTUVWXYZ\"@",
        "0123456789….:()-'!_+\\/[]^&%,=$#",
    ]
    .iter()
    .enumerate()
    {
        for (col, c) in line.chars().enumerate() {
            cells.insert(c, [row as u8, col as u8]);
        }
    }
    cells.extend([(' ', [0, 30]), ('?', [2, 3]), ('*', [2, 4])]);
    for (c, alias) in "<>{}АВЕЁКМНОРСТУХІЗ"
        .chars()
        .zip("[][]ABEEKMHOPCTYXI3".chars())
    {
        cells.insert(c, cells[&alias]);
    }
    for (ch, alias) in [
        ('–', '-'),
        ('—', '-'),
        ('−', '-'),
        ('’', '\''),
        ('‘', '\''),
        ('“', '"'),
        ('”', '"'),
        ('«', '"'),
        ('»', '"'),
        ('\u{a0}', ' '),
    ] {
        cells.insert(ch, cells[&alias]);
    }
    font.tall.extend([
        ('Б', [30, 16, 28, 18, 18, 28]),
        ('Г', [30, 16, 16, 16, 16, 16]),
        ('Д', [14, 10, 10, 10, 31, 17]),
        ('Ж', [21, 21, 14, 14, 21, 21]),
        ('И', [18, 18, 22, 26, 18, 18]),
        ('Й', [20, 18, 22, 26, 18, 18]),
        ('Л', [6, 10, 10, 10, 10, 18]),
        ('П', [30, 18, 18, 18, 18, 18]),
        ('Ф', [4, 14, 21, 21, 14, 4]),
        ('Ц', [18, 18, 18, 18, 31, 1]),
        ('Ч', [18, 18, 30, 2, 2, 2]),
        ('Ш', [21, 21, 21, 21, 21, 31]),
        ('Щ', [21, 21, 21, 21, 31, 1]),
        ('Ъ', [24, 8, 14, 10, 10, 14]),
        ('Ы', [18, 18, 29, 22, 22, 29]),
        ('Ь', [16, 16, 28, 18, 18, 28]),
        ('Э', [14, 2, 14, 2, 2, 14]),
        ('Ю', [23, 21, 29, 21, 21, 23]),
        ('Я', [14, 18, 14, 6, 10, 18]),
        ('Ї', [20, 4, 4, 4, 4, 4]),
        ('Є', [14, 16, 30, 16, 16, 14]),
        ('Ґ', [30, 17, 16, 16, 16, 16]),
        ('Ў', [20, 18, 18, 12, 4, 4]),
    ]);
    font.short.extend([
        ('Б', [30, 16, 28, 18, 30, 0]),
        ('Г', [30, 16, 16, 16, 16, 0]),
        ('Д', [14, 10, 10, 31, 17, 0]),
        ('Ж', [21, 21, 14, 21, 21, 0]),
        ('И', [18, 18, 22, 26, 18, 0]),
        ('Й', [20, 18, 22, 26, 18, 0]),
        ('Л', [14, 10, 10, 10, 18, 0]),
        ('П', [30, 18, 18, 18, 18, 0]),
        ('Ф', [4, 14, 21, 14, 4, 0]),
        ('Ц', [18, 18, 18, 30, 3, 0]),
        ('Ч', [18, 18, 14, 2, 2, 0]),
        ('Ш', [21, 21, 21, 21, 31, 0]),
        ('Щ', [21, 21, 21, 30, 3, 0]),
        ('Ъ', [24, 8, 14, 10, 14, 0]),
        ('Ы', [18, 18, 26, 22, 26, 0]),
        ('Ь', [16, 16, 28, 18, 28, 0]),
        ('Э', [14, 2, 14, 2, 14, 0]),
        ('Ю', [22, 21, 29, 21, 22, 0]),
        ('Я', [14, 18, 14, 6, 18, 0]),
        ('Ї', [20, 4, 4, 4, 4, 0]),
        ('Є', [14, 16, 30, 16, 14, 0]),
        ('Ґ', [30, 17, 16, 16, 16, 0]),
        ('Ў', [20, 18, 18, 12, 4, 0]),
    ]);
    font
}

/// Sample three 5x6 RGBA cells (space, H, E) after scaling to logical pixels.
pub fn profile(cells: &[u8; 360]) -> ([u32; 6], bool) {
    let bg = &cells[48..51];
    let mut rows = [None; 6];
    for (y, row) in rows.iter_mut().enumerate() {
        let mut best = 0;
        for letter in [120, 240] {
            for x in [0, 3, 1, 2, 4] {
                let at = letter + (y * 5 + x) * 4;
                let rgb = &cells[at..at + 3];
                if cells[at + 3] < 26 {
                    continue;
                }
                let distance: u32 = rgb
                    .iter()
                    .zip(bg)
                    .map(|(a, b)| u32::from(a.abs_diff(*b)).pow(2))
                    .sum();
                // Reject background dithering below 0.025 in normalized squared RGB distance.
                if distance > best && distance > 1625 {
                    best = distance;
                    *row = Some(u32::from_be_bytes([0, rgb[0], rgb[1], rgb[2]]));
                }
            }
        }
    }
    let short = rows[5].is_none();
    let reference = rows[2]
        .or(rows[3])
        .or(rows[1])
        .or(rows[4])
        .unwrap_or(0x00e200);
    rows[0] = rows[0].or(rows[1]);
    rows[5] = rows[5].or(rows[4]);
    (rows.map(|row| row.unwrap_or(reference)), short)
}
