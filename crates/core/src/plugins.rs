//! Portable plug-in contract and host policy. Process isolation belongs to each platform.
pub mod package;
pub mod protocol;
#[cfg(feature = "wasmi")]
pub mod wasm;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{collections::HashSet, sync::LazyLock};

#[derive(Deserialize, Serialize)]
pub struct Capability {
    pub name: String,
    pub status: String,
    pub kinds: Vec<String>,
    #[serde(default, alias = "reserved")]
    pub commands: Vec<String>,
    #[serde(default)]
    pub events: Vec<String>,
}

impl Capability {
    pub fn supports(&self, kind: &str) -> bool {
        self.status == "stable" && self.kinds.iter().any(|k| k == kind)
    }
}

static SDK: LazyLock<Value> =
    LazyLock::new(|| serde_json::from_str(include_str!("../../../plugins/contract.json")).unwrap());

/// Translate only known v1 fields into the existing API 1 validation path.
pub fn package_manifest(data: &[u8]) -> Result<Value, String> {
    if data.len() > 1 << 20 {
        return Err("Manifest exceeds 1 MiB".into());
    }
    let spec = &SDK["yarixplugin"];
    let mut fields: serde_json::Map<String, Value> =
        serde_json::from_slice(data).map_err(|e| format!("Invalid manifest.json: {e}"))?;
    if fields.remove("formatVersion").as_ref() != Some(&spec["formatVersion"]) {
        return Err("Unsupported or missing formatVersion".into());
    }
    for key in spec["required"].as_array().unwrap() {
        let key = key.as_str().unwrap();
        if !fields
            .get(key)
            .and_then(Value::as_str)
            .is_some_and(|s| !s.is_empty() && s.trim() == s && !s.chars().any(char::is_control))
        {
            return Err(format!("Invalid or missing {key}"));
        }
    }
    let id = fields["id"].as_str().unwrap();
    if id.len() > 255
        || id.split('.').any(|part| {
            part.is_empty()
                || !part
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
        })
    {
        return Err("Invalid plug-in identifier".into());
    }
    let extra = match fields["kind"].as_str().unwrap() {
        "general" | "dsp" => &spec["general"],
        "converter" => &spec["converter"],
        "avs-presets" | "milkdrop-presets" => &Value::Null,
        _ => return Err("Unsupported plug-in kind".into()),
    };
    let mut info = serde_json::Map::new();
    for (key, value) in fields {
        let dest = spec["common"]
            .get(&key)
            .or_else(|| extra.get(&key))
            .and_then(Value::as_str)
            .ok_or_else(|| format!("Unexpected manifest field: {key}"))?;
        let valid = match key.as_str() {
            "tool" | "renderer" => value.as_str().is_some_and(|s| {
                !matches!(s, "" | "." | "..")
                    && !s.contains(['/', '\\', ':'])
                    && !s.chars().any(char::is_control)
            }),
            "network" | "playlistPages" | "fileDescriptor" | "openCodecs" => value.is_boolean(),
            "audioExtensions" | "videoExtensions" | "trackExtensions" | "encoders" => {
                value.as_array().is_some_and(|list| {
                    list.iter().all(|v| {
                        v.as_str().is_some_and(|s| {
                            (1..=16).contains(&s.len())
                                && s.bytes().all(|b| b.is_ascii_alphanumeric())
                        })
                    })
                })
            }
            _ => true,
        };
        if !valid {
            return Err(format!("Invalid manifest field: {key}"));
        }
        info.insert(dest.into(), value);
    }
    Ok(Value::Object(info))
}

pub static CAPABILITIES: LazyLock<Vec<Capability>> = LazyLock::new(|| {
    let mut caps: Vec<Capability> = serde_json::from_value(SDK["capabilities"].clone()).unwrap();
    for key in ["commands", "events"] {
        for (name, spec) in SDK[key].as_object().unwrap() {
            let cap = caps
                .iter_mut()
                .find(|c| spec["capability"] == c.name)
                .unwrap();
            if key == "commands" {
                cap.commands.push(name.clone());
            } else {
                cap.events.push(name.clone());
            }
        }
    }
    caps
});

pub fn supported(kind: &str) -> Vec<&'static str> {
    CAPABILITIES
        .iter()
        .filter(|c| c.supports(kind))
        .map(|c| c.name.as_str())
        .collect()
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct General {
    #[serde(rename(deserialize = "MacAmpPluginTool"))]
    pub tool: String,
    #[serde(rename(deserialize = "MacAmpPluginAPI"))]
    pub api: i64,
    #[serde(default, rename(deserialize = "MacAmpPluginNetwork"))]
    pub network: bool,
    #[serde(default, rename(deserialize = "MacAmpPluginRequires"))]
    pub requires: Vec<String>,
    #[serde(default, rename(deserialize = "MacAmpPluginSettings"))]
    pub settings: Vec<Setting>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Setting {
    pub key: String,
    pub title: String,
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub default: Value,
    #[serde(default)]
    pub choices: Vec<String>,
    pub min: Option<i64>,
    pub max: Option<i64>,
    pub confirm: Option<String>,
}

impl Setting {
    pub fn accepts(&self, value: &Value) -> bool {
        match self.kind.as_str() {
            "checkbox" => value.is_boolean(),
            "text" | "secret" | "qr" => value.is_string(),
            "choice" => value
                .as_str()
                .is_some_and(|s| self.choices.iter().any(|c| c == s)),
            "number" => {
                matches!((self.min,value.as_i64(),self.max),(Some(a),Some(v),Some(b)) if a<=v && v<=b)
            }
            _ => false,
        }
    }
}

fn tool_name(name: &str) -> bool {
    !matches!(name, "" | "." | "..")
        && !name.contains(['/', '\0'])
        && (!cfg!(windows) || !name.contains(['\\', ':']))
}

pub fn parse(data: &[u8]) -> Option<General> {
    validate(serde_json::from_slice(data).ok()?)
}

pub fn parse_info(info: &Value) -> Option<General> {
    validate(General::deserialize(info).ok()?)
}

fn validate(mut g: General) -> Option<General> {
    if g.api < 1 || !tool_name(&g.tool) || g.requires.iter().any(String::is_empty) {
        return None;
    }
    let mut keys = HashSet::new();
    for s in &mut g.settings {
        if s.title.is_empty() || s.key.is_empty() || !keys.insert(&s.key) {
            return None;
        }
        if s.kind == "button" {
            if s.confirm.as_deref() == Some("") {
                return None;
            }
            s.default = Value::Bool(false);
        } else if !s.accepts(&s.default) || (s.kind == "secret" && s.default != "") {
            return None;
        }
    }
    Some(g)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn yarix_manifest() {
        let template = include_bytes!("../../../plugins/template/manifest.json");
        let info = package_manifest(template).unwrap();
        let g = parse_info(&info).unwrap();
        assert_eq!(g.tool, "gen_myplugin");
        assert_eq!(g.api, 1);
        assert!(!g.network);
        assert_eq!(g.settings[0].key, "greeting");
        let original: Value = serde_json::from_slice(template).unwrap();
        for (key, value) in [
            ("formatVersion", json!(2)),
            ("network", json!(1)),
            ("kind", json!("other")),
            ("id", json!("a/../../b")),
            ("tool", json!("..")),
            ("tool", json!("a\\b")),
            ("tool", json!("/tmp/tool")),
            ("MacAmpPluginNetwork", json!(true)),
            ("renderer", json!("tool")),
            ("version", json!(null)),
        ] {
            let mut invalid = original.clone();
            invalid[key] = value;
            assert!(
                package_manifest(&serde_json::to_vec(&invalid).unwrap()).is_err(),
                "{key}"
            );
        }
    }

    #[test]
    fn strict_manifest() {
        let base = json!({"MacAmpPluginTool":"timer","MacAmpPluginAPI":1,"MacAmpPluginSettings":[{"key":"n","title":"Count","type":"number","min":0,"max":2,"default":2}]});
        let read = |v: &Value| parse(v.to_string().as_bytes());
        let g = read(&base).unwrap();
        assert!(!g.network);
        assert!(!g.settings[0].accepts(&json!(true)));
        for (key, value) in [
            ("MacAmpPluginTool", json!("../tool")),
            ("MacAmpPluginAPI", json!(true)),
            ("MacAmpPluginNetwork", json!(1)),
            ("MacAmpPluginRequires", json!([""])),
            (
                "MacAmpPluginSettings",
                json!([
                    base["MacAmpPluginSettings"][0],
                    base["MacAmpPluginSettings"][0]
                ]),
            ),
        ] {
            let mut v = base.clone();
            v[key] = value;
            assert!(read(&v).is_none());
        }
        for (kind, value) in [
            ("number", json!(3)),
            ("checkbox", json!(1)),
            ("secret", json!("password")),
            ("choice", json!("invalid")),
        ] {
            let mut v = base.clone();
            let row = &mut v["MacAmpPluginSettings"][0];
            row["type"] = json!(kind);
            row["default"] = value;
            assert!(read(&v).is_none());
        }
    }
}
