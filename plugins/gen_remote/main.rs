#[cfg(unix)]
mod server;
#[cfg(unix)]
fn main() {
    server::run()
}
#[cfg(not(unix))]
fn main() {
    eprintln!("Remote requires a macOS plug-in host")
}
