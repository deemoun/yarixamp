//! Static Wasabi artwork mapped onto the native controls. Never interpret scripts.
pub(super) mod layout;
use super::{BTreeMap, Skin};
use image::imageops::{crop_imm, thumbnail};
use std::collections::BTreeSet;

type Assets = BTreeMap<String, Vec<u8>>;

#[derive(Default, Clone, Debug)]
pub struct Theme {
    pub name: String,
    groups: BTreeMap<String, ([i16; 3], u8)>,
}
impl Theme {
    pub fn tint(&self, group: &str, rgb: [u8; 3]) -> [u8; 3] {
        let Some((gain, gray)) = self.groups.get(group) else {
            return rgb;
        };
        let [r, g, b] = rgb.map(i32::from);
        let luma = (r * 77 + g * 150 + b * 29) / 256;
        std::array::from_fn(|i| {
            let value = match gray {
                1 => luma,
                2 => 255 - luma,
                _ => i32::from(rgb[i]),
            };
            (value * (4096 + i32::from(gain[i])) / 4096).clamp(0, 255) as u8
        })
    }
}

#[derive(Default)]
struct Elements {
    player: Option<layout::Player>,
    bitmaps: BTreeMap<String, Bitmap>,
    buttons: BTreeMap<String, (String, String)>,
    colors: BTreeMap<String, String>,
    background: String,
    layer: String,
    themes: Vec<Theme>,
}

struct Bitmap {
    file: String,
    rect: [Option<u32>; 4],
    group: String,
}

impl Bitmap {
    fn region(file: &str, x: u32, y: u32, w: u32, h: u32) -> Self {
        Self {
            file: file.into(),
            group: "titlebar".into(),
            rect: [x, y, w, h].map(Some),
        }
    }
}

fn elements(files: &Assets, root: &str) -> Option<Elements> {
    let mut out = Elements::default();
    let mut pending = vec!["skin.xml".to_string()];
    let mut seen = BTreeSet::new();
    let mut budget = 100_000usize;
    let mut text_budget = 8usize << 20;
    while let Some(path) = pending.pop() {
        if !seen.insert(path.clone()) {
            continue;
        }
        let Some(bytes) = files.get(&format!("{root}{path}")) else {
            continue;
        };
        text_budget = text_budget.checked_sub(bytes.len())?;
        let text = String::from_utf8_lossy(bytes);
        let text = text.trim_start_matches('\u{feff}').trim_start();
        let fragment;
        let text = if path == "skin.xml" {
            text
        } else {
            // Included files may contain multiple sibling elements.
            let body = if text.starts_with("<?xml ") {
                text.split_once("?>")?.1
            } else {
                text
            };
            fragment = format!("<fragment>{body}</fragment>");
            &fragment
        };
        let options = roxmltree::ParsingOptions {
            nodes_limit: budget as u32,
            ..Default::default()
        };
        let Ok(doc) = roxmltree::Document::parse_with_options(text, options) else {
            if path == "skin.xml" {
                return None;
            }
            continue;
        };
        if path == "skin.xml"
            && !matches!(
                doc.root_element()
                    .tag_name()
                    .name()
                    .to_ascii_lowercase()
                    .as_str(),
                "wasabixml" | "winampabstractionlayer"
            )
        {
            return None;
        }
        budget = budget.checked_sub(doc.descendants().count())?;
        let dir = path.rsplit_once('/').map_or("", |(d, _)| d);
        for node in doc.descendants().filter(|n| n.is_element()) {
            let attr = |key: &str| {
                node.attributes()
                    .find(|a| a.name().eq_ignore_ascii_case(key))
                    .map(|a| a.value().trim())
            };
            let value = |key| attr(key).unwrap_or("").to_ascii_lowercase();
            let file = || {
                value("file")
                    .replace('\\', "/")
                    .trim_start_matches("./")
                    .to_owned()
            };
            match node.tag_name().name().to_ascii_lowercase().as_str() {
                "include" => {
                    let file = file();
                    if file.len() + dir.len() < 512
                        && file.ends_with(".xml")
                        && !file.contains([':', '@'])
                        && !file.split('/').any(|s| s == "..")
                    {
                        let local = if dir.is_empty() {
                            file.clone()
                        } else {
                            format!("{dir}/{file}")
                        };
                        pending.push(if files.contains_key(&format!("{root}{local}")) {
                            local
                        } else {
                            file
                        });
                    }
                }
                "bitmap" if attr("id").is_some() => {
                    let rect = ["x", "y", "w", "h"]
                        .map(|key| attr(key).map(|v| v.parse().unwrap_or(u32::MAX)));
                    let mut file = file();
                    if !dir.is_empty()
                        && file.len() + dir.len() < 512
                        && !file.starts_with('/')
                        && !files.contains_key(&format!("{root}{file}"))
                        && files.contains_key(&format!("{root}{dir}/{file}"))
                    {
                        file = format!("{dir}/{file}");
                    }
                    out.bitmaps.insert(
                        value("id"),
                        Bitmap {
                            file,
                            rect,
                            group: value("gammagroup"),
                        },
                    );
                }
                "gammaset" if path == "xml/color-presets.xml" && out.themes.len() < 8 => {
                    let mut theme = Theme {
                        name: attr("id").unwrap_or("").chars().take(28).collect(),
                        ..Default::default()
                    };
                    for item in node
                        .children()
                        .filter(|c| c.has_tag_name("gammagroup"))
                        .take(64)
                    {
                        let Some(id) = item.attribute("id").filter(|s| s.len() <= 64) else {
                            continue;
                        };
                        let mut values = item.attribute("value").unwrap_or("").split(',');
                        let gain = std::array::from_fn(|_| {
                            values
                                .next()
                                .and_then(|s| s.trim().parse::<i16>().ok())
                                .unwrap_or(0)
                        });
                        theme.groups.insert(
                            id.to_ascii_lowercase(),
                            (
                                gain,
                                item.attribute("gray")
                                    .and_then(|s| s.parse().ok())
                                    .unwrap_or(0),
                            ),
                        );
                    }
                    if !theme.name.is_empty() {
                        out.themes.push(theme);
                    }
                }
                "color" => {
                    out.colors.insert(value("id"), value("value"));
                }
                "layout" if value("id") == "normal" => {
                    if out.background.is_empty() {
                        out.background = value("background");
                    }
                    if out.player.is_none() {
                        out.player = layout::Player::parse(node);
                    }
                }
                "layer"
                    if out.layer.is_empty()
                        && matches!(
                            value("id").as_str(),
                            "background" | "bg" | "main.background"
                        )
                        && node.parent_element().is_some_and(|parent| {
                            parent.tag_name().name().eq_ignore_ascii_case("layout")
                                && parent.attributes().any(|a| {
                                    a.name().eq_ignore_ascii_case("id")
                                        && a.value().eq_ignore_ascii_case("normal")
                                })
                        }) =>
                {
                    out.layer = value("image");
                }
                "button" | "togglebutton" | "slider" if attr("image").is_some() => {
                    let mut action = value("action");
                    let image = value("image");
                    if action.is_empty() || image.contains("shade") {
                        continue;
                    }
                    if action == "toggle" {
                        action = value("param");
                    }
                    if matches!(action.as_str(), "shuffle" | "repeat" | "eq" | "pl") {
                        out.buttons.insert(
                            format!("{action}.on"),
                            (value("activeimage"), value("activedownimage")),
                        );
                    }
                    out.buttons.insert(action, (image, value("downimage")));
                }
                _ => (),
            }
        }
    }
    Some(out)
}

impl Elements {
    fn color(&self, keys: &[&str]) -> Option<u32> {
        keys.iter().find_map(|key| {
            let mut v = self.colors.get(*key)?;
            for _ in 0..8 {
                if let Some(hex) = v.strip_prefix('#').filter(|s| s.len() == 6) {
                    return u32::from_str_radix(hex, 16).ok();
                }
                if v.contains(',') {
                    let mut rgb = v.split(',').map(|n| n.trim().parse::<u8>().ok());
                    return Some(u32::from_be_bytes([
                        0,
                        rgb.next()??,
                        rgb.next()??,
                        rgb.next()??,
                    ]));
                }
                v = self.colors.get(v)?;
            }
            None
        })
    }
}

pub(super) fn decode(files: Assets) -> Option<Skin> {
    let root = files
        .keys()
        .filter(|p| *p == "skin.xml" || p.ends_with("/skin.xml"))
        .min_by_key(|p| p.len())?
        .strip_suffix("skin.xml")?;
    if root.len() > 512 {
        return None;
    }
    let mut e = elements(&files, root)?;
    // ClassicPro supplies sprite definitions in an external engine. Read its fixed sheet locally.
    let cpro = files.contains_key(&format!("{root}mainframe.png"))
        && files.contains_key(&format!("{root}buttons.png"));
    let cpro2 = files.contains_key(&format!("{root}classicpro.xml"))
        && ["sui/sui_eq.png", "sui_eq.png"]
            .iter()
            .any(|f| files.contains_key(&format!("{root}{f}")));
    if cpro2 {
        e.bitmaps.insert(
            "classicpro.art".into(),
            Bitmap::region("sui/art_notfound.png", 25, 25, 450, 450),
        );
        e.bitmaps.insert(
            "classicpro.title".into(),
            Bitmap::region("frame_player.png", 0, 0, 338, 28),
        );
    }
    if cpro {
        for (i, action) in ["previous", "play", "pause", "stop", "next"]
            .iter()
            .enumerate()
        {
            for (suffix, y) in [("", 28), (".pressed", 56)] {
                e.bitmaps.insert(
                    format!("player.button.{action}{suffix}"),
                    Bitmap::region("buttons.png", 28 * i as u32, y, 27, 27),
                );
            }
        }
        e.bitmaps.insert(
            "classicpro.frame".into(),
            Bitmap::region("mainframe.png", 0, 26, 141, 45),
        );
    }
    // MainFrame uses Wasabi-prefixed elements outside standalone XML namespaces.
    if e.bitmaps.contains_key("drawer.eq.bg") {
        for (part, x) in [(".left", 0), ("", 10), (".right", 43)] {
            e.bitmaps
                .entry(format!("wasabi.frame.top{part}"))
                .or_insert_with(|| Bitmap::region("window/titlebar.png", x, 0, 10, 18));
        }
    }
    let mut remaining = super::MAX_PIXELS;
    let mut cache = BTreeMap::new();
    let mut sprite = |id: &str, w, h| {
        let bitmap = e.bitmaps.get(id);
        let file = bitmap.map_or(id, |b| b.file.as_str());
        if file.contains([':', '@']) || file.starts_with('/') || file.split('/').any(|p| p == "..")
        {
            return None;
        }
        if !file.ends_with(".png") && !file.ends_with(".bmp") {
            return None;
        }
        let bytes = files.get(&format!("{root}{file}"))?;
        let img = cache
            .entry(file.to_owned())
            .or_insert_with(|| {
                let img = super::decode_image(bytes, remaining, false)?;
                remaining -= u64::from(img.width()) * u64::from(img.height());
                Some(img)
            })
            .as_ref()?;
        let [x, y, width, height] = bitmap.map_or([None; 4], |b| b.rect);
        let (x, y) = (x.unwrap_or(0), y.unwrap_or(0));
        let (width, height) = (width.unwrap_or(img.width()), height.unwrap_or(img.height()));
        if w == 0 && h == 0 {
            // Some original regions extend past the last pixel of the sheet.
            let width = width.min(img.width().checked_sub(x)?);
            let height = height.min(img.height().checked_sub(y)?);
            return (width > 0 && height > 0 && width <= 900 && height <= 450)
                .then(|| crop_imm(img, x, y, width, height).to_image());
        }
        if width == 0
            || height == 0
            || x.checked_add(width)? > img.width()
            || y.checked_add(height)? > img.height()
        {
            return None;
        }

        if w < 25 && (width > height * 2 || height > width * 2) {
            return None;
        }
        let view = crop_imm(img, x, y, width, height);
        let scaled = thumbnail(&*view, w, h);
        scaled.pixels().any(|p| p[3] > 32).then_some(scaled)
    };
    let frame = [
        "player.normal.background",
        "player.main.background",
        "player.background",
        e.background.as_str(),
        e.layer.as_str(),
        "main.background",
        "main.bg",
        "player.main",
        "main",
        "background",
        "window/main.png",
        "player/mainbase.png",
        "player/background.png",
        "main.png",
        "background.png",
        "classicpro.frame",
        "mainframe.png",
        "player.main.bg",
        "wasabi.frame.basetexture",
        "wasabi.button.middle",
        "wasabi.button.center",
    ]
    .into_iter()
    .find_map(|id| sprite(id, 275, 116));
    let bg = e.color(&[
        "wasabi.list.background",
        "studio.list.background",
        "color.display.bg",
    ]);
    let ink = e.color(&["wasabi.list.text", "studio.list.text", "display.text"]);
    let mut skin = super::load_wsz(include_bytes!("../../../../resources/Afterglow.wsz"))?;
    let accent = e
        .color(&["wasabi.list.text.current", "font.display", "display.text"])
        .or(ink)
        .unwrap_or(0xb7dcff);
    let bg = bg.unwrap_or(0x111923);
    for (key, c) in [
        ("NORMALBG", bg),
        ("NORMAL", ink.unwrap_or(0xffffff)),
        ("CURRENT", accent),
        (
            "SELECTEDBG",
            e.color(&[
                "wasabi.list.text.selected.background",
                "studio.list.item.selected",
            ])
            .unwrap_or(0x426799),
        ),
    ] {
        skin.colors.insert(key.into(), c);
    }
    // Keep contrast on the native displays even when the playlist is light.
    let [_, r, g, b] = bg.to_be_bytes();
    let mut tint = [r, g, b];
    if let Some(img) = &frame {
        let sample = img.get_pixel(137, 58);
        if sample[3] > 128 {
            for (ch, &v) in tint.iter_mut().zip(&sample.0) {
                *ch = ch.midpoint(v);
            }
        }
    }
    for sheet in skin.images.values_mut() {
        for p in sheet.pixels_mut() {
            let [r, g, b, _] = p.0;
            let gray = (u32::from(r) * 2 + u32::from(g) * 5 + u32::from(b)) / 8;
            for (ch, t) in p.0[..3].iter_mut().zip(tint) {
                *ch = (gray * (176 + u32::from(t)) / 255).min(255) as u8;
            }
        }
    }
    skin.palette.clear();
    let mut used = false;
    if let Some(img) = frame {
        let main = skin.images.get_mut("MAIN")?;
        for (x, y, p) in img.enumerate_pixels() {
            if y >= 14
                && !(y < 65 && (18..105).contains(&x) || y < 55 && x >= 106 || y >= 86 && x >= 245)
            {
                image::Pixel::blend(main.get_pixel_mut(x, y), p);
            }
        }
        used = true;
    }
    let main = skin.images.remove("MAIN")?;
    for target in super::sprites::catalog() {
        let (x, y, w, h) = (target.x, target.y, target.width, target.height);
        let name = target.name.strip_suffix("_P").unwrap_or(&target.name);
        let pressed = name != target.name;
        if pressed && target.sheet == "CBUTTONS" {
            continue;
        }
        let action = match name {
            "SHUF_OFF" => "shuffle",
            "SHUF_ON" => "shuffle.on",
            "REP_OFF" => "repeat",
            "REP_ON" => "repeat.on",
            "EQ_OFF" => "eq",
            "EQ_ON" => "eq.on",
            "PL_OFF" => "pl",
            "PL_ON" => "pl.on",
            "PREV" => "previous",
            "PLAY" => "play",
            "PAUSE" => "pause",
            "NEXT" => "next",
            "STOP" => "stop",
            "EJECT" => "eject",
            "POS_THUMB" => "seek",
            "VOL_THUMB" => "volume",
            "BAL_THUMB" => "balance",
            _ => continue,
        };
        let short = if action == "previous" { "prev" } else { action };
        let button = e.buttons.get(action).or_else(|| e.buttons.get(short));
        let image = button.map_or("", |(normal, down)| {
            if pressed && !down.is_empty() {
                down
            } else {
                normal
            }
        });
        let ids = [
            image.to_owned(),
            format!("player.button.{action}"),
            format!("player.main.{action}"),
            format!("button.{action}"),
            format!("{action}button"),
            format!("player.shade.{short}"),
            format!("player/button{action}.png"),
            format!("shade.button.{action}"),
        ];
        let Some((id, normal)) = ids
            .iter()
            .find_map(|id| sprite(id, w, h).map(|img| (id, img)))
        else {
            continue;
        };
        let sheet = skin.images.get_mut(target.sheet)?;
        if target.sheet != "CBUTTONS" {
            image::imageops::overlay(sheet, &normal, x.into(), y.into());
            used = true;
            continue;
        }
        let pressed = button
            .filter(|(image, _)| image == id)
            .and_then(|b| sprite(&b.1, w, h))
            .or_else(|| sprite(&format!("{id}.pressed"), w, h))
            .unwrap_or_else(|| image::imageops::brighten(&normal, -32));
        for (y, img) in [(0, &normal), (h, &pressed)] {
            for (dx, dy, p) in img.enumerate_pixels() {
                let mut back = *main.get_pixel(16 + x + dx, 88 + dy);
                image::Pixel::blend(&mut back, p);
                sheet.put_pixel(x + dx, y + dy, back);
            }
        }
        used = true;
    }
    skin.images.insert("MAIN".into(), main);
    // Winamp Modern has distinct normal, drawer, playlist and shade sheets.
    // Only collect bounded bitmap regions. No layout scripts are evaluated.
    if [
        "player.main.left",
        "player.pl.topleft",
        "drawer.eq.bg",
        "shade.bg.left",
    ]
    .iter()
    .all(|id| e.bitmaps.contains_key(*id))
    {
        let mut atlas = BTreeMap::new();
        let mut pixels = 1_048_576u32;
        for (id, b) in &e.bitmaps {
            let [_, _, Some(w), Some(h)] = b.rect else {
                continue;
            };
            if w > 512
                || h > 200
                || id.len() > 80
                || id.ends_with(".hover")
                || !([
                    "player.",
                    "drawer.",
                    "wasabi.frame.top",
                    "wasabi.button.",
                    "wasabi.menubar.",
                    "button.menu.",
                    "shade.",
                    "bitmapfont.player.",
                ]
                .iter()
                .any(|prefix| id.starts_with(prefix)))
            {
                continue;
            }
            if pixels < w * h || atlas.len() >= 512 {
                break;
            }
            if let Some(img) = sprite(id, 0, 0) {
                pixels -= w * h;
                skin.gamma_groups.insert(id.clone(), b.group.clone());
                atlas.insert(id.clone(), img);
            }
        }
        if [
            ("player.main.left", (180, 126)),
            ("drawer.eq.bg", (318, 89)),
            ("player.button.play", (30, 29)),
            ("player.pl.topleft", (6, 5)),
            ("shade.bg.left", (303, 25)),
        ]
        .iter()
        .all(|(key, size)| atlas.get(*key).is_some_and(|im| im.dimensions() == *size))
        {
            skin.images.extend(atlas);
            skin.modern_themes = e.themes;
        }
    }
    if cpro2 && !skin.images.contains_key("player.main.left") {
        skin.wal_layout = layout::classic_pro_two(|id| sprite(id, 0, 0));
        used |= skin.wal_layout.is_some();
    } else if cpro && !skin.images.contains_key("player.main.left") {
        skin.wal_layout = layout::classic_pro(|id| sprite(id, 0, 0));
    }
    if skin.wal_layout.is_none()
        && !skin.images.contains_key("player.main.left")
        && let Some(player) = e.player
    {
        skin.wal_layout = player.render(|id| sprite(id, 0, 0));
    }
    used.then_some(skin)
}
