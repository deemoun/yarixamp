//! Package policy for normalized JSON and legacy plist metadata. No filesystem access.
use super::{General, parse_info, supported};
use serde_json::{Value, json};
use std::collections::BTreeMap;

pub const FFMPEG: &str = "com.yarixamp.plugin.ffmpeg";

pub struct Package {
    pub id: String,
    pub title: String,
    pub version: String,
    pub pages: bool,
    pub kind: String,
    pub renderer: Option<String>,
    pub extensions: Vec<String>,
    pub songs: Vec<String>,
    pub general: Option<General>,
    pub reason: String,
}

impl General {
    pub fn settings(
        &self,
        saved: &BTreeMap<String, Value>,
        transient: &BTreeMap<String, Value>,
    ) -> Value {
        let mut values = json!({});

        for s in &self.settings {
            if s.kind == "button" {
                continue;
            }
            let source = if matches!(s.kind.as_str(), "secret" | "qr") {
                transient
            } else {
                saved
            };
            values[&s.key] = source
                .get(&s.key)
                .filter(|v| s.accepts(v))
                .unwrap_or(&s.default)
                .clone();
        }
        values
    }
}

impl Package {
    /// A network declaration alone never grants access. The caller supplies a live grant.
    pub fn can_start(&self, enabled: bool, online: bool) -> bool {
        enabled
            && self.reason.is_empty()
            && self.general.as_ref().is_some_and(|g| !online || g.network)
    }

    pub fn parse(info: &Value, fallback_id: Option<&str>) -> Result<Self, String> {
        let string = |key: &str| info[key].as_str().filter(|v| !v.trim().is_empty());
        let id = string("CFBundleIdentifier")
            .or(fallback_id)
            .ok_or("Missing identifier")?
            .to_owned();
        let title = string("MacAmpPluginTitle")
            .or_else(|| string("CFBundleName"))
            .unwrap_or(&id)
            .to_string();
        let version = string("CFBundleShortVersionString")
            .unwrap_or_default()
            .to_string();
        let kind = string("MacAmpPluginKind")
            .ok_or("Missing plug-in kind")?
            .to_string();
        let mut reason = String::new();
        let renderer = string("MacAmpPluginRenderer").map(String::from);
        if renderer
            .as_deref()
            .is_some_and(|name| !super::tool_name(name))
        {
            return Err("Invalid tool name".into());
        }
        let mut extensions = vec![];
        if kind == "converter" {
            if info.get("MacAmpPluginNetwork").is_some_and(|v| v != false) {
                return Err("Converters must be offline".into());
            }
            if let Some(v) = info.get("MacAmpPluginAudioExtensions") {
                for ext in v.as_array().ok_or("Expected audio extensions")? {
                    let ext = ext
                        .as_str()
                        .filter(|e| {
                            !e.is_empty()
                                && e.len() <= 16
                                && e.bytes().all(|b| b.is_ascii_alphanumeric())
                        })
                        .ok_or("Invalid audio extension")?;
                    extensions.push(ext.to_ascii_lowercase());
                }
            }
        }
        let mut songs = Vec::new();
        if let Some(v) = info.get("MacAmpPluginTrackExtensions") {
            for value in v.as_array().ok_or("Expected multi-song extensions")? {
                let ext = value
                    .as_str()
                    .ok_or("Invalid multi-song extension")?
                    .to_ascii_lowercase();
                if renderer.is_none() || !extensions.contains(&ext) {
                    return Err("Multi-song extensions require a matching audio renderer".into());
                }
                songs.push(ext);
            }
        }
        let general = match kind.as_str() {
            "general" | "dsp" => {
                let mut g =
                    parse_info(info).ok_or("Invalid plug-in API, tool, permissions or settings")?;
                // Older Remote bundles label the generated access code as plain text.
                if id == "com.yarixamp.plugin.remote"
                    && let Some(field) = g
                        .settings
                        .iter_mut()
                        .find(|s| s.key == "code" && s.kind == "text")
                {
                    field.kind = "secret".into();
                    field.default = json!("");
                }

                if g.api != 1 {
                    reason = format!("Requires API {}. Install an API 1 version.", g.api)
                } else if kind != "dsp" && g.requires.iter().any(|s| s == "audio.process") {
                    reason = "Only DSP packages can process sound.".into()
                } else {
                    let supports = supported(&kind);
                    let missing = g
                        .requires
                        .iter()
                        .map(String::as_str)
                        .filter(|r| !supports.contains(r))
                        .collect::<Vec<_>>();
                    if !missing.is_empty() {
                        reason = format!("Unsupported capabilities: {}", missing.join(", "))
                    }
                }
                Some(g)
            }
            "converter" if id == FFMPEG && info.get("MacAmpPluginRenderer").is_none() => {
                if info
                    .get("YarixAmpOpenCodecs")
                    .is_none_or(|flag| flag != true)
                {
                    return Err("Install the open-codec FFmpeg plug-in 1.5 or later".into());
                }
                None
            }
            "converter" if renderer.is_some() && id != FFMPEG && !extensions.is_empty() => None,
            "avs-presets" | "milkdrop-presets" => None,
            "converter" | "visualization" => {
                reason = "This plug-in type is unavailable.".into();
                None
            }
            _ => return Err("Unsupported plug-in kind".into()),
        };
        Ok(Package {
            pages: info["MacAmpPluginPlaylistPages"] == true,
            id,
            title,
            version,
            kind,
            renderer,
            extensions,
            songs,
            general,
            reason,
        })
    }
}

/// Return descriptor support only for eligible offline converters.
pub fn converter(info: &Value, native: bool, audio: bool, ext: &str) -> Option<bool> {
    let formats = if audio {
        "MacAmpPluginEncoders"
    } else {
        "MacAmpPluginVideoExtensions"
    };
    if info["MacAmpPluginKind"] != "converter"
        || info["YarixAmpOpenCodecs"] != true
        || info.get("MacAmpPluginRenderer").is_some()
        || info.get("MacAmpPluginNetwork").is_some_and(|v| v != false)
        || (native && info["CFBundleIdentifier"] != FFMPEG)
        || !info[formats]
            .as_array()?
            .iter()
            .any(|s| s.as_str().is_some_and(|s| s.eq_ignore_ascii_case(ext)))
    {
        return None;
    }
    Some(info["MacAmpPluginFileDescriptor"] == true)
}

#[test]
fn legacy_settings_do_not_restore_secrets() {
    let info = json!({"CFBundleIdentifier":"com.yarixamp.plugin.remote",
        "MacAmpPluginKind":"general","MacAmpPluginTool":"remote","MacAmpPluginAPI":1,
        "MacAmpPluginSettings":[{"key":"code","title":"Code","type":"text","default":"old"}]});
    let p = Package::parse(&info, None).unwrap();
    let g = p.general.unwrap();
    let saved = BTreeMap::from([("code".into(), json!("saved"))]);
    assert_eq!(g.settings(&saved, &BTreeMap::new())["code"], "");
    assert_eq!(
        g.settings(&saved, &BTreeMap::from([("code".into(), json!("live"))]))["code"],
        "live"
    );
}

#[test]
fn unsupported_tools_cannot_start() {
    let mut info = json!({"MacAmpPluginKind":"general","MacAmpPluginTool":"test","MacAmpPluginAPI":1,
        "MacAmpPluginRequires":["audio.process"]});
    assert!(
        !Package::parse(&info, Some("legacy"))
            .unwrap()
            .can_start(true, false)
    );
    info["MacAmpPluginKind"] = json!("dsp");
    assert!(
        Package::parse(&info, Some("legacy"))
            .unwrap()
            .can_start(true, false)
    );
    info["MacAmpPluginKind"] = json!("converter");
    info["MacAmpPluginNetwork"] = json!(true);
    assert!(Package::parse(&info, Some("legacy")).is_err());
}
