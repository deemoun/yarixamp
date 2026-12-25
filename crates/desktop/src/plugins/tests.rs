use super::*;
use std::{
    os::unix::fs::{PermissionsExt, symlink},
    sync::mpsc,
    time::Duration,
};

fn fixture(root: &Path) -> Result<PathBuf> {
    let bundle = root.join("Test.macampplugin");
    fs::create_dir_all(bundle.join("Contents/MacOS"))?;
    fs::write(
        bundle.join("Contents/Info.plist"),
        r#"<plist version="1.0"><dict>
    <key>MacAmpPluginKind</key><string>general</string>
    <key>MacAmpPluginTool</key><string>test</string>
    <key>MacAmpPluginAPI</key><integer>1</integer>
    <key>MacAmpPluginSettings</key><array>
    <dict><key>key</key><string>flag</string><key>type</key><string>checkbox</string><key>title</key><string>Flag</string><key>default</key><false/></dict>
    <dict><key>key</key><string>secret</string><key>type</key><string>secret</string><key>title</key><string>Secret</string><key>default</key><string></string></dict>
    </array></dict></plist>"#,
    )?;
    let tool = bundle.join("Contents/MacOS/test");
    fs::write(&tool, "fixture")?;
    fs::set_permissions(tool, fs::Permissions::from_mode(0o700))?;
    Ok(bundle)
}

#[test]
fn legacy_converter_is_rejected() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let bundle = fixture(tmp.path())?;
    fs::write(
        bundle.join("Contents/Info.plist"),
        r#"<plist version="1.0"><dict>
        <key>CFBundleIdentifier</key><string>com.yarixamp.plugin.ffmpeg</string>
        <key>MacAmpPluginKind</key><string>converter</string>
        <key>MacAmpPluginVideoExtensions</key><array><string>mkv</string></array>
        </dict></plist>"#,
    )?;
    let error = package::read(&bundle)
        .err()
        .ok_or("Legacy converter accepted")?;
    assert!(error.to_string().contains("open-codec"));
    Ok(())
}

#[test]
fn profile_lifecycle() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let bundle = fixture(tmp.path())?;
    let open = || Manager::open(tmp.path(), &State::default());
    let mut m = open()?;
    m.install(&bundle, |_| false)?;
    assert!(m.entries.is_empty());
    m.install(&bundle, |_| true)?;
    assert!(!m.registry.packages[0].enabled);
    m.setting(0, "flag", json!(true), None)?;
    m.setting(0, "flag", json!(1), Some(&json!({"cmd":"setting"})))?;
    m.setting(0, "secret", json!("private"), None)?;
    assert!(!fs::read_to_string(m.root.join("plugins.json"))?.contains("private"));
    let mut m = open()?;
    assert_eq!(
        m.entries[0].settings(&m.registry.packages[0]),
        json!({"flag":true,"secret":""})
    );
    let old = m.entries[0].path.clone();
    m.install(&bundle, |_| true)?;
    assert!(!old.exists() && m.registry.packages[0].values.is_empty());
    symlink(tmp.path(), bundle.join("bad"))?;
    assert!(m.install(&bundle, |_| true).is_err());
    assert!(m.entries[0].path.exists());
    m.remove(0)?;
    assert!(open()?.entries.is_empty() && bundle.is_dir());
    Ok(())
}

#[test]
#[ignore = "Requires the signed app, clang and loopback"]
fn signed_host() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let bundle = fixture(tmp.path())?;
    let helpers = crate::offline::test_app().join("Contents/Helpers");
    let offline = helpers.join("PluginHost");
    let network = helpers.join("NetworkPluginHost");
    assert!(
        std::process::Command::new("xcrun")
            .args(["clang", "../../scripts/fixtures/plugin_probe.c", "-o"])
            .arg(bundle.join("Contents/MacOS/test"))
            .status()?
            .success()
    );
    let listener = std::net::TcpListener::bind("127.0.0.1:0")?;
    let port = listener.local_addr()?.port();
    let probe = |helper: &Path, online, command| -> Result<Event> {
        let (tx, rx) = mpsc::channel();
        let mut host = Host::start(
            bundle.clone(),
            "test".into(),
            online,
            helper.into(),
            move |_, v| {
                let _ = tx.send(v);
            },
        );
        host.post(json!(command));
        Ok(rx.recv_timeout(Duration::from_secs(8))?)
    };
    for (helper, online) in [(&offline, false), (&network, true)] {
        match probe(helper, online, port)? {
            Event::Command(v) => assert_eq!(v["connected"], online),
            Event::Failed(e) => panic!("{e}"),
        }
    }
    let (tx, rx) = mpsc::channel();
    let mut host = Host::start(
        bundle.clone(),
        "test".into(),
        false,
        offline.clone(),
        move |_, event| {
            let _ = tx.send(event);
        },
    );
    let token = host.token;
    let mut manager = Manager::open(tmp.path(), &State::default())?;
    manager.install(&bundle, |_| true)?;
    host.post(json!(2));
    manager.entries[0].host = Some(host);
    for _ in 0..2 {
        manager.event(
            token,
            rx.recv_timeout(Duration::from_secs(4))?,
            &State::default(),
        )?;
    }
    for code in ["invalid", "unsupported"] {
        let Event::Command(reply) = rx.recv_timeout(Duration::from_secs(4))? else {
            panic!("probe failed")
        };
        assert_eq!(reply["event"], "error");
        assert_eq!(reply["code"], code);
        if code == "unsupported" {
            assert_eq!(reply["req"], 17)
        }
    }
    assert!(matches!(
        manager.event(
            token,
            rx.recv_timeout(Duration::from_secs(4))?,
            &State::default()
        )?,
        Some(Command::RemotePlay)
    ));
    for (helper, online, n) in [
        (&network, false, port),
        (&offline, true, port),
        (&offline, false, 0),
        (&offline, false, 1),
    ] {
        let Event::Failed(message) = probe(helper, online, n)? else {
            panic!("Host did not fail closed")
        };
        if n == 1 {
            assert!(message.contains("Timed out"))
        }
    }
    Ok(())
}

#[test]
#[ignore = "Requires the signed helper and bundled Sleep Timer fixture"]
fn sleep_timer() -> Result<()> {
    let helper = crate::offline::test_app().join("Contents/Helpers/PluginHost");
    let bundle = PathBuf::from(std::env::var("YARIXAMP_TEST_SLEEP")?);
    let p = package::read(&bundle)?;
    assert!(p.reason.is_empty());
    let (tx, rx) = mpsc::channel();
    let mut host = Host::start(
        bundle,
        p.general.unwrap().tool,
        false,
        helper,
        move |_, v| {
            let _ = tx.send(v);
        },
    );
    host.post(json!({"event":"hello","api":1,"version":"1.0.0","supports":[],"offline":true,"settings":{"timer":"Off","action":"Pause"}}));
    host.post(
        json!({"event":"settings","settings":{"timer":"At end of current track","action":"Pause"}}),
    );
    loop {
        match rx.recv_timeout(Duration::from_secs(5))? {
            Event::Command(v) if v["cmd"] == "stop_after_current" && v["on"] == true => break,
            Event::Failed(e) => panic!("{e}"),
            _ => {}
        }
    }
    Ok(())
}

#[test]
fn failure_budget_and_stale_events() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let bundle = fixture(tmp.path())?;
    let s = State::default();
    let mut m = Manager::open(tmp.path(), &s)?;
    m.install(&bundle, |_| true)?;
    let toggle = format!("plugins-toggle:{}", m.registry.packages[0].folder);
    m.action(&toggle, 0, &s)?;
    let token = m.entries[0].host.as_ref().unwrap().token;
    m.event(
        token,
        Event::Command(json!({"cmd":"stop_after_current","on":true})),
        &s,
    )?;
    assert!(m.stop_after());
    m.event(token, Event::Failed("exit".into()), &s)?;
    let new = m.entries[0].host.as_ref().unwrap().token;
    assert_ne!(new, token);
    assert!(!m.stop_after());
    assert!(
        m.event(token, Event::Command(json!({"cmd":"play"})), &s)?
            .is_none()
    );
    m.event(new, Event::Failed("exit".into()), &s)?;
    assert!(m.entries[0].host.is_none());
    assert!(!Manager::open(tmp.path(), &s)?.registry.packages[0].enabled);
    Ok(())
}

#[test]
#[ignore = "Requires the real FFmpeg bundle and exclusive converter access"]
fn managed_converter() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let state = State::default();
    let source = PathBuf::from(std::env::var("YARIXAMP_FFMPEG_PLUGIN")?);
    let mut m = Manager::open(tmp.path(), &state)?;
    let current = || offline::plugin_path(&offline::helper());
    assert_eq!(current().as_ref(), Some(&source));
    m.install(&source, |_| true)?;
    assert!(current().is_none());
    let toggle = format!("plugins-toggle:{}", m.registry.packages[0].folder);
    m.action(&toggle, 0, &state)?;
    assert_eq!(current().as_ref(), Some(&m.entries[0].path));
    assert!(m.entries[0].host.is_none());
    m.action(&toggle, 0, &state)?;
    assert!(current().is_none());
    m.remove(0)?;
    assert_eq!(current(), Some(source));
    Ok(())
}

#[test]
#[ignore = "Signed helpers and installed module and FFmpeg fixtures"]
fn external_decode() -> Result<()> {
    use std::sync::atomic::AtomicBool;
    let helper = crate::offline::test_app().join("Contents/Helpers/PluginHost");
    let plugins = PathBuf::from(std::env::var("YARIXAMP_FFMPEG_PLUGIN")?);
    let tmp = tempfile::tempdir()?;
    let s = State::default();
    let mut m = Manager::open(tmp.path(), &s)?;
    m.install(
        &plugins.with_file_name("YarixAmp Modules.macampplugin"),
        |_| true,
    )?;
    m.action(
        &format!("plugins-toggle:{}", m.registry.packages[0].folder),
        0,
        &s,
    )?;
    for ext in ["mod", "wv"] {
        let input = PathBuf::from(format!("../../scripts/fixtures/plugin-test.{ext}"));
        let d = decoder::lookup(&input).ok_or_else(|| format!("No decoder for {ext}"))?;
        if ext == "mod" {
            let entries = crate::list::load(vec![input.clone()])?;
            assert_eq!(entries[0].track.title, "MacAmp test");
            assert!((entries[0].duration - 1.92).abs() < 0.01);
        }
        let out = decoder::render(&d, &input, None, &helper, &AtomicBool::new(false))?;
        let rows = crate::list::load(vec![decoder::output_path(&out)])?;
        assert!(
            rows[0]
                .track
                .decode()?
                .take(65536)
                .any(|x| x.abs() > 0.00001),
            "{ext}"
        );
    }
    m.remove(0)?;
    assert!(decoder::lookup(Path::new("song.mod")).is_none());
    Ok(())
}

pub(super) fn enhancer() -> Result<(Host, mpsc::Receiver<Event>)> {
    let helper = crate::offline::test_app().join("Contents/Helpers/PluginHost");
    let bundle = PathBuf::from(std::env::var("YARIXAMP_FFMPEG_PLUGIN")?)
        .with_file_name("YarixAmp Enhancer.macampplugin");
    let p = package::read(&bundle)?;
    assert!(p.reason.is_empty(), "{}", p.reason);
    let g = p.general.as_ref().unwrap();
    let (tx, rx) = mpsc::channel();
    let mut host = Host::start(bundle, g.tool.clone(), false, helper, move |_, event| {
        let _ = tx.send(event);
    });
    host.api.configure(&p, &g.requires);
    host.post(json!({"event":"hello","api":1,"offline":true,"supports":supported("dsp"),"settings":{"surround":100,"power":true}}));
    Ok((host, rx))
}

#[test]
#[ignore = "Signed API 1 DSP helper and the Enhancer bundle"]
fn enhancer_audio() -> Result<()> {
    use std::sync::{Arc, atomic::Ordering};
    use yarixamp_core::playback::external::External;
    let (mut host, rx) = enhancer()?;
    let audio = Arc::new(External::new(44100, 2));
    let state = State {
        status: yarixamp_core::player::Status::Playing,
        external: Some(audio.clone()),
        ..Default::default()
    };
    publish(&mut host, None, &state);
    let Event::Command(v) = rx.recv_timeout(Duration::from_secs(4))? else {
        panic!("Enhancer exited")
    };
    assert_eq!(v["cmd"], "audio_subscribe");
    host.receive("audio_subscribe", &v, &state)?;
    let ring = audio.attach().unwrap();
    for _ in 0..300 {
        if ring.enabled.load(Ordering::Acquire) {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(ring.enabled.load(Ordering::Acquire));
    ring.input[0].store(0.4f32.to_bits(), Ordering::Relaxed);
    ring.written.store(128, Ordering::Release);
    for _ in 0..500 {
        if ring.processed.load(Ordering::Acquire) >= 128 {
            break;
        }
        if let Ok(Event::Command(v)) = rx.try_recv() {
            panic!("DSP error: {v}")
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(ring.processed.load(Ordering::Acquire), 128);
    for (index, value) in [0.6, -0.2].into_iter().enumerate() {
        assert!((f32::from_bits(ring.output[index].load(Ordering::Relaxed)) - value).abs() < 0.0001)
    }
    host.receive("audio_unsubscribe", &v, &state)?;
    assert!(!ring.enabled.load(Ordering::Acquire));
    Ok(())
}

#[test]
#[ignore = "Requires Rust plug-in packages and the signed offline helper"]
fn signed_track_tools() -> Result<()> {
    let helper = crate::offline::test_app().join("Contents/Helpers/PluginHost");
    let base = PathBuf::from(std::env::var("YARIXAMP_FFMPEG_PLUGIN")?);
    let root = std::env::home_dir()
        .unwrap()
        .join("Library/Caches/YarixAmp/Plugins");
    fs::create_dir_all(&root)?;
    let tmp = tempfile::tempdir_in(root)?;
    let path = tmp.path().join("replaygain.mp3");
    fs::copy("../../scripts/fixtures/replaygain.mp3", &path)?;
    fs::copy(
        "../../scripts/fixtures/tone.lrc",
        path.with_extension("lrc"),
    )?;
    let rows = crate::list::load(vec![path.clone()])?;
    let s = State {
        current: rows[0].id,
        playing_row: Some((0, rows[0].clone())),
        playlist: rows.into(),
        status: yarixamp_core::player::Status::Playing,
        ..Default::default()
    };
    for (name, expected) in [
        ("ReplayGain", "gain"),
        ("Lyrics", "window_lines"),
        ("Notifications", "notify"),
    ] {
        let bundle = base.with_file_name(format!("YarixAmp {name}.macampplugin"));
        let p = package::read(&bundle)?;
        assert!(p.reason.is_empty(), "{}", p.reason);
        let g = p.general.as_ref().unwrap();
        let (tx, rx) = mpsc::channel();
        let mut host = Host::start(
            bundle,
            g.tool.clone(),
            false,
            helper.clone(),
            move |_, e| {
                let _ = tx.send(e);
            },
        );
        host.api.configure(&p, &g.requires);
        host.post(json!({"event":"hello","api":1,"offline":true,"version":"test","settings":{},"supports":supported("general")}));
        publish(&mut host, None, &s);
        if name == "ReplayGain" {
            host.post(json!({"event":"prepare","url":path}));
        }
        if name == "Lyrics" {
            host.post(json!({"event":"window_shown","window":"lyrics"}));
        }
        let mut found = false;
        for _ in 0..10 {
            let Event::Command(v) = rx.recv_timeout(Duration::from_secs(5))? else {
                panic!("{name} exited")
            };
            if v["cmd"] != expected {
                continue;
            }
            match expected {
                "gain" => {
                    assert_eq!(v["db"], -7.25);
                    assert_eq!(v["url"], json!(path));
                }
                "window_lines" => {
                    assert_eq!(v["lines"][1], "Sidecar second line");
                    host.post(json!({"event":"window_click","window":"lyrics","line":1}));
                    loop {
                        let Event::Command(answer) = rx.recv_timeout(Duration::from_secs(3))?
                        else {
                            panic!("Lyrics exited")
                        };
                        if answer["cmd"] == "seek" {
                            assert_eq!(answer["seconds"], 1.);
                            break;
                        }
                    }
                }
                _ => assert!(!v["title"].as_str().unwrap().is_empty()),
            }
            found = true;
            break;
        }
        assert!(found, "{name}");
    }
    Ok(())
}

#[test]
fn preset_pack_lifecycle() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let bundle = tmp.path().join("Charts.macampplugin");
    let dir = bundle.join("Contents/Resources/Nested");
    fs::create_dir_all(&dir)?;
    fs::write(
        bundle.join("Contents/Info.plist"),
        "<plist version=\"1.0\"><dict><key>MacAmpPluginKind</key><string>milkdrop-presets</string></dict></plist>",
    )?;
    let mut m = Manager::open(tmp.path(), &State::default())?;
    fs::write(dir.join("test.milk"), "invalid")?;
    assert!(m.install(&bundle, |_| true).is_err());
    fs::write(dir.join("test.milk"), "[preset00]")?;
    m.install(&bundle, |_| true)?;
    let mut paths = vec![];
    presets(tmp.path(), "milk", &mut paths)?;
    assert!(paths.is_empty());
    m.action(
        &format!("plugins-toggle:{}", m.registry.packages[0].folder),
        0,
        &State::default(),
    )?;
    presets(tmp.path(), "milk", &mut paths)?;
    assert_eq!(paths.len(), 1);
    m.remove(0)?;
    assert!(!paths[0].exists() && dir.join("test.milk").exists());
    Ok(())
}

#[test]
#[ignore = "Requires locally built skinned plug-ins"]
fn package_skins() -> Result<()> {
    for name in [
        "Enhancer",
        "Sleep Timer",
        "Listening Stats",
        "Radio Recorder",
        "Signal Processing Studio",
    ] {
        let path =
            PathBuf::from("../../build/plugins").join(format!("YarixAmp {name}.macampplugin"));
        let p = package::read(&path)?;
        let s = skin::load(&path, p.general.as_ref().unwrap(), &json!({}))?.unwrap();
        assert_eq!(s["playerTitle"], true, "{name}");
        assert!(s["controls"].as_array().unwrap().len() > 1);
    }
    Ok(())
}

#[test]
#[ignore = "Writes and deletes a synthetic Keychain item for a disposable installation"]
fn keychain_lifecycle() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let path = fixture(tmp.path())?;
    let mut m = Manager::open(tmp.path(), &State::default())?;
    m.install(&path, |_| true)?;
    let field = "secret";
    let account = secrets::key(&m.root, &m.registry.packages[0], field)?;
    let password = Uuid::new_v4().to_string();
    let outcome = (|| -> Result<()> {
        m.remember(0, field, &password, true)?;
        assert!(!fs::read_to_string(m.root.join("plugins.json"))?.contains(&password));
        let mut restored = Manager::open(tmp.path(), &State::default())?;
        let r = &restored.registry.packages[0];
        restored.entries[0].restore_secrets(r)?;
        assert_eq!(restored.entries[0].settings(r)[field], password);
        restored.remember(0, field, "changed", true)?;
        assert_eq!(
            secrets::access(account.clone(), None)?.as_deref(),
            Some("changed")
        );
        restored.install(&path, |_| true)?;
        assert!(secrets::access(account.clone(), None)?.is_none());
        Ok(())
    })();
    if outcome.is_err() {
        secrets::access(account, Some(""))?;
    }
    outcome
}

#[test]
#[ignore = "Requires the signed network helper and Rust Remote package"]
fn remote_pages_and_control() -> Result<()> {
    use std::{
        io::{BufRead, BufReader, Write},
        net::{TcpListener, TcpStream},
        sync::Arc,
    };
    let helper = crate::offline::test_app().join("Contents/Helpers/NetworkPluginHost");
    let bundle = std::path::absolute("../../build/plugins/YarixAmp Remote.macampplugin")?;
    let p = package::read(&bundle)?;
    let g = p.general.as_ref().unwrap();
    let port = TcpListener::bind("127.0.0.1:0")?.local_addr()?.port();
    let code = Uuid::new_v4().to_string();
    let (tx, rx) = mpsc::channel();
    let mut h = Host::start(bundle, g.tool.clone(), true, helper, move |_, e| {
        let _ = tx.send(e);
    });
    h.api.configure(&p, &g.requires);
    let row = crate::list::Row::new(yarixamp_core::playback::Track {
        path: "/private/hidden.mp3".into(),
        title: "Test 🎵".into(),
        artist: "Artist".into(),
        start: 0.,
        end: None,
    });
    let s = State {
        playlist: Arc::new(
            (0..10000)
                .map(|_| {
                    let mut item = row.clone();
                    item.id = crate::list::next_id();
                    Arc::new(item)
                })
                .collect(),
        ),
        ..Default::default()
    };
    h.post(json!({"event":"hello","offline":false,"settings":{"code":code,"port":port}}));
    publish(&mut h, None, &s);
    let receive = || -> Result<Value> {
        match rx.recv_timeout(Duration::from_secs(6))? {
            Event::Failed(e) => Err(e.into()),
            Event::Command(v) => Ok(v),
        }
    };
    assert_eq!(receive()?["key"], "link");
    let request = |text: &str| -> Result<BufReader<TcpStream>> {
        let mut sock = TcpStream::connect(("127.0.0.1", port))?;
        sock.set_read_timeout(Some(Duration::from_secs(6)))?;
        sock.write_all(text.as_bytes())?;
        Ok(BufReader::new(sock))
    };
    let mut denied = request("GET / HTTP/1.1\r\nHost: localhost\r\n\r\n")?;
    let mut status = String::new();
    denied.read_line(&mut status)?;
    assert!(status.starts_with("HTTP/1.1 403"));
    let events = request(&format!(
        "GET /events HTTP/1.1\r\nHost: localhost\r\nCookie: yarixamp_remote={code}\r\n\r\n"
    ))?;
    let mut seen = false;
    for line in events.lines().take(40) {
        let line = line?;
        assert!(!line.contains("/private"));
        if let Some(data) = line.strip_prefix("data: ") {
            let event: Value = serde_json::from_str(data)?;
            if event["event"] == "playlist" {
                assert_eq!(event["tracks"][9999]["index"], 10000);
                seen = true;
                break;
            }
        }
    }
    assert!(seen);
    let body = r#"{"cmd":"play","index":10000,"extra":true}"#;
    let mut reply = request(&format!(
        "POST /command HTTP/1.1\r\nHost: localhost\r\nCookie: yarixamp_remote={code}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    ))?;
    status.clear();
    reply.read_line(&mut status)?;
    assert!(status.starts_with("HTTP/1.1 204"));
    let mut command = receive()?;
    if command["cmd"] == "setting" {
        command = receive()?
    }
    assert_eq!(command, json!({"cmd":"play","index":10000}));
    Ok(())
}

#[test]
fn station_links_require_both_grants() {
    let mut s = State {
        station: Some(("https://example.invalid/live".into(), String::new())),
        ..Default::default()
    };
    assert_eq!(
        station_url(&s, true, true),
        Some("https://example.invalid/live")
    );
    assert_eq!(station_url(&s, false, true), None);
    assert_eq!(station_url(&s, true, false), None);
    for address in [
        "https://user@example.invalid/live",
        "https://example.invalid/?secret",
        "https://example.invalid/#key",
        "file:///tmp/test",
    ] {
        s.station = Some((address.into(), String::new()));
        assert_eq!(station_url(&s, true, true), None);
    }
}
