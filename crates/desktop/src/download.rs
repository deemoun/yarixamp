//! Bounded requests for user-initiated downloads from fixed endpoints.
pub fn download(url: &str) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    bounded(url, 128 * 1024)
}

#[cfg(target_os = "macos")]
pub fn bounded(url: &str, limit: u64) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    use std::{
        io::Read,
        process::{Command, Stdio},
    };
    // Use the system HTTPS client on macOS. Disable user curl configuration and never follow redirects.
    let mut child = Command::new("/usr/bin/curl")
        .args([
            "--disable",
            "--silent",
            "--fail",
            "--max-time",
            "20",
            "--max-filesize",
        ])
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
    if !status.success() || bytes.len() > limit as usize + 3 || !bytes.ends_with(b"200") {
        return Err("Download failed. Check your connection and try again.".into());
    }
    bytes.truncate(bytes.len() - 3);
    Ok(bytes)
}

#[cfg(not(target_os = "macos"))]
pub fn bounded(url: &str, limit: u64) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    use std::time::Duration;
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .proxy(None)
        .max_redirects(0)
        .timeout_global(Some(Duration::from_secs(20)))
        .build()
        .into();
    let mut response = agent.get(url).call()?;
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
