//! Bounded requests for user-initiated downloads from fixed endpoints.
pub fn download(url: &str) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    bounded(url, 128 * 1024)
}

pub fn bounded(url: &str, limit: u64) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    request(url, limit, false)
}

pub fn plugin_archive(
    tag: &str,
    asset: &str,
    limit: u64,
) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let url = format!("https://github.com/deemoun/yarixamp/releases/download/{tag}/{asset}");
    request(&url, limit, true).map_err(|e| {
        format!("{e} Choose “From ZIP folder…” to install the original ZIP for {tag} locally.")
            .into()
    })
}

#[cfg(target_os = "macos")]
fn request(url: &str, limit: u64, release: bool) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    use std::{
        io::Read,
        process::{Command, Stdio},
    };
    let mut cmd = Command::new("/usr/bin/curl");
    cmd.arg("--disable");
    if release {
        cmd.args([
            "--location",
            "--max-redirs",
            "2",
            "--proto",
            "=https",
            "--proto-redir",
            "=https",
        ]);
    }
    let mut child = cmd
        .args(["--silent", "--fail", "--max-time", "20", "--max-filesize"])
        .arg(limit.to_string())
        .args(["--write-out", "%{http_code}", url])
        .stdout(Stdio::piped())
        .spawn()?;
    let mut bytes = Vec::new();
    let read = child
        .stdout
        .take()
        .unwrap()
        .take(limit + 4)
        .read_to_end(&mut bytes);
    let status = child.wait()?;
    read?;
    if bytes == b"404" {
        return Err("File unavailable (HTTP 404).".into());
    }
    if !status.success() || bytes.len() > limit as usize + 3 || !bytes.ends_with(b"200") {
        return Err("Download failed. Check your connection and try again.".into());
    }
    bytes.truncate(bytes.len() - 3);
    Ok(bytes)
}

#[cfg(not(target_os = "macos"))]
fn request(url: &str, limit: u64, release: bool) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    use std::time::Duration;
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .proxy(None)
        .https_only(release)
        .max_redirects(if release { 2 } else { 0 })
        .timeout_global(Some(Duration::from_secs(20)))
        .build()
        .into();
    let mut response = match agent.get(url).call() {
        Err(ureq::Error::StatusCode(404)) => return Err("File unavailable (HTTP 404).".into()),
        result => result?,
    };
    if response.status() != 200 {
        return Err("Unexpected HTTP response".into());
    }
    Ok(response
        .body_mut()
        .with_config()
        .limit(limit)
        .read_to_vec()?)
}

#[cfg(test)]
pub fn serve(status: &str, body: &[u8]) -> String {
    use std::{
        io::{Read, Write},
        net::TcpListener,
    };
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let mut reply = format!(
        "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    )
    .into_bytes();
    reply.extend_from_slice(body);
    std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut request = [0; 1024];
        let _ = stream.read(&mut request).unwrap();
        let _ = stream.write_all(&reply);
    });
    url
}

#[test]
fn catalog_transport() {
    let url = serve("200 OK", b"test");
    assert!(request(&url, 4, true).is_err());
    assert_eq!(bounded(&url, 4).unwrap(), b"test");
    assert_eq!(
        bounded(&serve("404 Not Found", b"missing"), 16)
            .unwrap_err()
            .to_string(),
        "File unavailable (HTTP 404)."
    );
    assert!(bounded(&serve("200 OK", b"oversize"), 4).is_err());
    assert!(
        bounded(
            &serve("302 Found\r\nLocation: https://127.0.0.1:1/", b""),
            4
        )
        .is_err()
    );
}
