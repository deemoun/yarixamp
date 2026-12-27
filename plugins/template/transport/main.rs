// Only a user-initiated button event can change playback.
use yarixamp_plugin_sdk::{Command, run};

fn main() -> std::io::Result<()> {
    run(|host, kind, event| {
        if !host.supports("player") {
            return Ok(());
        }
        match kind {
            "button" if event["key"] == "apply" => {
                let Some(percent) = host.setting("level").as_u64().filter(|&n| n <= 100) else {
                    return Ok(());
                };
                host.command(Command::Volume(percent as u8))
            }
            "button" if event["key"] == "pause" => host.command(Command::Pause),
            "error" if event["code"] == "denied" && event["cmd"] != "status" => {
                host.command(Command::Status("Playback permission required"))
            }
            _ => Ok(()),
        }
    })
}
