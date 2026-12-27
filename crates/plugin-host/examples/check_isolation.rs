//! Run locally on each target. The staged child uses the same executable as the test driver.
#[cfg(any(target_os = "linux", windows))]
use serde_json::{Value, json};
#[cfg(any(target_os = "linux", windows))]
use std::{
    fs, io,
    net::{TcpListener, TcpStream},
    time::Duration,
};

#[cfg(any(target_os = "linux", windows))]
fn probe() -> io::Result<()> {
    let mut lines = io::stdin().lines();
    let mut next = || -> io::Result<Value> { Ok(serde_json::from_str(&lines.next().unwrap()?)?) };
    let hello = next()?;
    assert_eq!(hello["offline"], true);
    assert_eq!(hello["settings"]["delay"], 15);
    assert_eq!(hello["settings"]["token"], "");
    let test = next()?;
    if test["restricted"] == true {
        for cmd in ["get", "pause"] {
            println!("{}", json!({"cmd":cmd,"req":9}));
            assert_eq!(next()?["code"], "denied");
        }
        println!("{}", json!({"cmd":"status","text":"restricted"}));
        return Ok(());
    }
    let blocked = TcpStream::connect_timeout(
        &test["addr"].as_str().unwrap().parse().unwrap(),
        Duration::from_secs(2),
    )
    .is_err();
    let private = fs::read(test["file"].as_str().unwrap()).is_err();
    let clean = std::env::var_os("YARIXAMP_PROBE_PRIVATE").is_none();
    assert!(blocked && private && clean);
    println!("{}", json!({"cmd":"status","text":"isolated"}));
    println!("{}", json!({"cmd":"seek","seconds":-2,"req":17}));
    let error = next()?;
    assert_eq!(error["code"], "invalid");
    assert_eq!(error["req"], 17);
    println!("{}", json!({"cmd":"pause"}));
    if next()?["event"] == "stall" {
        use io::Write;
        print!("{{");
        io::stdout().flush()?;
        std::thread::sleep(Duration::from_secs(10));
    }
    Ok(())
}

#[cfg(any(target_os = "linux", windows))]
fn main() -> io::Result<()> {
    use std::sync::mpsc;
    if std::env::args_os()
        .next()
        .is_some_and(|a| std::path::Path::new(&a).file_stem() == Some("plugin".as_ref()))
    {
        return probe();
    }
    use yarixamp_plugin_host::{Installed, Permissions};
    let root = tempfile::tempdir()?;
    let managed = root.path().join("managed");
    if let Some(path) = std::env::var_os("YARIXAMP_TEST_SDK") {
        let dir = std::path::Path::new(&path);
        for name in ["gen_myplugin", "gen_transport"] {
            let (tx, rx) = mpsc::channel();
            let bundle = dir.join(format!("{name}.yarixplugin"));
            let item = Installed::install(&managed, &bundle, &[])?;
            let read = name == "gen_myplugin";
            let host = item.start(
                Permissions {
                    read,
                    control: !read,
                },
                move |event| {
                    let _ = tx.send(event);
                },
            )?;
            assert_eq!(host.can_read(), read);
            let next = || {
                rx.recv_timeout(Duration::from_secs(10))
                    .expect("SDK response timeout")
            };
            if name == "gen_myplugin" {
                assert_eq!(next()?["text"], "Now playing — ready");
                host.post(json!({"event":"track","title":"Кино"}))?;
                assert_eq!(next()?["text"], "Now playing: Кино");
            } else {
                host.post(json!({"event":"button","key":"apply"}))?;
                assert_eq!(next()?, json!({"cmd":"volume","value":25}));
            }
            drop(host);
            item.remove()?;
            assert!(bundle.is_dir() && Installed::list(&managed)?.is_empty());
        }
        println!("Both installed SDK examples passed with separate grants in the offline host");
    }
    let bundle = root.path().join("Probe.yarixplugin");
    let arch = if cfg!(target_arch = "aarch64") {
        "arm64"
    } else {
        "x64"
    };
    let dir = bundle
        .join("bin")
        .join(format!("{}-{arch}", std::env::consts::OS));
    fs::create_dir_all(&dir)?;
    let tool = dir.join(if cfg!(windows) { "probe.exe" } else { "probe" });
    fs::copy(std::env::current_exe()?, &tool)?;
    let file = root.path().join("private.txt");
    fs::write(&file, "private")?;
    let manifest = bundle.join("manifest.json");
    let mut info = json!({"id":"org.example.probe","version":"1","formatVersion":1,"title":"Probe","kind":"general","tool":"probe","api":1,"network":true});
    info["settings"] = json!([
        {"key":"delay","title":"Delay","type":"number","min":0,"max":30,"default":3},
        {"key":"token","title":"Token","type":"secret","default":""}
    ]);
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let addr = listener.local_addr()?;
    assert!(TcpStream::connect(addr).is_ok());
    assert_eq!(fs::read_to_string(&file)?, "private");
    // The driver is still single threaded.
    unsafe { std::env::set_var("YARIXAMP_PROBE_PRIVATE", "private") };
    fs::write(&manifest, info.to_string())?;
    let (tx, rx) = mpsc::channel();
    let mut entry = Installed::install(&managed, &bundle, &[])?;
    assert!(Installed::install(&managed, &bundle, std::slice::from_ref(&entry)).is_err());
    assert!(entry.set("delay", json!(31)).is_err());
    assert!(entry.set("token", json!("s".repeat(65536))).is_err());
    entry.set("token", json!("temporary"))?;
    entry.set("delay", json!(15))?;
    assert_eq!(entry.settings()["token"], "temporary");
    let installed = Installed::list(&managed)?.pop().unwrap()?;
    assert_eq!(installed.settings()["token"], "");
    entry.clear_private();
    assert_eq!(entry.settings()["token"], "");
    let managed_manifest = fs::read_dir(&managed)?
        .next()
        .unwrap()?
        .path()
        .join("manifest.json");
    let original = fs::read(&managed_manifest)?;
    let mut changed = info.clone();
    changed["title"] = json!("Changed");
    fs::write(&managed_manifest, changed.to_string())?;
    assert!(installed.start(Default::default(), |_| {}).is_err());
    fs::write(&managed_manifest, original)?;
    let (restricted_tx, restricted_rx) = mpsc::channel();
    let restricted = installed.start(Default::default(), move |v| {
        let _ = restricted_tx.send(v);
    })?;
    for event in ["track", "state", "volume"] {
        restricted.post(json!({"event":event,"title":"private"}))?;
    }
    restricted.post(json!({"restricted":true}))?;
    assert_eq!(
        restricted_rx
            .recv_timeout(Duration::from_secs(15))
            .unwrap()?["text"],
        "restricted"
    );
    drop(restricted);
    let host = installed.start(
        yarixamp_plugin_host::Permissions {
            read: false,
            control: true,
        },
        move |v| {
            let _ = tx.send(v);
        },
    )?;
    host.post(json!({"addr":addr,"file":file}))?;
    let receive = || {
        rx.recv_timeout(Duration::from_secs(15))
            .expect("No plug-in reply")
    };
    let status = receive()?;
    assert_eq!(status, json!({"cmd":"status","text":"isolated"}));
    assert_eq!(receive()?["cmd"], "pause");
    host.post(json!({"event":"stall"}))?;
    assert!(
        receive()
            .unwrap_err()
            .to_string()
            .contains("Timed out reading")
    );
    drop(host);
    // A fresh session after a grant must not inherit playback control.
    let (tx, rx) = mpsc::channel();
    let restarted = installed.start(Default::default(), move |v| {
        let _ = tx.send(v);
    })?;
    restarted.post(json!({"restricted":true}))?;
    assert_eq!(
        rx.recv_timeout(Duration::from_secs(15)).unwrap()?["text"],
        "restricted"
    );
    drop(restarted);
    installed.remove()?;
    assert!(Installed::list(&managed)?.is_empty() && tool.is_file());
    info["tool"] = json!("../probe");
    fs::write(&manifest, info.to_string())?;
    assert!(yarixamp_plugin_host::Session::start(&bundle, |_| {}).is_err());
    println!(
        "Isolation passed: install, permissions, settings, removal, offline, private file, environment, command validation, teardown and invalid package"
    );
    Ok(())
}

#[cfg(not(any(target_os = "linux", windows)))]
fn main() {
    eprintln!("Run this probe on Linux or Windows.");
}
