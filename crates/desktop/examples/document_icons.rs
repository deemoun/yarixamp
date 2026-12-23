// Regenerate the classic Finder icons from the original RGBA frames on macOS.
use image::{
    Rgba, RgbaImage,
    imageops::{FilterType, resize},
};
use std::{fs, path::Path, process::Command};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn build(image: &RgbaImage, output: &Path) -> Result<()> {
    let dir = tempfile::Builder::new().suffix(".iconset").tempdir()?;
    for points in [16, 32, 128, 256, 512] {
        for scale in [1, 2] {
            let pixels = points * scale;
            let suffix = if scale == 1 { "" } else { "@2x" };
            let path = dir
                .path()
                .join(format!("icon_{points}x{points}{suffix}.png"));
            let filter = if pixels < 32 {
                FilterType::Lanczos3
            } else {
                FilterType::Nearest
            };
            resize(image, pixels, pixels, filter).save(path)?;
        }
    }
    let stage = tempfile::tempdir()?;
    let staged = stage.path().join("icon.icns");
    if !Command::new("/usr/bin/iconutil")
        .args(["-c", "icns"])
        .arg(dir.path())
        .arg("-o")
        .arg(&staged)
        .status()?
        .success()
    {
        return Err("iconutil failed".into());
    }
    let check = dir.path().join("check.iconset");
    if !Command::new("/usr/bin/iconutil")
        .args(["-c", "iconset"])
        .arg(&staged)
        .arg("-o")
        .arg(&check)
        .status()?
        .success()
    {
        return Err("The ICNS file lost the original 32 px frame".into());
    }
    let frame = image::open(check.join("icon_16x16@2x.png"))?.to_rgba8();
    // Check the 32 px PNG directly. iconutil can misread the legacy RLE frame.
    if frame.dimensions() != image.dimensions()
        || frame
            .pixels()
            .zip(image.pixels())
            .any(|(a, b)| a != b && (a[3] != 0 || b[3] != 0))
    {
        return Err(format!("Incorrect frame: {}", output.display()).into());
    }
    fs::copy(staged, output)?;
    Ok(())
}

fn main() -> Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../YarixAmp/Resources/DocumentIcons");
    for file in fs::read_dir(root.join("Source"))? {
        let path = file?.path();
        if path.extension().is_none_or(|e| e != "png") {
            continue;
        }
        let mut image = image::open(&path)?.into_rgba8();
        assert_eq!(image.dimensions(), (32, 32));
        let target = root
            .join("Choices")
            .join(path.file_name().unwrap())
            .with_extension("icns");
        build(&image, &target)?;
        if path.ends_with("winamp-icon-162.png") {
            let letters = [
                "#..#.###.",
                "#..#.#..#",
                "####.#..#",
                "#..#.#..#",
                "#..#.###.",
            ];
            for (offset, color) in [(1, [139, 0, 0, 255]), (0, [255, 199, 0, 255])] {
                for (y, row) in letters.iter().enumerate() {
                    for (x, c) in row.bytes().enumerate() {
                        if c == b'#' {
                            image.put_pixel(
                                22 + x as u32 + offset,
                                26 + y as u32 + offset,
                                Rgba(color),
                            )
                        }
                    }
                }
            }
            build(&image, &root.join("WinampSkinHD.icns"))?;
        }
    }
    for (id, file) in [(131, "AudioFile"), (102, "Playlist"), (164, "Skin")] {
        fs::copy(
            root.join(format!("Choices/winamp-icon-{id}.icns")),
            root.join(format!("Winamp{file}.icns")),
        )?;
    }
    Ok(())
}
