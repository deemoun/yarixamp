use yarixamp_plugin_sdk::{Command, run};

fn main() -> std::io::Result<()> {
    run(|host, kind, event| {
        let greeting = host.setting("greeting").as_str().unwrap_or("Now playing");
        let status = match kind {
            "hello" if greeting.is_empty() => "My Plugin ready".into(),
            "hello" => format!("{greeting} — ready"),
            "track" => {
                let title = event["title"].as_str().unwrap_or_default().trim();
                if title.is_empty() {
                    return Ok(());
                }
                if greeting.is_empty() {
                    title.to_owned()
                } else {
                    format!("{greeting}: {title}")
                }
            }
            "error" => {
                eprintln!("Host rejected a command");
                return Ok(());
            }
            _ => return Ok(()),
        };
        host.command(Command::Status(&status))
    })
}
