use super::*;
use unicode_normalization::UnicodeNormalization;
fn clean(s: &str) -> String {
    let mut skip = None;
    s.nfd()
        .filter(|&c| {
            if let Some(end) = skip {
                if c == end {
                    skip = None
                }
                return false;
            }
            if c == '(' || c == '[' {
                skip = Some(if c == '(' { ')' } else { ']' });
            }
            c.is_alphanumeric()
        })
        .flat_map(char::to_lowercase)
        .collect()
}
pub fn query(v: &Value) -> Option<(String, String)> {
    let title = v["title"].as_str().unwrap_or("").trim();
    let artist = v["artist"].as_str().unwrap_or("").trim();
    if !title.is_empty() && !artist.is_empty() {
        return Some((title.into(), artist.into()));
    }
    let mut name = Path::new(v["file"].as_str()?).file_stem()?.to_str()?;
    let rest = name.trim_start_matches(|c: char| c.is_ascii_digit());
    let sep = |c: char| c.is_whitespace() || "._-".contains(c);
    if (1..=3).contains(&(name.len() - rest.len())) && rest.starts_with(sep) {
        name = rest.trim_start_matches(sep)
    }
    if let Some((s, id)) = name.strip_suffix(']').and_then(|s| s.rsplit_once('['))
        && id.len() == 11
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "_-".contains(c))
    {
        name = s.trim_end()
    }
    let (a, t) = if let Some(pair) = name.split_once(" - ") {
        pair
    } else {
        let (t, a) = name.strip_suffix(')')?.rsplit_once('(')?;
        (a.split(',').next()?, t)
    };
    (!t.trim().is_empty() && !a.trim().is_empty()).then(|| (t.trim().into(), a.trim().into()))
}
fn pick(data: &Value, title: &str, artist: &str, duration: f64) -> Option<Fields> {
    let (t, a) = (clean(title), clean(artist));
    if t.is_empty() || a.is_empty() {
        return None;
    }
    let mut best = None;
    for r in data["recordings"].as_array()? {
        let title = r["title"].as_str().unwrap_or("");
        if r["score"].as_u64().unwrap_or(0) < 80
            || clean(title) != t
            || duration > 0.
                && r["length"]
                    .as_f64()
                    .is_some_and(|n| (n / 1000. - duration).abs() > 3.)
        {
            continue;
        }
        let artist: String = r["artist-credit"]
            .as_array()
            .into_iter()
            .flatten()
            .flat_map(|v| {
                [
                    v["name"].as_str().unwrap_or(""),
                    v["joinphrase"].as_str().unwrap_or(""),
                ]
            })
            .collect();
        let found = clean(&artist);
        if found.is_empty() || !(a.contains(&found) || found.contains(&a)) {
            continue;
        }
        let releases = r["releases"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default();
        for rel in releases
            .iter()
            .chain(releases.is_empty().then_some(&Value::Null))
        {
            let group = &rel["release-group"];
            let rank = if rel.is_null() {
                99
            } else {
                let extra = group["secondary-types"]
                    .as_array()
                    .map(Vec::as_slice)
                    .unwrap_or_default();
                let base = if extra.is_empty() {
                    match group["primary-type"].as_str() {
                        Some("Album") => 0,
                        Some("Single" | "EP") => 1,
                        _ => 3,
                    }
                } else if extra.iter().any(|v| v == "Live") {
                    4
                } else {
                    2
                };
                base + if rel["status"] == "Official" { 0 } else { 10 }
            };
            let date = rel["date"].as_str().unwrap_or("");
            let key = (
                rank,
                std::cmp::Reverse(releases.len()),
                if date.is_empty() { "9999" } else { date },
            );
            if best.as_ref().is_some_and(|(prev, _)| *prev <= key) {
                continue;
            }
            let m = &rel["media"][0];
            let fields = [
                title.into(),
                artist.clone(),
                rel["title"].as_str().unwrap_or("").into(),
                date.chars().take(4).collect(),
                m["track-offset"]
                    .as_u64()
                    .and_then(|n| n.checked_add(1))
                    .map(|n| n.to_string())
                    .unwrap_or_default(),
                m["track-count"]
                    .as_u64()
                    .filter(|&v| v > 0)
                    .map(|n| n.to_string())
                    .unwrap_or_default(),
            ];
            if fields
                .iter()
                .all(|s: &String| s.chars().count() <= 200 && !s.chars().any(char::is_control))
            {
                best = Some((key, fields));
            }
        }
    }
    best.map(|(_, v)| v)
}
fn request(title: &str, artist: &str, duration: f64) -> url::Url {
    let phrase = |s: &str| serde_json::to_string(s).unwrap();
    let mut term = format!("recording:{} AND artist:{}", phrase(title), phrase(artist));
    if duration > 0. {
        let ms = (duration * 1000.) as i64;
        term += &format!(" AND dur:[{} TO {}]", ms - 3000, ms.saturating_add(3000));
    }
    let mut url = url::Url::parse("https://musicbrainz.org/ws/2/recording").unwrap();
    url.query_pairs_mut()
        .append_pair("query", &term)
        .append_pair("fmt", "json")
        .append_pair("limit", "100");
    url
}
pub fn lookup(v: &Value, cancel: &mpsc::Receiver<()>) -> Result<Fields, &'static str> {
    let (title, artist) = query(v).ok_or("artist or title missing")?;
    let duration = v["duration"].as_f64().unwrap_or_default();
    let url = request(&title, &artist, duration);
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .https_only(true)
        .max_redirects(0)
        .http_status_as_error(false)
        .timeout_global(Some(Duration::from_secs(20)))
        .build()
        .into();
    for attempt in 1..=4 {
        if !matches!(cancel.try_recv(), Err(mpsc::TryRecvError::Empty)) {
            return Err("stopped");
        }
        let mut res = agent
            .get(url.as_str())
            .header(
                "User-Agent",
                "YarixAmp-AutoTag/1.0 ( https://github.com/deemoun/yarixamp )",
            )
            .header("Accept", "application/json")
            .call()
            .map_err(|_| "lookup failed")?;
        if res.status() == 503 && attempt < 4 {
            let delay = res
                .headers()
                .get("Retry-After")
                .and_then(|v| v.to_str().ok()?.parse::<u64>().ok())
                .unwrap_or_default()
                .max(attempt * 3);
            if delay > 300
                || !matches!(
                    cancel.recv_timeout(Duration::from_secs(delay)),
                    Err(mpsc::RecvTimeoutError::Timeout)
                )
            {
                return Err("server busy");
            }
            continue;
        }
        if res.status() != 200 {
            return Err("lookup failed");
        }
        let bytes = res
            .body_mut()
            .with_config()
            .limit(8 << 20)
            .read_to_vec()
            .map_err(|_| "invalid response")?;
        let data = serde_json::from_slice(&bytes).map_err(|_| "invalid response")?;
        return pick(&data, &title, &artist, duration).ok_or("no match");
    }
    Err("server busy")
}
#[test]
fn ranking() {
    let data = serde_json::from_str(include_str!("answer.json")).unwrap();
    let (t, a) = query(&json!({"file":"/m/03 - Daft Punk - One More Time.mp3"})).unwrap();
    assert_eq!(
        pick(&data, &t, &a, 320.).unwrap(),
        ["One More Time", "Daft Punk", "Discovery", "2001", "1", "14"]
    );
    assert!(pick(&data, &t, &a, 10.).is_none());
    assert_eq!(
        query(&json!({"file":"/m/Холодно (Океан Ельзи) [-t-LNYyJ360].mp3"})).unwrap(),
        ("Холодно".into(), "Океан Ельзи".into())
    );
    assert!(query(&json!({"file":"track01.mp3"})).is_none());
    assert!(request("A+B", "C", 320.).as_str().contains("A%2BB"));
}
