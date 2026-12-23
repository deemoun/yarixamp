// Block until the host sends a JSON line. Keep stdout for commands only.
use serde_json::{Value, json};
use std::io::{self, BufRead, Write};
fn main() -> io::Result<()> {
    let mut greeting = "Now playing".to_owned();
    for line in io::stdin().lock().lines() {
        let Ok(event) = serde_json::from_str::<Value>(&line?) else {
            continue;
        };
        let kind = event["event"].as_str().unwrap_or_default();
        if matches!(kind, "hello" | "settings")
            && let Some(s) = event["settings"]["greeting"].as_str()
        {
            greeting = s.to_owned();
        }
        let status = match kind {
            "hello" if greeting.is_empty() => "My Plugin ready".into(),
            "hello" => format!("{greeting} — ready"),
            "track" => {
                let title = event["title"].as_str().unwrap_or_default().trim();
                if title.is_empty() {
                    continue;
                }
                if greeting.is_empty() {
                    title.to_owned()
                } else {
                    format!("{greeting}: {title}")
                }
            }
            "quit" => break,
            "error" => {
                eprintln!("Host error: {}", event["code"]);
                continue;
            }
            _ => continue,
        };
        println!(
            "{}",
            json!({"cmd":"status","text":status.chars().take(200).collect::<String>()})
        );
        io::stdout().flush()?;
    }
    Ok(())
}
