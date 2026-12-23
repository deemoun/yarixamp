//! Shared validation of general and DSP plug-in manifests.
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

pub static CAPABILITIES: LazyLock<Vec<Capability>> = LazyLock::new(|| {
    let mut sdk: Value =
        serde_json::from_str(include_str!("../../../plugins/contract.json")).unwrap();
    let mut caps: Vec<Capability> = serde_json::from_value(sdk["capabilities"].take()).unwrap();
    for key in ["commands", "events"] {
        for (name, spec) in sdk[key].as_object().unwrap() {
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

pub fn parse(data: &[u8]) -> Option<General> {
    let mut g: General = serde_json::from_slice(data).ok()?;
    if g.api < 1
        || matches!(g.tool.as_str(), "" | "." | "..")
        || g.tool.contains(['/', '\0'])
        || g.requires.iter().any(String::is_empty)
    {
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
