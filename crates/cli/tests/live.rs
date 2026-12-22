use std::{
    io::{Read, Write},
    net::TcpListener,
    process::Command,
    thread,
};

#[test]
fn check_fragmented_icy_without_output() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!(
        "http://{}/radio?private=secret",
        listener.local_addr().unwrap()
    );
    let (stop, wait) = std::sync::mpsc::channel();
    let server = thread::spawn(move || {
        let (mut client, _) = listener.accept().unwrap();
        let mut request = Vec::new();
        while !request.ends_with(b"\r\n\r\n") && request.len() < 8192 {
            let mut byte = [0];
            client.read_exact(&mut byte).unwrap();
            request.push(byte[0]);
        }
        let mut body = Vec::new();
        for chunk in include_bytes!("../../../scripts/fixtures/tone.mp3")
            .repeat(16)
            .chunks(137)
        {
            body.extend_from_slice(chunk);
            if chunk.len() == 137 {
                body.push(1);
                body.extend_from_slice(&[b'X'; 16]);
            }
        }
        client.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: audio/mpeg\r\nicy-metaint: 137\r\nConnection: close\r\n\r\n").unwrap();
        client.write_all(&body).unwrap();
        // A live station never sends EOF. The probe must finish while the socket stays open.
        wait.recv_timeout(std::time::Duration::from_secs(8))
            .unwrap();
    });
    let output = Command::new(env!("CARGO_BIN_EXE_yarixamp"))
        .args(["--check", "--stream", &url])
        .output()
        .unwrap();
    assert!(output.status.success(), "{:?}", output);
    assert!(String::from_utf8_lossy(&output.stdout).contains("8000 Hz"));
    assert!(!String::from_utf8_lossy(&output.stdout).contains("secret"));
    stop.send(()).unwrap();
    server.join().unwrap();
}

#[test]
fn remote_access_requires_explicit_stream_flag() {
    for args in [
        vec!["--check", "http://127.0.0.1:1/secret"],
        vec!["--stream", "file:///secret"],
        vec!["--stream", "https://name:secret@example.org/"],
    ] {
        let out = Command::new(env!("CARGO_BIN_EXE_yarixamp"))
            .args(args)
            .output()
            .unwrap();
        assert!(!out.status.success());
        assert!(!String::from_utf8_lossy(&out.stderr).contains("secret"));
    }
}
