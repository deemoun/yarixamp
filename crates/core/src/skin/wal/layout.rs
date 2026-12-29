//! Fixed Wasabi players with direct child controls and no script dependencies.
use super::BTreeMap;
use image::RgbaImage;

#[derive(Default)]
pub struct Layout {
    pub regions: BTreeMap<String, [u32; 4]>,
    pub parts: BTreeMap<String, RgbaImage>,
}

// ClassicPro 1.x stores fixed sheets and references an external engine for their coordinates.
pub(super) fn classic_pro(mut sprite: impl FnMut(&str) -> Option<RgbaImage>) -> Option<Layout> {
    let mut layout = Layout::default();
    for (key, widths, heights) in [
        ("mainframe", &[329][..], &[190][..]),
        ("buttons", &[297, 332], &[198]),
        ("seekvol", &[97], &[94]),
        ("eq", &[436], &[120]),
        ("comp_but", &[521], &[71, 82]),
        ("suiframe", &[247, 272], &[120]),
    ] {
        let sheet = sprite(&format!("{key}.png"))?;
        if !widths.contains(&sheet.width()) || !heights.contains(&sheet.height()) {
            return None;
        }
        layout.parts.insert(key.into(), sheet);
    }
    for (file, size) in [
        ("pledit.bmp", (69, 71)),
        ("pb_status.png", (24, 50)),
        ("numfont.png", (240, 93)),
    ] {
        if let Some(sheet) = sprite(file).filter(|image| image.dimensions() == size) {
            layout.parts.insert(file.into(), sheet);
        }
    }
    Some(layout)
}

// ClassicPro 2 shares SUI panels, but the player sheets depend on the layout.
pub(super) fn classic_pro_two(mut sprite: impl FnMut(&str) -> Option<RgbaImage>) -> Option<Layout> {
    let mut layout = Layout::default();
    let mut add = |key: &str, file: &str, size| {
        let sheet = sprite(file).filter(|im| im.dimensions() == size)?;
        layout.parts.insert(key.into(), sheet);
        Some(())
    };
    if add("buttons", "playback_area.png", (483, 225)).is_some() {
        add("mainframe", "classicpro.title", (338, 28))?;
        add("seekvol", "infoseek.png", (267, 245))?;
        add("eq", "sui_eq.png", (435, 118))?;
        add("scroll", "sui_scrollbars.png", (117, 75))?;
        add("tabs", "sui_tab_icons.png", (229, 77))?;
        add("comp_but", "sui_comp_buttons.png", (607, 119))?;
        add("suiframe", "sui.png", (353, 79))?;
    } else {
        if add("buttons", "playbuttons.png", (395, 98)).is_some() {
            add("mainframe", "base.png", (50, 50))?;
            add("art", "classicpro.art", (450, 450));
            add("title", "titlebuttons.png", (230, 32))?;
            add("seekvol", "seek.png", (71, 38))?;
            add("volume", "vol.png", (71, 26))?;
            add("tabs", "sui/sui_tab_icons.png", (229, 25))?;
        } else {
            add("mainframe", "mainframe.png", (329, 190))?;
            add("overlay", "mainframe_overlay.png", (329, 190))?;
            add("buttons", "buttons.png", (362, 198))?;
            add("seekvol", "seekvol.png", (97, 121))?;
            add("tabs", "sui/sui_tab_icons.png", (229, 77))?;
        }
        add("eq", "sui/sui_eq.png", (436, 120))?;
        add("scroll", "sui/scrollbars.png", (117, 61))?;
        add("comp_but", "sui/sui_comp_buttons.png", (607, 119))?;
        add("suiframe", "sui/sui.png", (353, 79))?;
    }
    Some(layout)
}

const REQUIRED: [&str; 8] = [
    "play", "pause", "prev", "next", "stop", "title", "seek", "volume",
];

pub(super) struct Player {
    size: [u32; 2],
    items: Vec<Item>,
}

struct Item {
    key: String,
    image: String,
    active: String,
    rect: [i32; 4],
    relative: [bool; 2],
    vertical: bool,
}

fn attr<'a>(node: roxmltree::Node<'a, '_>, name: &str) -> &'a str {
    node.attributes()
        .find(|a| a.name().eq_ignore_ascii_case(name))
        .map_or("", |a| a.value().trim())
}

impl Player {
    pub(super) fn parse(node: roxmltree::Node<'_, '_>) -> Option<Self> {
        let mut player = Player {
            size: ["w", "h"].map(|k| attr(node, k).parse().unwrap_or(0)),
            items: Vec::new(),
        };
        if player.size[0] > 900 || player.size[1] > 450 {
            return None;
        }
        let background = attr(node, "background");
        if !background.is_empty() {
            player.items.push(Item {
                key: "layer".into(),
                image: background.to_ascii_lowercase().replace('\\', "/"),
                active: String::new(),
                rect: [0; 4],
                vertical: false,
                relative: [false; 2],
            });
        }
        for n in node.children().filter(|n| n.is_element()) {
            let value = |key| attr(n, key).to_ascii_lowercase();
            if attr(n, "ghost") == "1" || attr(n, "visible") == "0" {
                continue;
            }
            let tag = n.tag_name().name().to_ascii_lowercase();
            let key = match tag.as_str() {
                "layer" => "layer",
                "text" if value("id") == "moreinfo" || value("display") == "songname" => "title",
                "text" if value("display") == "time" => "time",
                "vis" => "vis",
                "button" | "togglebutton" | "slider" => match value("action").as_str() {
                    "prev" | "previous" => "prev",
                    "play" => "play",
                    "pause" => "pause",
                    "stop" => "stop",
                    "next" => "next",
                    "eject" => "eject",
                    "volume" => "volume",
                    "seek" => "seek",
                    "toggle" => match value("param").as_str() {
                        "guid:pl" | "pl" | "pledit" => "pl",
                        "guid:ml" | "ml" => "ml",
                        "eq" => "eq",
                        _ => continue,
                    },
                    "" if value("id") == "volume.att" => "mute",
                    "" | "shuffle" | "repeat" => match value("id").as_str() {
                        "shuffle" => "shuffle",
                        "repeat" => "repeat",
                        _ => continue,
                    },
                    _ => continue,
                },
                _ => continue,
            };
            if player.items.len() >= 64 {
                return None;
            }
            let image = if tag == "slider" { "thumb" } else { "image" };
            let mut rect =
                ["x", "y", "w", "h"].map(|k| attr(n, k).parse::<i16>().map_or(0, i32::from));
            if key == "title" && value("valign") == "top" {
                rect[3] = rect[3].min(16);
            }
            player.items.push(Item {
                key: key.into(),
                image: value(image).replace('\\', "/"),
                active: value("activeimage").replace('\\', "/"),
                rect,
                vertical: value("orientation") == "vertical",
                relative: ["relatx", "relaty"].map(|k| attr(n, k) == "1"),
            });
        }
        REQUIRED
            .iter()
            .all(|key| player.items.iter().any(|i| i.key == *key))
            .then_some(player)
    }

    pub(super) fn render(
        &self,
        mut sprite: impl FnMut(&str) -> Option<RgbaImage>,
    ) -> Option<Layout> {
        let mut out = Layout::default();
        let [mut w, mut h] = self.size;
        let mut budget = 1_048_576u32;
        let mut load = |id: &str| {
            if id.is_empty() || id.len() > 512 {
                return None;
            }
            let img = sprite(id)?;
            budget = budget.checked_sub(img.width() * img.height())?;
            Some(img)
        };
        for item in &self.items {
            let key = item.key.as_str();
            let [mut x, mut y, mut width, mut height] = item.rect;
            let img = if matches!(key, "title" | "time" | "vis") {
                None
            } else {
                let Some(img) = load(&item.image) else {
                    continue;
                };
                if key == "layer" && !out.parts.contains_key("base") {
                    if img.width() < 180 || img.height() < 80 {
                        continue;
                    }
                    if w == 0 {
                        w = img.width();
                    }
                    if h == 0 {
                        h = img.height();
                    }
                    if !(180..=900).contains(&w) || !(80..=450).contains(&h) || h > w {
                        return None;
                    }
                    out.parts.insert("base".into(), RgbaImage::new(w, h));
                }
                if key != "volume" && key != "seek" {
                    width = img.width() as i32;
                    height = img.height() as i32;
                } else if item.vertical {
                    if key != "volume"
                        || width != img.width() as i32
                        || height <= img.height() as i32
                    {
                        continue;
                    }
                } else if width <= img.width() as i32 || height < img.height() as i32 {
                    continue;
                }
                Some(img)
            };
            if item.relative[0] {
                x += w as i32;
            }
            if item.relative[1] {
                y += h as i32;
            }
            if key == "layer" {
                image::imageops::overlay(out.parts.get_mut("base")?, &img?, x.into(), y.into());
                continue;
            }
            if x < 0
                || y < 0
                || width < 4
                || height < 4
                || x + width > w as i32
                || y + height > h as i32
            {
                continue;
            }
            if let Some(img) = img {
                if !item.active.is_empty()
                    && let Some(active) = load(&item.active)
                    && active.dimensions() == img.dimensions()
                {
                    out.parts.insert(format!("{key}.on"), active);
                }
                out.parts.insert(key.into(), img);
            }
            out.regions.insert(
                key.into(),
                [x as u32, y as u32, width as u32, height as u32],
            );
        }
        let base = out.parts.get("base")?;
        if !base.pixels().any(|p| p[3] > 32) {
            return None;
        }
        REQUIRED
            .iter()
            .all(|key| out.regions.contains_key(*key))
            .then_some(out)
    }
}
