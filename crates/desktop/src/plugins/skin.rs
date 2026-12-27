use super::*;
use std::collections::HashSet;
use yarixamp_core::plugins::protocol::valid;

pub(super) fn controls(v: &Value) -> bool {
    let mut ids = HashSet::new();
    let patch = v["cmd"] == "window_set";
    let list = if patch {
        std::slice::from_ref(v)
    } else if let Some(a) = v["controls"].as_array() {
        a.as_slice()
    } else {
        return false;
    };
    (!patch
        || ["text", "value", "enabled"]
            .iter()
            .any(|key| v.get(key).is_some()))
        && list.len() <= 16
        && list.iter().all(|c| {
            c["id"]
                .as_str()
                .is_some_and(|s| valid(s, 32) && ids.insert(s))
                && (patch
                    || matches!(
                        c["type"].as_str(),
                        Some("button" | "edit" | "label" | "check")
                    ))
                && c.get("text")
                    .is_none_or(|t| t.as_str().is_some_and(|s| s.chars().count() <= 200))
                && c.get("value")
                    .is_none_or(|b| b.is_boolean() && (patch || c["type"] == "check"))
                && c.get("enabled").is_none_or(Value::is_boolean)
                && c.get("bar").is_none_or(|s| s == "top" || s == "bottom")
                && c.get("width")
                    .is_none_or(|w| w.as_u64().is_some_and(|n| (8..=1000).contains(&n)))
        })
}
fn rect(v: &Value, default: [u32; 2], bounds: [u32; 2]) -> Result<[u32; 2]> {
    let coords: Vec<u32> = serde_json::from_value(v.clone())?;
    let (x, y, w, h) = match coords.as_slice() {
        [x, y] => (*x, *y, default[0], default[1]),
        [x, y, w, h] => (*x, *y, *w, *h),
        _ => return Err("Invalid sprite coordinates".into()),
    };
    if w == 0 || h == 0 || x.saturating_add(w) > bounds[0] || y.saturating_add(h) > bounds[1] {
        return Err("Sprite outside image".into());
    }
    Ok([w, h])
}
fn dimensions(path: &Path) -> Result<[u32; 2]> {
    if !path.symlink_metadata()?.is_file() || path.metadata()?.len() > 16777216 {
        return Err("Invalid skin image".into());
    }
    let (w, h) = image::ImageReader::with_format(
        std::io::BufReader::new(fs::File::open(path)?),
        image::ImageFormat::Png,
    )
    .into_dimensions()?;
    if w == 0 || h == 0 || u64::from(w) * u64::from(h) > 16777216 {
        return Err("Invalid skin dimensions".into());
    }
    Ok([w, h])
}
pub(super) fn load(bundle: &Path, g: &General, values: &Value) -> Result<Option<Value>> {
    let dir = package::resources(bundle);
    let path = dir.join("skin.json");
    if !path.try_exists()? {
        return Ok(None);
    }
    if !path.symlink_metadata()?.is_file() || path.metadata()?.len() > 262144 {
        return Err("Invalid skin description".into());
    }
    let mut s: Value = serde_json::from_slice(&fs::read(path)?)?;
    let size: [u32; 2] = serde_json::from_value(s["size"].clone())?;
    if s["version"] != 1 || s["image"] != "skin.png" || size.iter().any(|n| !(1..=1000).contains(n))
    {
        return Err("Invalid skin header".into());
    }
    let mut image = dir.join("skin.png");
    let bounds = dimensions(&image)?;
    for scale in [4, 2] {
        let file = dir.join(format!("skin@{scale}x.png"));
        if file.try_exists()? && dimensions(&file)? == bounds.map(|v| v * scale) {
            image = file;
            break;
        }
    }
    rect(&s["background"], size, bounds)?;
    if let Some(title) = s.get("titleInactive") {
        rect(title, [0, 0], bounds)?;
    }
    let mut ids = HashSet::new();
    let controls = s["controls"]
        .as_array_mut()
        .filter(|a| a.len() <= 200)
        .ok_or("Invalid control list")?;
    for c in controls {
        let dims = rect(&c["rect"], [0, 0], size)?;
        if c.get("id").is_some_and(|id| !id.is_string()) {
            return Err("Invalid control identifier".into());
        }
        let kind = c["type"].as_str().ok_or("Missing control type")?.to_owned();
        if matches!(kind.as_str(), "text" | "bar" | "image" | "button") {
            let id = c["id"].as_str().ok_or("Missing control id")?;
            if !valid(id, 32) || !ids.insert(id.to_owned()) {
                return Err("Invalid control id".into());
            }
        }
        if (matches!(kind.as_str(), "toggle" | "choice") && c.get("on").is_none())
            || (kind == "bar" && c.get("fill").is_none())
        {
            return Err("Missing control sprite".into());
        }
        let thumb = if kind == "slider" {
            rect(&c["thumb"], [0, 0], bounds)?
        } else {
            dims
        };
        for key in ["pressed", "disabled", "track", "on", "fill", "thumbPressed"] {
            if let Some(sprite) = c.get(key) {
                rect(
                    sprite,
                    if key == "thumbPressed" { thumb } else { dims },
                    bounds,
                )?;
            }
        }
        match kind.as_str() {
            "toggle" | "choice" | "slider" => {
                let field = g
                    .settings
                    .iter()
                    .find(|f| c["setting"] == f.key)
                    .ok_or("Unknown skin setting")?;
                if !matches!(
                    (kind.as_str(), field.kind.as_str()),
                    ("toggle", "checkbox") | ("choice", "choice") | ("slider", "number")
                ) || (kind == "choice" && !field.accepts(&c["value"]))
                {
                    return Err("Wrong setting type".into());
                }
                c["min"] = json!(field.min);
                c["max"] = json!(field.max);
                c["title"] = json!(field.title);
            }
            "close" | "bar" | "button" | "image" | "text" => {}
            _ => return Err("Unknown control".into()),
        }
        for k in ["title", "text", "tip", "color", "align"] {
            if c.get(k).is_some_and(|s| !s.is_string()) {
                return Err("Invalid control text".into());
            }
        }
        for k in ["visible", "enabled", "bold"] {
            if c.get(k).is_some_and(|s| !s.is_boolean()) {
                return Err("Invalid control flag".into());
            }
        }
        if kind == "bar" && c.get("value").is_some_and(|s| !s.is_number())
            || c.get("size").is_some_and(|s| !s.is_number())
        {
            return Err("Invalid control number".into());
        }
        c.as_object_mut().unwrap().remove("image");
    }
    if !s["title"].is_string() {
        s["title"] = json!(g.tool)
    }
    // The bundled 275-point sheets have legacy branding baked into the title strip.
    s["playerTitle"] = json!(
        size[0] == 275
            && size[1] >= 14
            && matches!(
                g.tool.as_str(),
                "gen_record" | "gen_sleep" | "gen_stats" | "dsp_enhancer" | "dsp_sps"
            )
            && s["controls"]
                .as_array()
                .unwrap()
                .iter()
                .any(|c| c["type"] == "close" && c["rect"] == json!([264, 3, 9, 9]))
    );
    s["scale"] = json!(1);
    s["cmd"] = json!("skin");
    s["path"] = json!(image);
    s["bounds"] = json!(bounds);
    settings(&mut s, values);
    Ok(Some(s))
}
fn settings(s: &mut Value, values: &Value) {
    for c in s["controls"].as_array_mut().unwrap() {
        if matches!(c["type"].as_str(), Some("slider" | "choice" | "toggle")) {
            c["current"] = values[c["setting"].as_str().unwrap()].clone()
        }
    }
}
fn patch(s: &mut Value, v: &Value) -> Option<()> {
    let changes = if v["cmd"] == "skin_text" {
        std::slice::from_ref(v)
    } else {
        v["controls"].as_array()?.as_slice()
    };
    let size = serde_json::from_value(s["size"].clone()).ok()?;
    if changes.is_empty() || changes.len() > 200 {
        return None;
    }
    let mut controls = s["controls"].clone();
    for change in changes {
        let by = if change["id"].is_string() {
            "id"
        } else {
            "setting"
        };
        let key = change[by].as_str()?;
        let mut count = 0;
        for c in controls.as_array_mut()?.iter_mut().filter(|c| c[by] == key) {
            count += 1;
            if let Some(pos) = change.get("at") {
                let [x, y]: [u32; 2] = serde_json::from_value(pos.clone()).ok()?;
                c["rect"][0] = json!(x);
                c["rect"][1] = json!(y);
                rect(&c["rect"], [0, 0], size).ok()?;
                if count > 1 {
                    return None;
                }
            }
            for k in ["visible", "enabled", "tip", "text", "value", "image"] {
                if let Some(value) = change.get(k) {
                    match k {
                        "visible" | "enabled" if value.is_boolean() => {}
                        "tip" | "text"
                            if value.is_string() && (k == "tip" || c["type"] == "text") => {}
                        "value"
                            if c["type"] == "bar"
                                && value.as_f64().is_some_and(|n| (0.0..=1.).contains(&n)) => {}
                        "image" if c["type"] == "image" && value.is_string() => {}
                        _ => return None,
                    }
                    c[k] = value.clone()
                }
            }
        }
        if count == 0 {
            return None;
        }
    }
    if controls.to_string().len() > 2 * 1024 * 1024 {
        return None;
    }
    s["controls"] = controls;
    Some(())
}
impl Host {
    pub(super) fn show_skin(&mut self) {
        if let Some(s) = self.api.skin.clone() {
            self.api.skin_open = true;
            self.ui(&s)
        }
    }
    pub(super) fn refresh_skin(&mut self) {
        if self.api.skin_open
            && let Some(mut s) = self.api.skin.clone()
        {
            s["cmd"] = json!("skin_refresh");
            self.ui(&s)
        }
    }
    pub(super) fn skin_settings(&mut self, values: &Value) {
        if let Some(s) = &mut self.api.skin {
            settings(s, values);
            self.refresh_skin()
        }
    }
    pub(super) fn update_skin(&mut self, v: &Value) {
        if self.api.skin.as_mut().and_then(|s| patch(s, v)).is_some() {
            self.refresh_skin()
        } else {
            self.reject(v, "invalid")
        }
    }
}

#[test]
fn atomic_layout_and_controls() {
    let mut s = json!({"size":[30,25],"controls":[{"type":"text","id":"title","text":"original","rect":[0,0,10,10]}]});
    let mut batch = json!({"cmd":"skin_set","controls":[{"id":"title","text":"new"},{"id":"title","at":[21,0]}]});
    assert!(patch(&mut s, &batch).is_none());
    assert_eq!(s["controls"][0]["text"], "original");
    batch["controls"][1]["at"] = json!([20, 15]);
    assert!(patch(&mut s, &batch).is_some());
    assert_eq!(s["controls"][0]["text"], "new");
    let field = json!({"id":"go","type":"button","text":"Go"});
    assert!(controls(&json!({"controls":[field]})));
    assert!(!controls(&json!({"controls":[field,field]})));
    assert!(!controls(
        &json!({"controls":[{"id":"q","type":"edit","value":false}]})
    ));
}
