use super::*;
const CONNECT: &str = "Connect to Jellyfin first.";
const STALE: &str = "Playlist changed. Refresh and try again.";
const CHECK: &str = "Could not verify the change. Refresh before retrying.";
const SELECT: &str = "Select only songs from this Jellyfin account.";
pub fn hello() {
    send(json!({"cmd":"window","id":"jellyfin","title":"Jellyfin Playlists","height":290}));
    send(
        json!({"cmd":"menu","items":[{"id":"add","title":"Add to Jellyfin Playlist..."},{"id":"favorite","title":"Add to Jellyfin Favorites"},{"id":"unfavorite","title":"Remove from Jellyfin Favorites"},{"id":"mix","title":"Enqueue Jellyfin Instant Mix"}]}),
    );
}
#[derive(Default)]
pub struct Editor {
    lists: Vec<Value>,
    current: Option<(String, String)>,
    rows: Vec<Value>,
    can_edit: bool,
    selected: Option<usize>,
    confirm: Option<usize>,
    queue: Vec<String>,
    complete: bool,
    add: Vec<String>,
}
fn ids(urls: &[String], scope: &str) -> Result<Vec<String>> {
    if urls.is_empty() {
        return Err(SELECT);
    }
    urls.iter()
        .map(|s| entry(s, scope).map(|v| v.0.to_owned()).map_err(|_| SELECT))
        .collect()
}
fn row_ids(rows: &[Value]) -> Result<Vec<String>> {
    rows.iter().map(|v| id(text(&v["Id"]))).collect()
}
fn keys(rows: &[Value]) -> Vec<&str> {
    rows.iter().map(|v| text(&v["PlaylistItemId"])).collect()
}
impl Client {
    fn editable(&self, list: &str) -> Result<bool> {
        Ok(self
            .web
            .get(&format!("/Playlists/{list}/Users/{}", id(&self.user)?))?["CanEdit"]
            == true)
    }
    fn check_list(&self, list: &str, name: &str) -> Result<()> {
        let v = self
            .web
            .get(&format!("/Items/{list}?userId={}", self.user))?;
        if id(text(&v["Id"]))? != list || v["Name"] != name {
            return Err(STALE);
        }
        Ok(())
    }
}
impl Editor {
    fn menu(&mut self, c: &Client, action: &str, urls: &[String]) -> Result<()> {
        let songs = ids(urls, &c.scope)?;
        match action {
            "add" => {
                self.add = songs;
                send(json!({"cmd":"window_show","window":"jellyfin"}));
                self.open(c, None)?;
            }
            "mix" => {
                if songs.len() != 1 {
                    return Err("Select one Jellyfin song for Instant Mix.");
                }
                let data = c.web.get(&format!(
                    "/Songs/{}/InstantMix?userId={}&limit=50&fields=Genres",
                    songs[0], c.user
                ))?;
                for v in data["Items"].as_array().ok_or(BAD)?.iter().take(50) {
                    let mut song = catalog::fields(&catalog::song(v, &c.scope)?);
                    song["cmd"] = json!("enqueue");
                    send(song);
                    thread::sleep(Duration::from_millis(65));
                }
            }
            "favorite" | "unfavorite" => {
                let on = action == "favorite";
                let mut seen = std::collections::HashSet::new();
                for song in songs.into_iter().filter(|s| seen.insert(s.clone())) {
                    c.web.json(
                        if on { "POST" } else { "DELETE" },
                        &format!("/UserFavoriteItems/{song}?userId={}", c.user),
                        None,
                    )?;
                    if c.web
                        .get(&format!("/UserItems/{song}/UserData?userId={}", c.user))?["IsFavorite"]
                        != on
                    {
                        return Err(CHECK);
                    }
                }
                send(json!({"cmd":"library_changed"}));
            }
            _ => return Err(BAD),
        }
        Ok(())
    }
    fn open(&mut self, c: &Client, list: Option<(String, String)>) -> Result<()> {
        self.selected = None;
        self.confirm = None;
        self.can_edit = false;
        self.current = None;
        self.rows.clear();
        if let Some((key, _)) = &list {
            self.rows = c.entries(key)?;
            self.can_edit = c.editable(key).unwrap_or(false)
        } else {
            self.lists = c.lists()?
        }
        self.current = list;
        self.draw();
        Ok(())
    }
    fn create(&mut self, c: &Client, name: &str, queue: bool) -> Result<()> {
        if name.is_empty() {
            return Err("Enter a new playlist name.");
        }
        let songs = if queue {
            if !self.complete {
                return Err("Wait for the complete queue.");
            }
            ids(&self.queue, &c.scope)?
        } else {
            self.add.clone()
        };
        let result = c.web.json(
            "POST",
            "/Playlists",
            Some(json!({"Name":name,"Ids":songs,"MediaType":"Audio","IsPublic":false})),
        )?;
        let key = id(text(&result["Id"]))?;
        c.check_list(&key, name)?;
        if row_ids(&c.entries(&key)?)? != songs {
            return Err(CHECK);
        }
        self.add.clear();
        self.open(c, Some((key, name.into())))
    }
    fn change(&mut self, c: &Client, action: &str, name: &str) -> Result<()> {
        let (key, mut old) = self.current.clone().ok_or(STALE)?;
        if !self.can_edit || !c.editable(&key)? {
            return Err("Playlist is read-only.");
        }
        c.check_list(&key, &old)?;
        let path = format!("/Playlists/{key}");
        if action == "rename" {
            if name.is_empty() {
                return Err("Enter a playlist name.");
            }
            c.web.json("POST", &path, Some(json!({"Name":name})))?;
            c.check_list(&key, name)?;
            old = name.into();
        } else {
            let before = c.entries(&key)?;
            if row_ids(&self.rows)? != row_ids(&before)? || keys(&self.rows) != keys(&before) {
                return Err(STALE);
            }
            let mut expected = before;
            let wanted = if action == "add" {
                if self.add.is_empty() {
                    return Err(SELECT);
                }
                let mut songs = row_ids(&expected)?;
                c.web.json(
                    "POST",
                    &format!("{path}/Items?ids={}&userId={}", self.add.join(","), c.user),
                    None,
                )?;
                songs.append(&mut self.add);
                songs
            } else {
                let i = self.selected.ok_or("Select a song first.")?;
                let k = id(text(&expected.get(i).ok_or(STALE)?["PlaylistItemId"]))?;
                if keys(&expected)
                    .iter()
                    .filter(|v| id(v).as_ref() == Ok(&k))
                    .count()
                    != 1
                {
                    return Err(STALE);
                }
                if action == "remove" {
                    c.web
                        .json("DELETE", &format!("{path}/Items?entryIds={k}"), None)?;
                    expected.remove(i);
                } else {
                    let to = i
                        .checked_add_signed(if action == "up" { -1 } else { 1 })
                        .filter(|&i| i < expected.len())
                        .ok_or("Already at the edge.")?;
                    c.web
                        .json("POST", &format!("{path}/Items/{k}/Move/{to}"), None)?;
                    expected.swap(i, to);
                }
                row_ids(&expected)?
            };
            let after = c.entries(&key)?;
            if row_ids(&after)? != wanted || action != "add" && keys(&after) != keys(&expected) {
                return Err(CHECK);
            }
        }
        self.open(c, Some((key, old)))
    }
    pub fn handle(&mut self, client: Option<&Client>, e: &Value) -> Result<()> {
        let event = text(&e["event"]);
        let action = text(&e["id"]);
        if event == "playlist" || event == "menu_click" {
            if e["truncated"] == true {
                return Err(SELECT);
            }
            let urls = e["tracks"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|t| text(&t["url"]).to_owned())
                .collect::<Vec<_>>();
            if event == "menu_click" {
                return self.menu(client.ok_or(CONNECT)?, action, &urls);
            }
            let offset = e["offset"].as_u64().unwrap_or_default() as usize;
            if offset == 0 {
                self.queue.clear()
            }
            self.complete = false;
            if offset != self.queue.len() {
                return Err(SELECT);
            }
            self.queue.extend(urls);
            self.complete = e["more"] != true
                && e["total"]
                    .as_u64()
                    .is_none_or(|n| n == self.queue.len() as u64);
            return Ok(());
        }
        if e["window"] != "jellyfin" {
            return Ok(());
        }
        let Some(c) = client else {
            send(
                json!({"cmd":"window_lines","window":"jellyfin","lines":["Connect to Jellyfin in Configure."]}),
            );
            return Ok(());
        };
        if event == "window_shown" {
            return self.open(c, None);
        }
        if event == "window_click" {
            let i = e["line"]
                .as_u64()
                .and_then(|n| n.checked_sub(1))
                .ok_or("Choose an entry.")? as usize;
            if self.current.is_none() {
                let list = self.lists.get(i).ok_or(STALE)?;
                return self.open(
                    c,
                    Some((id(text(&list["Id"]))?, text(&list["Name"]).to_owned())),
                );
            }
            if i < self.rows.len() {
                self.selected = Some(i);
                self.confirm = None;
                send(json!({"cmd":"window_select","window":"jellyfin","line":i+1}));
                send(json!({"cmd":"window_set","window":"jellyfin","id":"remove","text":"Remove"}));
            }
            return Ok(());
        }
        if action == "remove" && self.selected.is_some() && self.confirm != self.selected {
            self.confirm = self.selected;
            send(json!({"cmd":"window_set","window":"jellyfin","id":"remove","text":"Confirm"}));
            return Ok(());
        }
        self.confirm = None;
        let name = text(&e["values"]["name"]).trim();
        match action {
            "back" | "cancel" => {
                if action == "cancel" {
                    self.add.clear()
                }
                return self.open(c, None);
            }
            "new" | "save" => self.create(c, name, action == "save")?,
            "rename" | "add" | "up" | "down" | "remove" => self.change(c, action, name)?,
            _ => return Ok(()),
        }
        send(json!({"cmd":"library_changed"}));
        Ok(())
    }
    fn draw(&self) {
        let mut controls = vec![];
        let mut lines = vec![];
        let button = |key: &str, title: &str, bar: &str| json!({"id":key,"type":"button","text":title,"bar":bar});
        if let Some((_, name)) = &self.current {
            controls.push(button("back", "Back", "top"));
            if self.can_edit {
                controls.push(json!({"type":"edit","id":"name","text":name.chars().take(200).collect::<String>()}));
                controls.push(button("rename", "Rename", "top"));
                if self.add.is_empty() {
                    controls.extend([
                        button("up", "Up", "bottom"),
                        button("down", "Down", "bottom"),
                        button("remove", "Remove", "bottom"),
                    ])
                } else {
                    controls.extend([
                        button("add", &format!("Add {}", self.add.len()), "bottom"),
                        button("cancel", "Cancel", "bottom"),
                    ])
                }
            }
            lines.push(format!(
                "{name}{}",
                if self.can_edit { "" } else { " (read only)" }
            ))
        } else {
            controls.push(json!({"type":"edit","id":"name","text":""}));
            controls.push(button("new", "New", "top"));
            if self.add.is_empty() {
                controls.extend([
                    button("save", "Save Queue", "top"),
                    button("back", "Refresh", "bottom"),
                ]);
                lines.push("Playlists · Enter a name to create".into())
            } else {
                controls.push(button("cancel", "Cancel", "top"));
                lines.push(format!(
                    "Choose a playlist for {} selected, or create one",
                    self.add.len()
                ))
            }
        }
        let mut size = 0;
        for row in if self.current.is_some() {
            &self.rows
        } else {
            &self.lists
        } {
            let title = text(&row["Name"]).chars().take(100).collect::<String>();
            size += json!(title).to_string().len() + 1;
            if lines.len() >= 1999 || size > 62000 {
                break;
            }
            lines.push(title)
        }
        send(json!({"cmd":"window_controls","window":"jellyfin","controls":controls}));
        send(json!({"cmd":"window_lines","window":"jellyfin","lines":lines}));
    }
}
#[test]
fn playlist_identity() {
    let first = format!("plugin://{ID}/user/{:032x}.mp3", 1);
    let second = format!("plugin://{ID}/user/{:032x}.mp3", 2);
    let mut queue = vec![second.clone(), first, format!("{second}?copy=2")];
    assert_eq!(
        ids(&queue, "user").unwrap(),
        [2, 1, 2].map(|n| format!("{n:032x}"))
    );
    assert!(ids(&queue, "other").is_err());
    queue.push("/local.mp3".into());
    assert!(ids(&queue, "user").is_err());
    assert!(ids(&[], "user").is_err());
}
