use serde_json::{Value, json};
use url::Url;

const PREFIX: &str = "plugin://com.example.yarixamp.library/track/";
const SONGS: [(&str, &str, &str); 3] = [
    ("one", "One", "First Album"),
    ("two", "Two", "First Album"),
    ("three", "Three", "Second Album"),
];

fn main() {
    let mut base = Url::parse("http://127.0.0.1:8000/").unwrap();
    for line in std::io::stdin().lines().map_while(Result::ok) {
        let Ok(v) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        let req = &v["request"];
        let folder = |id: &str, title: &str| json!({"folder":id,"title":title});
        let song = |i: usize| {
            let (id, title, album) = SONGS[i];
            json!({"url":format!("{PREFIX}{id}"),"title":title,"album":album,"artist":"Example Artist","duration":0})
        };
        let items = match v["event"].as_str() {
            Some("quit") => break,
            Some("hello" | "settings") => {
                if let Some(s) = v["settings"]["music_url"].as_str()
                    && let Ok(url) = Url::parse(&format!("{}/", s.trim_end_matches('/')))
                    && matches!(url.scheme(), "http" | "https")
                    && url.username().is_empty()
                    && url.password().is_none()
                    && url.query().is_none()
                    && url.fragment().is_none()
                {
                    base = url
                }
                continue;
            }
            Some("track_info") => {
                let item = v["url"]
                    .as_str()
                    .and_then(|u| u.strip_prefix(PREFIX))
                    .and_then(|id| SONGS.iter().find(|t| t.0 == id));
                let reply = if let Some((_, title, album)) = item {
                    json!({"cmd":"track_info","request":req,"title":title,"artist":"Example Artist","album":album,"format":"MP3","art":format!("{base}cover.jpg")})
                } else {
                    json!({"cmd":"track_info","request":req,"error":"Unknown track"})
                };
                println!("{reply}");
                continue;
            }
            Some("resolve") => {
                let url = &v["url"];
                let response = if let Some(id) = url
                    .as_str()
                    .and_then(|s| s.strip_prefix(PREFIX))
                    .filter(|s| SONGS.iter().any(|t| t.0 == *s))
                {
                    json!({"cmd":"resolved","url":url,"stream":format!("{base}{id}.mp3"),"art":format!("{base}cover.jpg")})
                } else {
                    json!({"cmd":"resolved","url":url,"error":"This track is no longer in the library"})
                };
                println!("{response}");
                continue;
            }
            Some("browse") => match v["folder"].as_str() {
                Some("") => vec![
                    folder("artists", "Artists"),
                    folder("playlist/road-trip", "Road trip"),
                ],
                Some("artists") => vec![folder("artist/example", "Example Artist")],
                Some("artist/example") => vec![
                    folder("album/first", "First Album"),
                    folder("album/second", "Second Album"),
                ],
                Some("album/first") => vec![song(0), song(1)],
                Some("album/second") => vec![song(2)],
                Some("playlist/road-trip") => vec![song(2), song(0), song(1)],
                _ => {
                    println!(
                        "{}",
                        json!({"cmd":"items","request":req,"error":"No such folder"})
                    );
                    continue;
                }
            },
            Some("search") => {
                let q = v["query"].as_str().unwrap_or_default().to_lowercase();
                [0, 2, 1]
                    .into_iter()
                    .filter(|&i| {
                        let (_, title, album) = SONGS[i];
                        format!("{title} Example Artist {album}")
                            .to_lowercase()
                            .contains(&q)
                    })
                    .map(song)
                    .collect()
            }
            _ => continue,
        };
        let start = (v["offset"].as_u64().unwrap_or(0) as usize).min(items.len());
        let end = (start + 2).min(items.len());
        println!(
            "{}",
            json!({"cmd":"items","request":req,"more":end<items.len(),"items":items[start..end]})
        );
    }
}
