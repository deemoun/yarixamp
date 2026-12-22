use super::{BTreeMap, Skin};

pub type Regions = BTreeMap<String, Vec<Vec<[f64; 2]>>>;

pub fn regions(text: &str) -> Regions {
    let mut sections = BTreeMap::<String, (&str, Vec<f64>)>::new();
    let mut section = None;
    for line in text.split(['\n', '\r']).map(str::trim) {
        if let Some((name, _)) = line.strip_prefix('[').and_then(|s| s.split_once(']')) {
            let key = name.trim().to_ascii_lowercase();
            section = match key.as_str() {
                "normal" | "windowshade" | "equalizer" | "equalizerws" | "equalizerwindowshade" => {
                    Some(sections.entry(key).or_default())
                }
                _ => None,
            };
            continue;
        }
        let Some((counts, points)) = section.as_deref_mut() else {
            continue;
        };
        let Some((key, value)) = line
            .split([';', '#'])
            .next()
            .unwrap_or_default()
            .split_once('=')
        else {
            continue;
        };
        match key.trim().to_ascii_lowercase().as_str() {
            "numpoints" => *counts = value,
            "pointlist" => points.extend(
                value
                    .split(|c: char| c == ',' || c.is_whitespace())
                    .filter_map(|s| s.parse::<f64>().ok()),
            ),
            _ => {}
        }
    }
    let mut result = Regions::new();
    for (name, (counts, values)) in sections {
        let mut rest = values.as_slice();
        for part in counts.split(',') {
            let Ok(n) = part.trim().parse::<usize>() else {
                break;
            };
            if n > rest.len() / 2 {
                break;
            }
            let (coords, tail) = rest.split_at(n * 2);
            rest = tail;
            if n >= 3 && coords.iter().all(|x| x.is_finite()) {
                result
                    .entry(name.clone())
                    .or_default()
                    .push(coords.as_chunks::<2>().0.to_vec());
            }
        }
    }
    result
}

pub(super) fn apply(skin: &mut Skin, stem: &str, text: &str) {
    let lines = text.split(['\r', '\n']).map(str::trim);
    match stem {
        "REGION" => skin.masks = regions(text),
        "PLEDIT" => {
            for line in lines {
                let Some((key, value)) = line.split_once('=') else {
                    continue;
                };
                let key = key.trim().to_ascii_uppercase();
                let value = value.trim();
                match key.as_str() {
                    "FONT" if !value.is_empty() => skin.font = Some(value.into()),
                    "NORMAL" | "CURRENT" | "NORMALBG" | "SELECTEDBG" | "MBFG" | "MBBG" => {
                        let hex = value.trim_matches(|c: char| !c.is_alphanumeric());
                        if hex.len() == 6
                            && let Ok(rgb) = u32::from_str_radix(hex, 16)
                        {
                            skin.colors.insert(key, rgb);
                        }
                    }
                    _ => {}
                }
            }
        }
        "VISCOLOR" => {
            let palette: Vec<_> = lines
                .filter_map(|line| {
                    let mut values = line
                        .split("//")
                        .next()?
                        .split(',')
                        .filter_map(|v| v.trim().parse::<i64>().ok())
                        .map(|n| n.clamp(0, 255) as u32);
                    Some((values.next()? << 16) | (values.next()? << 8) | values.next()?)
                })
                .take(24)
                .collect();
            if palette.len() == 24 {
                skin.palette = palette;
            }
        }
        _ => {}
    }
}
