//! Provider formats and request addresses. Parsing never performs I/O.
use crate::playlist::{self, Format};
use serde::{Deserialize, Serialize};
use url::Url;

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Station {
    #[serde(rename = "providerId")]
    pub provider_id: String,
    pub stationuuid: String,
    pub name: String,
    pub url_resolved: String,
    pub tags: String,
    pub country: String,
    pub countrycode: String,
    pub language: String,
    pub codec: String,
    pub bitrate: i64,
    pub votes: i64,
    pub clickcount: i64,
    pub homepage: String,
}

pub fn web(u: &Url) -> bool {
    matches!(u.scheme(), "https" | "http")
        && u.has_host()
        && u.username().is_empty()
        && u.password().is_none()
        && u.as_str().len() <= 8192
}
pub fn urls(provider: &str, custom: &str, limit: usize) -> Vec<Url> {
    let list = match provider {
        "radiobrowser" => ["all","de2","fi1"].map(|host| {
            let limit = limit.min(50000);
            format!("https://{host}.api.radio-browser.info/json/stations/search?hidebroken=true&order=clickcount&reverse=true&limit={limit}")
        }).to_vec(),
        "somafm" => vec!["https://somafm.com/channels.json".into()],
        "icecast" => vec!["https://dir.xiph.org/yp.xml".into()],
        "custom" => vec![custom.trim().to_owned()],
        _ => vec![],
    };
    list.iter()
        .filter_map(|s| Url::parse(s).ok())
        .filter(web)
        .collect()
}

pub fn parse(provider: &str, base: &Url, data: &[u8], limit: usize) -> Option<Vec<Station>> {
    if !web(base) || data.len() > 32 << 20 {
        return None;
    }
    let limit = limit.min(50000);
    let mut rows = Vec::new();
    let mut add = |mut s: Station| {
        if rows.len() >= limit
            || s.stationuuid.is_empty()
            || s.name.trim().is_empty()
            || !Url::parse(&s.url_resolved).is_ok_and(|u| web(&u))
        {
            return;
        }
        s.provider_id = provider.into();
        rows.push(s);
    };
    match provider {
        "radiobrowser" => {
            for row in serde_json::from_slice::<Vec<Station>>(data).ok()? {
                add(row);
            }
        }
        "somafm" => {
            let root: serde_json::Value = serde_json::from_slice(data).ok()?;
            for c in root["channels"].as_array()? {
                let Some(p) = c["playlists"].as_array().and_then(|a| {
                    a.iter().min_by_key(|p| match p["format"].as_str() {
                        Some("mp3") if p["quality"] == "highest" => 0,
                        Some("mp3") => 1,
                        Some("aac") => 2,
                        _ => 3,
                    })
                }) else {
                    continue;
                };
                let id = c["id"].as_str().unwrap_or_default();
                add(Station {
                    stationuuid: id.into(),
                    name: format!("SomaFM: {}", c["title"].as_str()?),
                    url_resolved: p["url"].as_str()?.into(),
                    tags: c["genre"].as_str().unwrap_or_default().replace('|', ", "),
                    bitrate: if matches!(p["quality"].as_str(), Some("highest" | "high")) {
                        128
                    } else {
                        64
                    },
                    clickcount: c["listeners"]
                        .as_str()
                        .and_then(|s| s.parse().ok())
                        .unwrap_or(0),
                    codec: p["format"].as_str()?.to_uppercase(),
                    country: "United States".into(),
                    countrycode: "US".into(),
                    language: "english".into(),
                    homepage: format!("https://somafm.com/{id}/"),
                    ..Default::default()
                });
            }
        }
        "icecast" => {
            let doc = roxmltree::Document::parse_with_options(
                std::str::from_utf8(data).ok()?,
                roxmltree::ParsingOptions {
                    nodes_limit: 1_000_000,
                    ..Default::default()
                },
            )
            .ok()?;
            for e in doc
                .root_element()
                .children()
                .filter(|e| e.has_tag_name("entry"))
            {
                let field = |key: &str| {
                    e.children()
                        .find(|n| n.has_tag_name(key))
                        .and_then(|n| n.text())
                        .unwrap_or_default()
                        .trim()
                };
                let url = field("listen_url");
                let mime = field("server_type").to_lowercase();
                let codec = ["mpeg", "aac", "opus", "ogg"]
                    .into_iter()
                    .find(|s| mime.contains(s))
                    .unwrap_or_default();
                add(Station {
                    stationuuid: url.into(),
                    url_resolved: url.into(),
                    name: field("server_name").into(),
                    tags: field("genre").replace(' ', ", "),
                    bitrate: field("bitrate").parse().unwrap_or(0),
                    codec: if codec == "mpeg" {
                        "MP3".into()
                    } else {
                        codec.to_uppercase()
                    },
                    ..Default::default()
                });
            }
        }
        "custom" => {
            let pls = base.path().to_ascii_lowercase().ends_with(".pls")
                || data
                    .strip_prefix(b"\xef\xbb\xbf")
                    .unwrap_or(data)
                    .trim_ascii_start()
                    .get(..10)
                    .is_some_and(|s| s.eq_ignore_ascii_case(b"[playlist]"));
            for row in playlist::parse(data, if pls { Format::Pls } else { Format::M3u }).entries {
                add(Station {
                    stationuuid: row.location.clone(),
                    name: if row.title.is_empty() {
                        let Ok(url) = Url::parse(&row.location) else {
                            continue;
                        };
                        url.path_segments()
                            .and_then(|mut parts| parts.next_back())
                            .filter(|name| !name.is_empty())
                            .or_else(|| url.host_str())
                            .unwrap_or_default()
                            .to_owned()
                    } else {
                        row.title
                    },
                    url_resolved: row.location,
                    ..Default::default()
                });
            }
        }
        _ => return None,
    }
    (!rows.is_empty()).then_some(rows)
}

#[test]
fn web_entries_only() {
    let u = &urls("somafm", "", 1)[0];
    assert!(urls("custom", "https://x:y@host/", 1).is_empty());
    assert_eq!(urls("radiobrowser", "", 20).len(), 3);
    assert!(parse("custom", u, b"file:///etc/passwd\n/tmp/music", 9).is_none());
    assert_eq!(
        parse(
            "custom",
            u,
            b"[playlist]\nFile1=https://example.org/sample\nTitle1=A",
            1
        )
        .unwrap()[0]
            .name,
        "A"
    );
    assert_eq!(
        parse(
            "radiobrowser",
            u,
            br#"[{"stationuuid":"id","url_resolved":"http://example.org","name":"Station"}]"#,
            10
        )
        .unwrap()[0]
            .provider_id,
        "radiobrowser"
    );
    let aac=br#"{"channels":[{"id":"fm","title":"AAC only","playlists":[{"format":"aac","url":"https://example.org/fm"}]}]}"#;
    assert_eq!(parse("somafm", u, aac, 1).unwrap()[0].codec, "AAC");
    assert!(parse("icecast", u, b"<directory><entry>", 2).is_none());
}
