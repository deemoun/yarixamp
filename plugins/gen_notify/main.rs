//! Debounce track changes independently of the player's position update rate.
use serde_json::{Value, json};
use std::{
    io::{self, BufRead},
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

fn main() {
    let (tx, rx) = mpsc::sync_channel(16);
    thread::spawn(move || {
        for line in io::stdin().lock().lines().map_while(Result::ok) {
            if let Ok(event) = serde_json::from_str::<Value>(&line)
                && tx.send(event).is_err()
            {
                break;
            }
        }
    });
    let mut track: Option<(String, String, String)> = None;
    let mut notified = None;
    let mut playing = false;
    let mut due: Option<Instant> = None;
    loop {
        let event = match due {
            None => match rx.recv() {
                Ok(v) => v,
                Err(_) => break,
            },
            Some(t) => match rx.recv_timeout(t.saturating_duration_since(Instant::now())) {
                Ok(v) => v,
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
                Err(_) => {
                    due = None;
                    if let Some((ref url, ref title, ref artist)) = track {
                        println!("{}", notification(url, title, artist));
                        notified = track.clone();
                    }
                    continue;
                }
            },
        };
        let field = |key: &str| event[key].as_str().unwrap_or_default().to_owned();
        match event["event"].as_str() {
            Some("quit") => break,
            Some("state") => playing = event["state"] == "playing",
            Some("track") if event["url"].is_string() => {
                let new = Some((field("url"), field("title"), field("artist")));
                if track != new {
                    track = new;
                    due = None;
                }
            }
            _ => continue,
        }
        if playing && track.is_some() && track != notified {
            due.get_or_insert_with(|| Instant::now() + Duration::from_secs(1));
        } else {
            due = None;
        }
    }
}
fn notification(url: &str, title: &str, artist: &str) -> Value {
    let title = if title.is_empty() {
        url.rsplit('/').next().unwrap_or(url)
    } else {
        title
    };
    let mut v = json!({"cmd":"notify","title":title.chars().take(200).collect::<String>()});
    if !artist.is_empty() {
        v["text"] = json!(artist.chars().take(200).collect::<String>())
    }
    v
}
#[test]
fn untagged() {
    assert_eq!(
        notification("/test/a.wav", "", ""),
        json!({"cmd":"notify","title":"a.wav"})
    );
}
