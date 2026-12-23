use super::*;
use rodio::Source;
use std::{
    io::{Read, Write},
    net::{TcpListener, UdpSocket},
    sync::atomic::AtomicUsize,
    time::Instant,
};

struct Fixture {
    root: String,
    hits: Arc<AtomicUsize>,
    stop: Arc<AtomicBool>,
    worker: Option<thread::JoinHandle<()>>,
}
impl Drop for Fixture {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        let result = self.worker.take().unwrap().join();
        if !thread::panicking() {
            result.unwrap();
        }
    }
}
fn wave() -> Vec<u8> {
    let n = 44100u32 * 12 * 2;
    let mut data = b"RIFF".to_vec();
    data.extend((n + 36).to_le_bytes());
    data.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0\x44\xac\0\0\x88\x58\x01\0\x02\0\x10\0data");
    data.extend(n.to_le_bytes());
    for i in 0..n / 2 {
        data.extend(if i < 44100 * 6 { 1024i16 } else { 2048i16 }.to_le_bytes())
    }
    data
}
fn fixture() -> Fixture {
    let socket = TcpListener::bind("127.0.0.1:0").unwrap();
    socket.set_nonblocking(true).unwrap();
    let root = format!("http://{}", socket.local_addr().unwrap());
    let hits = Arc::new(AtomicUsize::new(0));
    let stop = Arc::new(AtomicBool::new(false));
    let done = stop.clone();
    let count = hits.clone();
    let worker = thread::spawn(move || {
        let wav = wave();
        while !done.load(Ordering::Acquire) {
            let Ok((mut stream, _)) = socket.accept() else {
                thread::sleep(Duration::from_millis(3));
                continue;
            };
            stream.set_nonblocking(false).unwrap();
            count.fetch_add(1, Ordering::Relaxed);
            stream
                .set_read_timeout(Some(Duration::from_secs(2)))
                .unwrap();
            let mut data = Vec::new();
            loop {
                let mut buf = [0; 4096];
                let n = stream.read(&mut buf).unwrap();
                if n == 0 {
                    break;
                }
                data.extend(&buf[..n]);
                if let Some(end) = data.windows(4).position(|w| w == b"\r\n\r\n") {
                    let header = String::from_utf8_lossy(&data[..end]).to_lowercase();
                    let length = header
                        .lines()
                        .find_map(|l| l.strip_prefix("content-length: "))
                        .and_then(|s| s.parse::<usize>().ok())
                        .unwrap_or_default();
                    if data.len() >= end + 4 + length {
                        break;
                    }
                }
            }
            let req = String::from_utf8(data).unwrap();
            assert!(!req.contains("sesame"));
            let path = req
                .split_whitespace()
                .nth(1)
                .unwrap()
                .split('?')
                .next()
                .unwrap();
            let mut status = "200 OK".to_owned();
            let mut extra = String::new();
            let body=match path{
                "/rest/getArtists.view"=>r#"{"subsonic-response":{"status":"ok","artists":{"index":[{"artist":[{"id":"a","name":"Музыка"}]}]}}}"#.into(),
                "/rest/getArtist.view"=>r#"{"subsonic-response":{"status":"ok","artist":{"album":[{"id":"b","name":"Album"}]}}}"#.into(),
                "/rest/getAlbum.view"=>r#"{"subsonic-response":{"status":"ok","album":{"song":[{"id":"1","title":"Song","duration":12,"coverArt":"cover"}]}}}"#.into(),
                "/rest/getPlaylists.view"=>r#"{"subsonic-response":{"status":"ok","playlists":{"playlist":[{"id":"3","name":"Favorites"}]}}}"#.into(),
                "/rest/getPlaylist.view"=>r#"{"subsonic-response":{"status":"ok","playlist":{"entry":[{"id":"1","title":"Song"}]}}}"#.into(),
                "/rest/search3.view"=>r#"{"subsonic-response":{"status":"ok","searchResult3":{"song":[{"id":"1","title":"Song"}]}}}"#.into(),
                "/rest/getCoverArt.view"=>b"test cover".to_vec(),
                "/rest/stream.view"=>{
                    let header=req.to_ascii_lowercase();
                    let range=header.lines().find_map(|v|v.strip_prefix("range: bytes=")).unwrap();
                    let (a,b)=range.split_once('-').unwrap();
                    let start=a.parse::<usize>().unwrap();
                    let last=b.parse::<usize>().unwrap().min(wav.len()-1);
                    status="206 Partial Content".into();
                    extra=format!("Content-Range: bytes {start}-{last}/{}\r\n",wav.len());
                    wav[start..=last].to_vec()
                }
                "/desc"=>b"<root><device><friendlyName>NAS</friendlyName><service><serviceType>urn:schemas-upnp-org:service:ContentDirectory:1</serviceType><controlURL>/browse</controlURL></service></device></root>".to_vec(),
                "/browse"=>{
                    let xml=if req.contains("<StartingIndex>0<"){r#"<container id="a&amp;b"><title>Music</title></container>"#}else{r#"<item><title>Song</title><res protocolInfo="audio:unused:audio/wav:*" duration="0:00:12.50">/file</res></item><item><res protocolInfo="http-get:*:audio/wav:*">http://127.0.0.2/wrong</res></item>"#};
                    format!("<BrowseResponse><Result><![CDATA[<DIDL-Lite>{xml}</DIDL-Lite>]]></Result><NumberReturned>1</NumberReturned><TotalMatches>2</TotalMatches></BrowseResponse>").into_bytes()
                }
                "/file"=>wav.clone(),
                "/redirect"=>{status="302 Found".into();extra="Location: /file\r\n".into();vec![]}
                _=>panic!("Unexpected path")
            };
            let _ = write!(
                stream,
                "HTTP/1.1 {status}\r\n{extra}Content-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = stream.write_all(&body);
        }
    });
    Fixture {
        root,
        hits,
        stop,
        worker: Some(worker),
    }
}
fn open(row: &Entry, c: &Arc<Connection>) -> Vec<Entry> {
    let Target::Open(page) = &row.target else {
        panic!()
    };
    page.load(c).unwrap()
}
fn play(row: &Entry) -> stream::Stream {
    let Target::Track(row) = &row.target else {
        panic!()
    };
    assert!(row.location().is_err());
    assert!(
        !serde_json::to_string(row.as_ref())
            .unwrap()
            .contains("127.0.0.1")
    );
    let mut pending = stream::Pending::start(row.remote.clone().unwrap(), row.duration);
    let start = Instant::now();
    loop {
        if let Some(stream) = pending.poll().unwrap() {
            return stream;
        }
        assert!(start.elapsed() < Duration::from_secs(5));
        thread::sleep(Duration::from_millis(5));
    }
}
#[test]
fn subsonic_catalog_and_ranges() {
    assert_eq!(
        subsonic::token("sesame", "c19b2d"),
        "26719a1196d2a940705a59634eb18eab"
    );
    let f = fixture();
    let account = subsonic::Account::new(
        &format!("{}/app/", f.root),
        "tester".into(),
        "sesame".into(),
    )
    .unwrap();
    let c = Connection::new(Some(account));
    assert_ne!(c.url("ping", &[]).unwrap(), c.url("ping", &[]).unwrap());
    assert_eq!(f.hits.load(Ordering::Relaxed), 0);
    let artists = Page::Artists.load(&c).unwrap();
    assert!(artists[0].label.contains("Музыка"));
    let albums = open(&artists[0], &c);
    let songs = open(&albums[0], &c);
    let Target::Track(row) = &songs[0].target else {
        panic!()
    };
    assert_eq!(row.remote.as_ref().unwrap().cover().unwrap(), b"test cover");
    assert_eq!(open(&Page::Lists.load(&c).unwrap()[0], &c)[0].label, "Song");
    assert_eq!(
        Page::Search("song".into()).load(&c).unwrap()[0].label,
        "Song"
    );
    let mut s = play(&songs[0]);
    assert_eq!(s.total_duration(), Some(Duration::from_secs(12)));
    assert_eq!(s.next(), Some(1024. / 32768.));
    s.try_seek(Duration::from_secs(10)).unwrap();
    let end = Instant::now() + Duration::from_secs(3);
    while s.next() != Some(2048. / 32768.) {
        assert!(Instant::now() < end);
        thread::sleep(Duration::from_millis(2))
    }
    c.close();
    assert!(row.remote.as_ref().unwrap().audio().is_err());
    assert!(c.url("stream", &[]).is_err());
}
#[test]
fn discovery_and_browse() {
    let f = fixture();
    let url = f.root.clone();
    let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
    let dest = socket.local_addr().unwrap();
    socket
        .set_read_timeout(Some(Duration::from_secs(2)))
        .unwrap();
    let server = thread::spawn(move || {
        let mut buf = [0; 1024];
        let (n, addr) = socket.recv_from(&mut buf).unwrap();
        assert!(buf[..n].starts_with(b"M-SEARCH "));
        for location in [
            "http://127.0.0.2/bad",
            &format!("{url}/desc"),
            &format!("{url}/desc"),
        ] {
            socket
                .send_to(
                    format!("HTTP/1.1 200 OK\r\nLocation: {location}\r\n\r\n").as_bytes(),
                    addr,
                )
                .unwrap();
        }
    });
    let c = Connection::new(None);
    let rows = upnp::search(&c, &dest.to_string(), Duration::from_millis(350)).unwrap();
    server.join().unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(f.hits.load(Ordering::Relaxed), 0);
    let servers = open(&rows[0], &c);
    assert!(servers[0].label.contains("NAS"));
    let items = open(&servers[0], &c);
    assert_eq!(items.len(), 2);
    assert!(items[0].label.contains("Music"));
    assert_eq!(play(&items[1]).next(), Some(1024. / 32768.));
    let n = f.hits.load(Ordering::Relaxed);
    assert!(
        c.get(&Url::parse(&format!("{}/redirect", f.root)).unwrap())
            .is_err()
    );
    assert_eq!(f.hits.load(Ordering::Relaxed), n + 1);
}

#[test]
fn reject_unsafe_accounts_before_connecting() {
    for address in [
        "file:///music",
        "https://user:secret@localhost",
        "http://localhost/?password=secret",
        "https://localhost/#secret",
    ] {
        assert!(subsonic::Account::new(address, "user".into(), "password".into()).is_err());
    }
}

pub(crate) fn playback_fixture() -> (impl Drop, Arc<list::Row>) {
    let f = fixture();
    let account = subsonic::Account::new(&f.root, "tester".into(), "sesame".into()).unwrap();
    let c = Connection::new(Some(account));
    let entry = Page::Album("b".into()).load(&c).unwrap().remove(0);
    let Target::Track(row) = entry.target else {
        panic!()
    };
    assert!(!row.local());
    (f, row)
}

#[test]
fn plugin_art_is_session_only() {
    let server = fixture();
    let connection = Connection::new(None);
    let url = format!(
        "{}/rest/getCoverArt.view?token=temporary",
        server.root.trim_end_matches('/')
    );
    let media = Media {
        connection: connection.clone(),
        resource: Resource::Plugin(uuid::Uuid::new_v4(), "plugin://test/1".into()),
        album: String::new(),
        artwork: Mutex::new(art_url(&json!({"art":url}))),
    };
    assert_eq!(media.cover().unwrap(), b"test cover");
    connection.close();
    assert!(media.cover().is_err());
    for bad in [
        "file:///tmp/test",
        "https://user:secret@example.org/cover",
        "http://localhost/cover#fragment",
    ] {
        assert!(art_url(&json!({"art":bad})).is_none())
    }
}

#[test]
fn plugin_enqueue_is_lazy_and_session_bound() {
    let server = fixture();
    let token = uuid::Uuid::new_v4();
    let mut b = Browser::default();
    let url = Url::parse(&format!("{}/song?token=private", server.root)).unwrap();
    let row = b.plugin_row(token, url.clone(), &json!({})).unwrap();
    assert!(
        !serde_json::to_string(row.as_ref())
            .unwrap()
            .contains("private")
    );
    assert!(b.plugin_row(uuid::Uuid::new_v4(), url, &json!({})).is_err());
    assert!(
        b.plugin_row(
            token,
            Url::parse("http://user:pass@localhost/").unwrap(),
            &json!({})
        )
        .is_err()
    );
    let item = "plugin://example/one";
    let entry = b
        .plugin_row(
            token,
            Url::parse(item).unwrap(),
            &json!({"url":item,"duration":33}),
        )
        .unwrap();
    let resource = entry.remote.as_ref().unwrap();
    assert_eq!(resource.owned_url(token), Some(item));
    assert_eq!(resource.owned_url(uuid::Uuid::new_v4()), None);
    assert_eq!(entry.duration, 33.);
    assert_eq!(entry.track.title, "one");
    assert_eq!(server.hits.load(Ordering::Relaxed), 0);
    b.disconnect();
    assert!(row.remote.as_ref().unwrap().audio().is_err());
}
