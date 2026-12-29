use std::{
    fs::{self, File},
    io::Write,
    path::Path,
};
use yarixamp_core::skin;
use zip::{ZipWriter, write::SimpleFileOptions};

#[test]
fn embedded_afterglow_skin() {
    let bytes = include_bytes!("../../../resources/Afterglow.wsz");
    let skin = skin::load_wsz(bytes).unwrap();
    assert_eq!(skin.images["MAIN"].dimensions(), (275, 116));
    assert!(skin::load_wsz(&bytes[..20]).is_none());
}

#[test]
fn reference_pixels() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../resources");
    let skin = skin::load(&root.join("Afterglow.wsz")).unwrap();
    assert_eq!(skin.scale, 1);
    assert_eq!(skin.images.len(), 15);
    let mut hasher = crc32fast::Hasher::new();
    for sheet in skin.images.values() {
        hasher.update(sheet.as_raw());
    }
    assert_eq!(hasher.finalize(), 0x72494455);
    assert_eq!(skin.colors["NORMAL"], 0xbbc7ef);
    assert_eq!(skin.palette.len(), 24);
}

#[test]
fn hd_archive() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("hd.msz");
    let mut zip = ZipWriter::new(File::create(&path).unwrap());
    zip.start_file("MAIN.PNG", SimpleFileOptions::default())
        .unwrap();
    let mut png = std::io::Cursor::new(Vec::new());
    image::RgbaImage::new(1100, 464)
        .write_to(&mut png, image::ImageFormat::Png)
        .unwrap();
    zip.write_all(png.get_ref()).unwrap();
    zip.finish().unwrap();
    let skin = skin::load(&path).unwrap();
    assert_eq!(skin.scale, 4);
    assert_eq!(skin.images["MAIN"].dimensions(), (1100, 464));
}

#[test]
fn sprite_and_font_tables() {
    let sprites = skin::sprites::catalog();
    let unique: std::collections::HashSet<_> = sprites.iter().map(|s| (s.sheet, &s.name)).collect();
    assert_eq!(unique.len(), 264);
    let last = sprites
        .iter()
        .find(|s| s.name == "EQ_SLIDER_BG_27")
        .unwrap();
    assert_eq!(
        (last.x, last.y, last.width, last.height),
        (208, 229, 14, 63)
    );
    let font = skin::font::bitmap_font();
    assert_eq!(font.cells[&'А'], font.cells[&'A']);
    assert_eq!(font.cells[&'З'], [1, 3]);
    assert_eq!(font.cells[&'#'], [1, 30]);
    for (text, plain) in [
        ("—–−", "---"),
        ("«»“”", "\"\"\"\""),
        ("‘’", "''"),
        ("\u{a0}", " "),
    ] {
        for (a, b) in text.chars().zip(plain.chars()) {
            assert_eq!(font.cells[&a], font.cells[&b]);
        }
    }
    assert_eq!(font.tall[&'Б'], [30, 16, 28, 18, 18, 28]);
    assert_eq!(font.short[&'Б'], [30, 16, 28, 18, 30, 0]);
}

#[test]
fn region_preserves_complete_polygons() {
    let masks = skin::regions(
        "[Normal]\rNumPoints=3,4,9999999999999999999999\rPointList=0,0,10,0 ; corner\rPointList=5,5,0,0,0,4,4,4,4,0\n[WindowShade]\nNumPoints=3\nPointList=0,0,NaN,4,3,0",
    );
    assert_eq!(masks["normal"].len(), 2);
    assert_eq!(masks["normal"][0][2], [5., 5.]);
    assert!(!masks.contains_key("windowshade"));
}

fn rle4() -> Vec<u8> {
    let mut bmp = vec![0; 62];
    bmp[..2].copy_from_slice(b"BM");
    bmp[10] = 62;
    bmp[14] = 40;
    bmp[18] = 5;
    bmp[22] = 2;
    bmp[26] = 1;
    bmp[28] = 4;
    bmp[30] = 2;
    bmp[46] = 2;
    bmp[60] = 255;
    // Bottom absolute run with a pad byte. Top row skips the first two pixels.
    bmp.extend([0, 5, 0x10, 0x10, 0x10, 0, 0, 0, 0, 2, 2, 0, 3, 0x11, 0, 1]);
    bmp
}

#[test]
fn rle4_delta_padding_and_limits() {
    let mut bmp = rle4();
    let image = skin::bitmap(&bmp, 10).unwrap();
    assert_eq!(
        image.pixels().map(|p| p[0]).collect::<Vec<_>>(),
        [0, 0, 255, 255, 255, 255, 0, 255, 0, 255]
    );
    assert!(skin::bitmap(&bmp, 9).is_none());
    assert!(skin::bitmap(&bmp[..71], 10).is_none());
    bmp[18..22].copy_from_slice(&8192u32.to_le_bytes());
    assert!(skin::bitmap(&bmp, 1 << 20).is_none());
}

#[test]
fn archives_are_bounded_and_never_extracted() {
    let folder = std::env::temp_dir().join(format!("yarixamp-skin-{}", std::process::id()));
    fs::create_dir(&folder).unwrap();
    let path = folder.join("skin.wsz");
    let archive = |name: &str, data: &[u8]| {
        let mut zip = ZipWriter::new(File::create(&path).unwrap());
        zip.start_file("Theme/mAiN.Bmp", SimpleFileOptions::default())
            .unwrap();
        zip.write_all(&rle4()).unwrap();
        zip.start_file(name, SimpleFileOptions::default()).unwrap();
        zip.write_all(data).unwrap();
        zip.finish().unwrap();
    };
    archive("Theme/PLEDIT.txt", b"Font=Test\r\nNormal=#aabbcc");
    let loaded = skin::load(&path).unwrap();
    assert_eq!(loaded.font.as_deref(), Some("Test"));
    assert_eq!(loaded.colors["NORMAL"], 0xaabbcc);
    assert_eq!(loaded.images["MAIN"].width(), 5);
    assert!(!folder.join("Theme").exists());
    archive("../escape.txt", b"unsafe");
    assert!(skin::load(&path).is_none());
    archive("Theme/REGION.txt", &vec![0; (1 << 20) + 1]);
    assert!(skin::load(&path).is_none());
    fs::write(&path, b"not a zip").unwrap();
    assert!(skin::load(&path).is_none());
    fs::remove_file(path).unwrap();
    fs::remove_dir(folder).unwrap();
}

#[test]
fn font_profile_uses_visible_strokes() {
    let mut cells = [0u8; 360];
    for y in 0..5 {
        let p = 120 + y * 20;
        cells[p..p + 4].copy_from_slice(&[0, 100 + y as u8, 0, 255]);
        cells[p + 4..p + 8].copy_from_slice(&[255, 255, 255, 0]);
    }
    let (colors, short) = skin::font::profile(&cells);
    assert!(short);
    assert_eq!(colors, [0x6400, 0x6500, 0x6600, 0x6700, 0x6800, 0x6800]);
    cells[340..344].copy_from_slice(&[255, 0, 0, 255]);
    let (colors, short) = skin::font::profile(&cells);
    assert!(!short);
    assert_eq!(colors[5], 0xff0000);
}

#[test]
fn modern_assets_are_local_bounded_and_mapped_to_transport() {
    let archive = |manifest: &str, extra: &str| {
        let mut zip = ZipWriter::new(std::io::Cursor::new(Vec::new()));
        let mut png = std::io::Cursor::new(Vec::new());
        image::RgbaImage::from_fn(2, 1, |x, _| {
            if x == 0 {
                image::Rgba([0, 255, 255, 255])
            } else {
                image::Rgba([255, 0, 255, 255])
            }
        })
        .write_to(&mut png, image::ImageFormat::Png)
        .unwrap();
        let definitions = br#"<include file="controls.xml"/>
            <bitmap id="go" file="Art\buttons.png" x="0" w="1" h="1"/>
            <bitmap id="pressed" file="art/buttons.png" x="1" w="1" h="1"/>
            <bitmap id="local" file="local.png" x="1" w="1" h="1"/>
            <color id="base" value="30,60,90"/><color id="wasabi.list.background" value="base"/>"#;
        for (name, data) in [
            ("Theme/SKIN.xml", manifest.as_bytes()),
            ("Theme/xml/controls.xml", definitions.as_slice()),
            ("Theme/ART/BUTTONS.PNG", png.get_ref()),
            ("Theme/xml/local.png", png.get_ref()),
            (extra, b"ignored".as_slice()),
        ] {
            zip.start_file(name, SimpleFileOptions::default()).unwrap();
            zip.write_all(data).unwrap();
        }
        zip.finish().unwrap().into_inner()
    };
    let manifest = r#"<WasabiXML><include file="xml/controls.xml"/><button action="PLAY" image="Go" downImage="pressed"/><script file="run.maki"/></WasabiXML>"#;
    let bytes = archive(manifest, "Theme/run.maki");
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("Example.WAL");
    fs::write(&path, &bytes).unwrap();
    let loaded = skin::load(&path).unwrap();
    assert_eq!(loaded.colors["NORMALBG"], 0x1e3c5a);
    assert_eq!(
        loaded.images["CBUTTONS"].get_pixel(23, 0).0,
        [0, 255, 255, 255]
    );
    assert_eq!(
        loaded.images["CBUTTONS"].get_pixel(23, 18).0,
        [255, 0, 255, 255]
    );
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    for (body, sheet, x, y) in [
        (
            r#"<layout id="normal"><layer id="bg" image="local"/></layout>"#,
            "MAIN",
            130,
            70,
        ),
        (
            r#"<togglebutton action="SHUFFLE" image="go" activeImage="local"/>"#,
            "SHUFREP",
            28,
            30,
        ),
        (
            r#"<togglebutton action="TOGGLE" param="PL" image="local"/>"#,
            "SHUFREP",
            23,
            61,
        ),
        (
            r#"<slider action="SEEK" image="go" downImage="local"/>"#,
            "POSBAR",
            278,
            0,
        ),
        (
            r#"<slider action="VOLUME" image="local"/>"#,
            "VOLUME",
            15,
            422,
        ),
    ] {
        let xml = format!(r#"<WasabiXML><include file="xml/controls.xml"/>{body}</WasabiXML>"#);
        let loaded = skin::load_wal(&archive(&xml, "Theme/run.maki")).unwrap();
        assert_eq!(
            loaded.images[sheet].get_pixel(x, y).0,
            [255, 0, 255, 255],
            "{body}"
        );
    }
    assert!(skin::load_wal(&archive(manifest, "../bad.xml")).is_none());
    for bad in [
        "<WasabiXML>",
        r#"<WasabiXML><include file="https://example.invalid/skin.xml"/></WasabiXML>"#,
        r#"<WinampAbstractionLayer><bitmap id="player.button.play" file="art/buttons.png" x="4294967295" w="1"/></WinampAbstractionLayer>"#,
        r#"<!DOCTYPE skin [<!ENTITY x "test">]><WasabiXML><include file="xml/controls.xml"/><button action="PLAY" image="go"/></WasabiXML>"#,
    ] {
        assert!(skin::load_wal(&archive(bad, "Theme/run.maki")).is_none());
    }
}

#[test]
fn fixed_wal_requires_a_bounded_complete_player() {
    let load = |play_x, volume| {
        let mut zip = ZipWriter::new(std::io::Cursor::new(Vec::new()));
        let xml = String::from(
            r#"<WasabiXML><include file="player.xml"/>
            <bitmap id="main" file="base.png"/>
            <bitmap id="key" file="base.png" w="16" h="16"/></WasabiXML>"#,
        );
        let layout = format!(
            r#"<layout id="normal" background="main">
            <button action="play" image="key" x="{play_x}" y="-20" relatY="1"/>
            <button action="pause" image="key" x="40"/>
            <button action="stop" image="key" x="60"/>
            <button action="next" image="key" x="80"/>
            <button action="prev" image="key" x="100"/>
            <text display="songname" x="20" y="25" w="170" h="16"/>
            <slider action="seek" thumb="key" y="50" w="210" h="16"/>
            <slider action="volume" thumb="{volume}" x="240" w="16" h="90" orientation="vertical"/>
            </layout>"#
        );
        for (name, data) in [("skin.xml", xml), ("player.xml", layout)] {
            zip.start_file(name, SimpleFileOptions::default()).unwrap();
            zip.write_all(data.as_bytes()).unwrap();
        }
        zip.start_file("base.png", SimpleFileOptions::default())
            .unwrap();
        let mut png = std::io::Cursor::new(Vec::new());
        image::RgbaImage::from_pixel(320, 160, image::Rgba([1, 2, 3, 255]))
            .write_to(&mut png, image::ImageFormat::Png)
            .unwrap();
        zip.write_all(png.get_ref()).unwrap();
        skin::load_wal(&zip.finish().unwrap().into_inner())
            .unwrap()
            .wal_layout
    };
    let layout = load(12, "key").unwrap();
    assert_eq!(layout.regions["play"], [12, 140, 16, 16]);
    assert_eq!(layout.regions["volume"], [240, 0, 16, 90]);
    assert_eq!(layout.parts["base"].dimensions(), (320, 160));
    assert!(load(317, "key").is_none());
    assert!(load(12, "https://example.invalid/vol.png").is_none());
}

#[test]
fn classic_pro_validates_the_complete_sheet_set() {
    let load = |eq_width, two| {
        let mut zip = ZipWriter::new(std::io::Cursor::new(Vec::new()));
        zip.start_file("Theme/skin.xml", SimpleFileOptions::default())
            .unwrap();
        zip.write_all(br#"<WasabiXML><include file="@COLORTHEMESPATH@/../../Plugins/classicPro/engine/load.xml"/></WasabiXML>"#).unwrap();
        let sheets: &[(&str, u32, u32)] = if two {
            zip.start_file("Theme/ClassicPro.xml", SimpleFileOptions::default())
                .unwrap();
            zip.write_all(br#"<ClassicPro version="2.00" engine="two"/>"#)
                .unwrap();
            &[
                ("main", 275, 116),
                ("base", 50, 50),
                ("titlebuttons", 230, 32),
                ("playbuttons", 395, 98),
                ("vol", 71, 26),
                ("seek", 71, 38),
                ("SUI/sui_eq", eq_width, 120),
                ("SUI/sui", 353, 79),
                ("SUI/sui_comp_buttons", 607, 119),
                ("SUI/sui_tab_icons", 229, 25),
                ("SUI/scrollbars", 117, 61),
            ]
        } else {
            &[
                ("mainframe", 329, 190),
                ("buttons", 332, 198),
                ("eq", eq_width, 120),
                ("comp_but", 521, 82),
                ("suiframe", 272, 120),
                ("seekvol", 97, 94),
                ("numfont", 2, 1),
            ]
        };
        for &(name, w, h) in sheets {
            zip.start_file(format!("Theme/{name}.PNG"), SimpleFileOptions::default())
                .unwrap();
            let mut png = std::io::Cursor::new(Vec::new());
            image::RgbaImage::from_pixel(w, h, image::Rgba([45, 91, 160, 255]))
                .write_to(&mut png, image::ImageFormat::Png)
                .unwrap();
            zip.write_all(png.get_ref()).unwrap();
        }
        skin::load_wal(&zip.finish().unwrap().into_inner()).unwrap()
    };
    let layout = load(436, false).wal_layout.unwrap();
    assert_eq!(layout.parts["mainframe"].dimensions(), (329, 190));
    assert_eq!(layout.parts["eq"].dimensions(), (436, 120));
    assert_eq!(layout.parts["comp_but"].dimensions(), (521, 82));
    assert!(!layout.parts.contains_key("numfont.png"));
    let two = load(436, true).wal_layout.unwrap();
    assert_eq!(two.parts["buttons"].dimensions(), (395, 98));
    assert_eq!(two.parts["eq"].dimensions(), (436, 120));
    assert_eq!(two.parts["suiframe"].dimensions(), (353, 79));
    assert!(load(435, true).wal_layout.is_none());
    let fallback = load(435, false);
    assert!(fallback.wal_layout.is_none());
    assert_eq!(fallback.images["MAIN"].dimensions(), (275, 116));
}
