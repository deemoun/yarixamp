use super::*;
use std::collections::{BTreeMap, HashSet};
use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};
pub fn id(s: &str) -> Result<String> {
    let clean = s.replace('-', "");
    if clean.len() == 32 && clean.bytes().all(|b| b.is_ascii_hexdigit()) {
        Ok(clean.to_ascii_lowercase())
    } else {
        Err(BAD)
    }
}
pub fn entry<'a>(url: &'a str, scope: &str) -> Result<(&'a str, &'a str)> {
    let mut rest = url
        .strip_prefix(&format!("plugin://{ID}/{scope}/"))
        .ok_or("Different Jellyfin account")?;
    if let Some((p, n)) = rest.split_once("?copy=") {
        if n.starts_with('0')
            || !n.bytes().all(|b| b.is_ascii_digit())
            || n.parse::<usize>().is_err()
        {
            return Err(BAD);
        }
        rest = p;
    }
    let (key, ext) = rest.split_once('.').unwrap_or((rest, ""));
    if id(key)? != key || rest.ends_with('.') || !valid_ext(ext) {
        return Err(BAD);
    }
    Ok((key, ext))
}
pub fn convert(ext: &str) -> bool {
    !matches!(
        ext,
        "" | "mp3"
            | "mp2"
            | "m4a"
            | "m4b"
            | "mp4"
            | "aac"
            | "wav"
            | "flac"
            | "aif"
            | "aiff"
            | "aifc"
            | "caf"
    )
}
fn valid_ext(ext: &str) -> bool {
    ext.len() <= 12
        && ext
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
}
fn key(s: &str) -> String {
    if s.chars().count() > 980 {
        digest(s, 32)
    } else {
        s.into()
    }
}
fn fold(s: &str) -> String {
    s.nfd()
        .filter(|c| !is_combining_mark(*c))
        .flat_map(char::to_lowercase)
        .collect()
}
fn names(v: &Value) -> String {
    v.as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect::<Vec<_>>()
        .join(", ")
}
pub fn song(v: &Value, scope: &str) -> Result<Value> {
    if !(v["Type"] == "Audio" || v["Type"].is_null() && v["MediaType"] == "Audio") {
        return Err(BAD);
    }
    let mut ext = text(&v["Container"])
        .split(',')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    if ext == "mov" {
        ext = "m4a".into()
    }
    let mut url = format!("plugin://{ID}/{scope}/{}", id(text(&v["Id"]))?);
    if !ext.is_empty() && valid_ext(&ext) {
        url.push('.');
        url += &ext;
    }
    let mut artist = names(&v["Artists"]);
    if artist.is_empty() {
        artist = text(&v["AlbumArtist"]).into()
    }
    let length = v["RunTimeTicks"].as_u64().unwrap_or(0) as f64 / 1e7;
    Ok(
        json!({"url":url,"title":text(&v["Name"]),"artist":artist,"album":text(&v["Album"]),"length":if length<1e9{length}else{0.},"albumID":id(text(&v["AlbumId"])).ok(),"albumArtist":v["AlbumArtist"],"genre":names(&v["Genres"]),"year":v["ProductionYear"].as_i64().map(|n|n.to_string())}),
    )
}
pub fn fields(v: &Value) -> Value {
    let short = |k: &str| text(&v[k]).chars().take(200).collect::<String>();
    json!({"url":v["url"],"title":short("title"),"artist":short("artist"),"album":short("album"),"duration":v["length"]})
}
fn group(v: &Value) -> &str {
    v["albumArtist"]
        .as_str()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| text(&v["artist"]))
}
fn album(v: &Value) -> String {
    v["albumID"]
        .as_str()
        .map(str::to_owned)
        .unwrap_or_else(|| key(&format!("{}\n{}", group(v), text(&v["album"]))))
}
fn check(tracks: &[Value], scope: &str) -> bool {
    let mut seen = HashSet::new();
    tracks.len() <= 250000
        && tracks.iter().all(|v| {
            let url = text(&v["url"]);
            !url.contains('?')
                && entry(url, scope).is_ok()
                && seen.insert(url)
                && v["length"]
                    .as_f64()
                    .is_some_and(|n| (0.0..1e9).contains(&n))
                && (v["albumID"].is_null()
                    || v["albumID"]
                        .as_str()
                        .is_some_and(|s| id(s).as_deref() == Ok(s)))
        })
}
impl Client {
    pub fn pages(&self, path: &str, limit: usize) -> Result<Vec<Value>> {
        let mut out = vec![];
        let mut total = None;
        let sep = if path.contains('?') { '&' } else { '?' };
        loop {
            let count = (limit - out.len()).min(1000);
            let mut page=self.web.get(&format!("{path}{sep}userId={}&enableImages=false&enableUserData=false&fields=Genres&startIndex={}&limit={count}",self.user,out.len()))?;
            let size = page["TotalRecordCount"].as_u64().ok_or(BAD)? as usize;
            let rows = page["Items"].as_array_mut().ok_or(BAD)?;
            if total.is_some_and(|n| n != size)
                || rows.len() > count
                || rows.len() + out.len() > size
                || rows.is_empty() && size != out.len()
            {
                return Err("Library changed during refresh");
            }
            total = Some(size);
            out.append(rows);
            if size == out.len() || out.len() == limit && limit == 100 {
                return Ok(out);
            }
            if out.len() == limit {
                return Err("Library exceeds the supported size");
            }
        }
    }
    pub fn lists(&self) -> Result<Vec<Value>> {
        let mut seen = HashSet::new();
        Ok(self
            .pages(
                "/Items?recursive=true&includeItemTypes=Playlist&sortBy=SortName",
                250000,
            )?
            .into_iter()
            .filter(|v| {
                !text(&v["Name"]).is_empty() && id(text(&v["Id"])).is_ok_and(|s| seen.insert(s))
            })
            .collect())
    }
    pub fn entries(&self, list: &str) -> Result<Vec<Value>> {
        self.pages(&format!("/Playlists/{}/Items", id(list)?), 250000)
    }
    pub fn tracks(&self, folder: &str) -> Result<Vec<Value>> {
        let query = match folder {
            "recent" => "sortBy=DateCreated&sortOrder=Descending",
            "favorites" => {
                "sortBy=AlbumArtist,Album,ParentIndexNumber,IndexNumber,SortName&isFavorite=true"
            }
            _ => "sortBy=AlbumArtist,Album,ParentIndexNumber,IndexNumber,SortName",
        };
        let rows = self.pages(
            &format!("/Items?recursive=true&includeItemTypes=Audio&{query}"),
            if folder == "recent" { 100 } else { 250000 },
        )?;
        let tracks = rows
            .iter()
            .map(|v| song(v, &self.scope))
            .collect::<Result<Vec<_>>>()?;
        if !check(&tracks, &self.scope) {
            return Err(BAD);
        }
        Ok(tracks)
    }
    pub fn read(&self) -> Option<Vec<Value>> {
        let p = self.cache.as_ref()?;
        let info = p.symlink_metadata().ok()?;
        if !info.is_file() || info.len() >= 128 << 20 {
            return None;
        }
        let rows: Vec<_> = serde_json::from_slice(&std::fs::read(p).ok()?).ok()?;
        check(&rows, &self.scope).then_some(rows)
    }
    pub fn refresh(&mut self) -> Result<()> {
        let tracks = self.tracks("music")?;
        if let Some(p) = &self.cache {
            let tmp = p.with_extension(uuid::Uuid::new_v4().to_string());
            if let Ok(mut f) = std::fs::File::create_new(&tmp) {
                if serde_json::to_writer(&mut f, &tracks).is_ok() {
                    let _ = std::fs::rename(&tmp, p);
                }
                let _ = std::fs::remove_file(tmp);
            }
        }
        self.tracks = Some(tracks);
        self.ranges.clear();
        Ok(())
    }
    fn browse(&mut self, folder: &str, query: Option<&str>) -> Result<Vec<Value>> {
        if let Some(rows) = self.ranges.get(folder) {
            return Ok(rows.clone());
        }
        if folder.is_empty() && query.is_none() {
            let mut out = vec![
                json!({"folder":"music","title":"All Music"}),
                json!({"folder":"artists","title":"Artists"}),
            ];
            if self.online() {
                out.extend([
                    json!({"folder":"favorites","title":"Favorites"}),
                    json!({"folder":"recent","title":"Recently Added"}),
                ]);
                for v in self.lists().unwrap_or_default() {
                    out.push(json!({"folder":format!("list/{}",id(text(&v["Id"]))?),"title":text(&v["Name"]).chars().take(200).collect::<String>()}))
                }
            }
            return Ok(out);
        }
        if matches!(folder, "favorites" | "recent") {
            return Ok(self.tracks(folder)?.iter().map(fields).collect());
        }
        if let Some(list) = folder.strip_prefix("list/") {
            let mut copies = HashMap::new();
            let mut out = vec![];
            for e in self.entries(list)? {
                if let Ok(t) = song(&e, &self.scope) {
                    let mut v = fields(&t);
                    let url = text(&v["url"]);
                    let n = copies.entry(url.to_owned()).or_insert(0);
                    *n += 1;
                    if *n > 1 {
                        v["url"] = json!(format!("{url}?copy={n}"))
                    }
                    out.push(v)
                }
            }
            return Ok(out);
        }
        if self.tracks.is_none() {
            self.refresh()?
        }
        let rows = self.tracks.as_ref().unwrap();
        if let Some(q) = query {
            let words: Vec<_> = q.split_whitespace().map(fold).collect();
            return Ok(rows
                .iter()
                .filter(|t| {
                    let s = fold(
                        &["title", "artist", "album", "albumArtist", "genre", "year"]
                            .map(|k| text(&t[k]))
                            .join(" "),
                    );
                    words.iter().all(|w| s.contains(w))
                })
                .map(fields)
                .collect());
        }
        if folder == "music" {
            return Ok(rows.iter().map(fields).collect());
        }
        if folder == "artists" {
            let groups: BTreeMap<_, _> = rows.iter().map(|v| (key(group(v)), group(v))).collect();
            return Ok(groups.into_iter().map(|(k,s)|json!({"folder":format!("artist/{k}"),"title":if s.is_empty(){"Unknown artist"}else{s}})).collect());
        }
        if let Some(a) = folder.strip_prefix("artist/") {
            let mut seen = HashSet::new();
            return Ok(rows.iter().filter(|v|key(group(v))==a&&seen.insert(album(v))).map(|v|json!({"folder":format!("album/{}",album(v)),"title":if text(&v["album"]).is_empty(){"Unknown album"}else{text(&v["album"])}})).collect());
        }
        if let Some(a) = folder.strip_prefix("album/") {
            return Ok(rows.iter().filter(|v| album(v) == a).map(fields).collect());
        }
        Err(BAD)
    }
    pub fn page(&mut self, e: &Value) -> Result<Value> {
        let folder = text(&e["folder"]);
        let off = e["offset"].as_u64().unwrap_or_default() as usize;
        let query = e["query"].as_str();
        let key = (folder.to_owned(), query.map(str::to_owned));
        if off == 0 || self.last.0 != key {
            let mut rows = self.browse(folder, query)?;
            if rows.len() > 10000 {
                if self.ranges.len() >= 100 {
                    self.ranges.clear()
                }
                rows=rows.chunks(5000).enumerate().map(|(i,chunk)|{
 let name=format!("part/{}",uuid::Uuid::new_v4());self.ranges.insert(name.clone(),chunk.to_vec());
 json!({"folder":name,"title":format!("{} to {}",5000*i+1,5000*i+chunk.len())})
 }).collect();
            }
            self.last = (key, rows);
        }
        let rows = &self.last.1;
        let mut size = 0;
        let data = rows
            .iter()
            .skip(off)
            .take(500)
            .take_while(|r| {
                size += r.to_string().len() + 1;
                size < 62000
            })
            .collect::<Vec<_>>();
        if data.is_empty() && off < rows.len() {
            return Err(BAD);
        }
        Ok(json!({"items":data,"more":off+data.len()<rows.len()}))
    }
}

#[test]
fn catalog_and_accounts() -> Result<()> {
    let base = address("https://music.example/prefix/web/index.html#home")?;
    assert_eq!(base, "https://music.example/prefix");
    for bad in [
        "http://music.example",
        "https://user:pass@music.example",
        "file:///a",
        "",
    ] {
        assert!(address(bad).is_err());
    }
    let user = "1".repeat(32);
    let album = "a".repeat(32);
    let login = json!({"account":{"server":base,"deviceID":uuid::Uuid::new_v4().to_string(),"userID":user},"token":"fixture"});
    let dir = tempfile::tempdir().unwrap();
    let mut c = Client::open(&base, &login, Some(&dir.path().to_owned()), Arc::default())?;
    let scope = c.scope.clone();
    let rows=(1..4).map(|n|song(&json!({"Name":format!("Café {n}"),"Id":format!("{n:032x}"),"Type":"Audio","AlbumId":if n==2{&album}else{&user},"AlbumArtist":"Group","RunTimeTicks":15000000,"Container":if n==1{"mov,mp4,m4a"}else{"ogg"}}),&scope)).collect::<Result<Vec<_>>>()?;
    let first = text(&rows[0]["url"]);
    let second = text(&rows[1]["url"]);
    assert_eq!(rows[0]["length"], 1.5);
    assert!(first.ends_with(".m4a"));
    assert!(convert(entry(second, &scope)?.1));
    assert!(entry(first, "another").is_err());
    for suffix in [
        "/",
        ".mp3",
        "%2F",
        "?copy=-1",
        "?copy=01",
        "#foo",
        "?api_key=test",
    ] {
        assert!(entry(&format!("{first}{suffix}"), &scope).is_err())
    }
    assert!(entry(&format!("{first}?copy=2"), &scope).is_ok());
    c.tracks = Some(rows.clone());
    assert_eq!(c.browse("", Some("Cafe 2 group"))?, [fields(&rows[1])]);
    assert_eq!(c.browse("", None)?.len(), 2);
    assert_eq!(c.browse("music", None)?.len(), 3);
    assert_eq!(c.browse("artist/Group", None)?.len(), 2);
    assert_eq!(
        c.browse(&format!("album/{user}"), None)?,
        [fields(&rows[0]), fields(&rows[2])]
    );
    let file = c.cache.as_ref().unwrap();
    std::fs::write(file, json!(rows).to_string()).unwrap();
    assert_eq!(c.read(), Some(rows.clone()));
    assert!(!check(&rows, "other"));
    std::fs::write(file, json!([rows[0], rows[0]]).to_string()).unwrap();
    assert!(c.read().is_none());
    std::fs::write(file, "[").unwrap();
    assert!(c.read().is_none());
    Ok(())
}
