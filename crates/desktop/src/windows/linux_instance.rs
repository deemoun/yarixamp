// Linux abstract sockets disappear with the owner, including after a crash.
use std::{
    error::Error,
    hash::{DefaultHasher, Hash, Hasher},
    io::{self, Read, Write},
    os::{
        linux::net::SocketAddrExt,
        unix::net::{SocketAddr, UnixListener, UnixStream},
    },
    path::{Path, PathBuf},
    time::Duration,
};

const LIMIT: usize = 256 * 1024;

fn check_peer(stream: &UnixStream) -> io::Result<()> {
    if rustix::net::sockopt::socket_peercred(stream)?.uid != rustix::process::geteuid() {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    let timeout = Some(Duration::from_secs(2));
    stream.set_read_timeout(timeout)?;
    stream.set_write_timeout(timeout)
}

fn receive(mut stream: &UnixStream) -> Option<Vec<PathBuf>> {
    check_peer(stream).ok()?;
    let mut bytes = Vec::new();
    Read::by_ref(&mut stream)
        .take(LIMIT as u64 + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() > LIMIT {
        return None;
    }
    let paths: Vec<PathBuf> = serde_json::from_slice(&bytes).ok()?;
    for path in &paths {
        let name = path.to_str()?;
        if !path.is_absolute()
            || name.contains('\0')
            || yarixamp_core::playback::local_path(name).is_err()
        {
            return None;
        }
    }
    Some(paths)
}

pub(crate) fn open(
    dir: &Path,
    files: &[PathBuf],
    send: impl Fn(Vec<PathBuf>) -> bool + Send + 'static,
) -> Result<Option<std::thread::JoinHandle<()>>, Box<dyn Error>> {
    std::fs::create_dir_all(dir)?;
    let mut hash = DefaultHasher::new();
    dir.canonicalize()?.hash(&mut hash);
    let uid = rustix::process::geteuid().as_raw();
    let addr = SocketAddr::from_abstract_name(format!("yarixamp-{uid}-{:x}", hash.finish()))?;
    let listener = match UnixListener::bind_addr(&addr) {
        Ok(listener) => listener,
        Err(e) if e.kind() == io::ErrorKind::AddrInUse => {
            let mut stream = UnixStream::connect_addr(&addr)?;
            check_peer(&stream)?;
            let mut paths = Vec::new();
            for file in files {
                let name = file.to_str().ok_or("Invalid file name")?;
                let local = yarixamp_core::playback::local_path(name)?;
                paths.push(std::path::absolute(local)?);
            }
            let bytes = serde_json::to_vec(&paths)?;
            if bytes.len() > LIMIT {
                return Err("Too many files to open at once".into());
            }
            stream.write_all(&bytes)?;
            stream.shutdown(std::net::Shutdown::Write)?;
            let mut ack = [0];
            stream.read_exact(&mut ack)?;
            if ack != [1] {
                return Err("The running player could not accept these files".into());
            }
            return Ok(None);
        }
        Err(e) => return Err(e.into()),
    };
    Ok(Some(
        std::thread::Builder::new()
            .name("file-manager".into())
            .spawn(move || {
                while let Ok((mut stream, _)) = listener.accept() {
                    if let Some(paths) = receive(&stream) {
                        let accepted = send(paths);
                        let _ = stream.write_all(&[u8::from(accepted)]);
                        if !accepted {
                            break;
                        }
                    }
                }
            })?,
    ))
}

#[test]
fn forwards_to_linux_profile_owner() {
    const PROFILE: &str = "YARIXAMP_TEST_FORWARD_DIR";
    let paths = [
        PathBuf::from("Музыка 1.flac"),
        PathBuf::from("/tmp/list.m3u"),
    ];
    let batches = [&paths[..], &paths[..1], &paths[1..], &[]];
    if let Some(dir) = std::env::var_os(PROFILE) {
        for batch in batches {
            assert!(
                open(Path::new(&dir), batch, |_| unreachable!())
                    .unwrap()
                    .is_none()
            );
        }
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let (tx, rx) = std::sync::mpsc::channel();
    let owner = open(dir.path(), &[], move |paths| tx.send(paths).is_ok())
        .unwrap()
        .unwrap();
    let child = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "windows::instance::forwards_to_linux_profile_owner",
        ])
        .env(PROFILE, dir.path())
        .status()
        .unwrap();
    assert!(child.success());
    for files in batches {
        assert_eq!(
            rx.recv_timeout(Duration::from_secs(2)).unwrap(),
            files
                .iter()
                .map(std::path::absolute)
                .collect::<io::Result<Vec<_>>>()
                .unwrap()
        );
    }
    assert!(
        open(
            dir.path(),
            &[PathBuf::from("https://example.invalid")],
            |_| false
        )
        .is_err()
    );
    for invalid in [
        "[\"relative\"]",
        "[\"https://example.invalid\"]",
        "[\"//server/share\"]",
        "[\"/a\\u0000b\"]",
    ] {
        let (mut a, b) = UnixStream::pair().unwrap();
        a.write_all(invalid.as_bytes()).unwrap();
        drop(a);
        assert!(receive(&b).is_none());
    }
    drop(rx);
    assert!(open(dir.path(), &[], |_| unreachable!()).is_err());
    owner.join().unwrap();
}
