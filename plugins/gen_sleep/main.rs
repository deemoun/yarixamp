use serde_json::{Value, json};
use std::{
    sync::mpsc,
    time::{Duration, Instant},
};

const END: &str = "At end of current track";

fn emit(v: Value) {
    println!("{v}")
}
fn reset() {
    emit(json!({"cmd":"setting","key":"timer","value":"Off"}))
}
fn display(skin: bool, left: &str, unit: &str) {
    if skin {
        emit(json!({"cmd":"skin_text","id":"left","text":left}));
        emit(json!({"cmd":"skin_text","id":"unit","text":unit}));
    }
}
fn main() {
    let minute = Duration::from_secs_f64(
        std::env::var("GEN_SLEEP_SECONDS_PER_MINUTE")
            .ok()
            .and_then(|s| s.parse().ok())
            .filter(|n| (0.01..=3600.).contains(n))
            .unwrap_or(60.),
    );
    let (tx, rx) = mpsc::sync_channel(16);
    std::thread::spawn(move || {
        for line in std::io::stdin().lines().map_while(Result::ok) {
            if let Ok(v) = serde_json::from_str::<Value>(&line)
                && tx.send(v).is_err()
            {
                break;
            }
        }
    });
    let mut skin = false;
    let mut timer = "Off".to_owned();
    let mut action = "fadeout";
    let mut deadline: Option<Instant> = None;
    let mut left = 0u32;
    loop {
        let input = if let Some(end) = deadline {
            match rx.recv_timeout(end.saturating_duration_since(Instant::now())) {
                Ok(v) => v,
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    left -= 1;
                    if left > 0 {
                        deadline = Some(end + minute);
                        display(skin, &left.to_string(), "MIN LEFT");
                        continue;
                    }
                    emit(json!({"cmd":action}));
                    reset();
                    json!({"event":"settings","settings":{"timer":"Off"}})
                }
            }
        } else if let Ok(v) = rx.recv() {
            v
        } else {
            break;
        };
        let settings = &input["settings"];
        let next = match input["event"].as_str() {
            Some("quit") => break,
            Some("hello" | "settings") => {
                if let Some(value) = settings["action"].as_str() {
                    action = match value {
                        "Pause" => "pause",
                        "Stop" => "stop",
                        _ => "fadeout",
                    }
                }
                if input["event"] == "hello" {
                    skin = input["supports"]
                        .as_array()
                        .is_some_and(|a| a.iter().any(|v| v == "window.skin"));
                    if settings["timer"].as_str().is_some_and(|s| s != "Off") {
                        reset()
                    }
                    "Off"
                } else {
                    settings["timer"].as_str().unwrap_or(&timer)
                }
            }
            Some("state") if input["state"] == "stopped" && timer == END => "Off",
            _ => continue,
        };
        if next == timer {
            continue;
        }
        if timer == END {
            emit(json!({"cmd":"stop_after_current","on":false}));
            if input["event"] == "state" {
                reset()
            }
        }
        timer = next.to_owned();
        deadline = None;
        match timer.as_str() {
            END => {
                emit(json!({"cmd":"stop_after_current","on":true}));
                emit(json!({"cmd":"status","text":"Sleep timer: end of current track"}));
                display(skin, "END", "OF TRACK");
            }
            "Off" => {
                emit(json!({"cmd":"status","text":"Sleep timer: off"}));
                display(skin, "OFF", "");
            }
            _ => {
                left = timer
                    .split_whitespace()
                    .next()
                    .and_then(|n| n.parse().ok())
                    .unwrap_or(0);
                if left == 0 {
                    timer = "Off".into();
                    reset();
                    display(skin, "OFF", "");
                    continue;
                }
                deadline = Some(Instant::now() + minute);
                emit(json!({"cmd":"status","text":format!("Sleep timer: {left} min")}));
                display(skin, &left.to_string(), "MIN LEFT");
            }
        }
    }
}
