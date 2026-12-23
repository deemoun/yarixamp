#[cfg(not(target_os = "macos"))]
fn main() {}
#[cfg(target_os = "macos")]
fn main() {
    client::run()
}
#[cfg(target_os = "macos")]
mod client;
#[cfg(target_os = "macos")]
#[path = "../media/mod.rs"]
mod media;
