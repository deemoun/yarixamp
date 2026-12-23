#[cfg(not(target_os = "macos"))]
fn main() {}
#[cfg(target_os = "macos")]
mod stats;
#[cfg(target_os = "macos")]
fn main() {
    if let Err(err) = stats::run() {
        eprintln!("{err}");
        println!(
            "{}",
            serde_json::json!({"cmd":"status","text":"Cannot open or update listening history"})
        );
        std::process::exit(1);
    }
}
