use super::*;
pub(super) struct Account {
    root: Url,
    user: String,
    password: String,
}

unsafe extern "C" {
    fn CC_MD5(data: *const u8, len: u32, digest: *mut u8) -> *mut u8;
}
pub(super) fn token(password: &str, salt: &str) -> String {
    let value = format!("{password}{salt}");
    let mut digest = [0; 16];
    unsafe {
        CC_MD5(value.as_ptr(), value.len() as u32, digest.as_mut_ptr());
    }
    digest.iter().map(|x| format!("{x:02x}")).collect()
}
impl Account {
    pub fn new(server: &str, user: String, password: String) -> Result<Self> {
        let mut root =
            Url::parse(server.trim()).map_err(|_| "Enter an http:// or https:// server address")?;
        if !web(&root) || root.query().is_some() {
            return Err("Use a server address without credentials, query or fragment");
        }
        if user.trim().is_empty()
            || password.is_empty()
            || user.len() > 1024
            || password.len() > 4096
        {
            return Err("Check username and password");
        }
        let path = root
            .path()
            .trim_end_matches('/')
            .trim_end_matches("/rest")
            .trim_end_matches("/app")
            .to_owned();
        root.set_path(&format!("{path}/rest/"));
        Ok(Self {
            root,
            user,
            password,
        })
    }
}
impl Connection {
    pub(super) fn url(&self, method: &str, params: &[(&str, &str)]) -> Result<Url> {
        let guard = self.account.lock().unwrap();
        let a = guard.as_ref().ok_or("Disconnected")?;
        let salt = uuid::Uuid::new_v4().simple().to_string();
        let mut url = a
            .root
            .join(&format!("{method}.view"))
            .map_err(|_| "Invalid server")?;
        url.query_pairs_mut()
            .extend_pairs([
                ("u", a.user.as_str()),
                ("t", &token(&a.password, &salt)),
                ("s", &salt),
                ("c", "YarixAmp"),
                ("v", "1.16.1"),
                ("f", "json"),
            ])
            .extend_pairs(params);
        Ok(url)
    }
}
fn text(v: &Value, key: &str) -> String {
    match &v[key] {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        _ => String::new(),
    }
}
fn array(v: &Value) -> Result<&[Value]> {
    match v {
        Value::Null => Ok(&[]),
        Value::Array(a) => Ok(a),
        _ => Err("Invalid Subsonic list"),
    }
}
pub(super) fn browse(c: &Arc<Connection>, page: &Page) -> Result<Vec<Entry>> {
    use Page::*;
    let (method, key, list, params) = match page {
        Artists => ("getArtists", "artists", "index", vec![]),
        Artist(id) => ("getArtist", "artist", "album", vec![("id", id.as_str())]),
        Album(id) => ("getAlbum", "album", "song", vec![("id", id.as_str())]),
        Lists => ("getPlaylists", "playlists", "playlist", vec![]),
        List(id) => (
            "getPlaylist",
            "playlist",
            "entry",
            vec![("id", id.as_str())],
        ),
        Search(q) => (
            "search3",
            "searchResult3",
            "song",
            vec![
                ("query", q.as_str()),
                ("artistCount", "0"),
                ("albumCount", "0"),
                ("songCount", "500"),
            ],
        ),
        _ => return Err("Unknown page"),
    };
    let data = c.get(&c.url(method, &params)?)?;
    let json: Value = serde_json::from_slice(&data).map_err(|_| "Invalid Subsonic JSON")?;
    let body = &json["subsonic-response"];
    if body["status"] != "ok" {
        return Err("Subsonic rejected the request. Check server and credentials.");
    }
    if !body[key].is_object() {
        return Err("Invalid Subsonic response");
    }
    let mut rows = vec![];
    for item in array(&body[key][list])? {
        let group = if matches!(page, Artists) {
            array(&item["artist"])?
        } else {
            std::slice::from_ref(item)
        };
        for v in group {
            let id = text(v, "id");
            if id.is_empty() || v["isVideo"] == true {
                continue;
            }
            let name = text(v, "name");
            rows.push(match page {
                Artists => folder(&name, Artist(id)),
                Artist(_) => folder(&name, Album(id)),
                Lists => folder(&name, List(id)),
                _ => song(
                    c,
                    Resource::Song(id, v["coverArt"].as_str().map(String::from)),
                    &text(v, "title"),
                    &text(v, "artist"),
                    &text(v, "album"),
                    v["duration"].as_f64().unwrap_or_default(),
                ),
            });
            if rows.len() >= MAX {
                return Ok(rows);
            }
        }
    }
    Ok(rows)
}
