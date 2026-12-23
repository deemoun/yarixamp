use base64::{Engine, engine::general_purpose::STANDARD};
use ring::{
    digest::{SHA256, digest},
    rand::{SecureRandom, SystemRandom},
};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    io::{self, Read, Write},
    net::{IpAddr, Ipv4Addr, Shutdown, TcpListener, TcpStream},
    os::{fd::AsRawFd, unix::net::UnixStream},
    sync::{Arc, Mutex, mpsc},
    thread,
    time::{Duration, Instant},
};
use subtle::ConstantTimeEq;

const HTML: &str = include_str!("remote.html");
const COOKIE: &str = "yarixamp_remote";
const SECOND: Duration = Duration::from_secs(1);
type Frame = Arc<String>;
type Shared = Arc<Mutex<State>>;
#[derive(Default)]
struct State {
    snapshot: BTreeMap<String, Frame>,
    clients: Vec<(Arc<()>, mpsc::SyncSender<Frame>)>,
    connections: Vec<(Arc<()>, TcpStream)>,
    rate: Option<(Instant, usize)>,
    active: bool,
}
fn frame(event: &Value) -> Frame {
    Arc::new(format!("data: {event}\n\n"))
}
fn public_track(track: &mut Value) {
    if let Some(obj) = track.as_object_mut() {
        obj.retain(|k, _| {
            matches!(
                k.as_str(),
                "title"
                    | "artist"
                    | "duration"
                    | "index"
                    | "stream"
                    | "bitrate"
                    | "sampleRate"
                    | "channels"
            )
        })
    }
}
impl State {
    fn publish(&mut self, v: Value) {
        let key = v["event"].as_str().unwrap().to_owned();
        let data = frame(&v);
        self.clients
            .retain(|(_, tx)| tx.try_send(data.clone()).is_ok());
        if key != "seek" {
            self.snapshot.insert(key, data);
        }
    }
    fn allow(&mut self) -> bool {
        let (at, n) = self.rate.get_or_insert((Instant::now(), 0));
        if at.elapsed() >= SECOND {
            *at = Instant::now();
            *n = 0
        }
        *n += 1;
        self.active && *n <= 15
    }
}
fn command(v: &Value) -> Option<Value> {
    let cmd = v["cmd"].as_str()?;
    let mut out = json!({"cmd":cmd});
    match cmd {
        "play" if v.get("index").is_some() => {
            out["index"] = json!(
                v["index"]
                    .as_u64()
                    .filter(|n| (1..=10_000_000).contains(n))?
            )
        }
        "play" | "pause" | "stop" | "next" | "previous" => {}
        "seek" => {
            out["seconds"] = json!(
                v["seconds"]
                    .as_f64()
                    .filter(|n| (0.0..=10_000_000.).contains(n))?
            )
        }
        "balance" | "volume" => {
            let low = if cmd == "balance" { -100. } else { 0. };
            out["value"] = json!(
                v["value"]
                    .as_f64()
                    .filter(|n| (low..=100.).contains(n))?
                    .round() as i32
            );
        }
        "options" | "eq" => {
            for k in if cmd == "eq" {
                ["on", "auto"]
            } else {
                ["repeat", "shuffle"]
            } {
                if let Some(n) = v.get(k) {
                    out[k] = json!(n.as_bool()?)
                }
            }
            if cmd == "eq"
                && let Some(name) = v.get("preset")
            {
                let s = name.as_str()?;
                if !(1..=256).contains(&s.chars().count()) {
                    return None;
                }
                out["preset"] = json!(s)
            }
            if out.as_object()?.len() == 1 {
                return None;
            }
        }
        _ => return None,
    }
    Some(out)
}
fn tail(ip: Ipv4Addr) -> bool {
    ip.octets()[0] == 100 && ip.octets()[1] & 192 == 64
}
fn local(ip: IpAddr, tailscale: bool) -> bool {
    match ip.to_canonical() {
        IpAddr::V4(v) => {
            v.is_private() || v.is_link_local() || v.is_loopback() || (tailscale && tail(v))
        }
        IpAddr::V6(v) => v.is_loopback() || v.is_unicast_link_local() || v.is_unique_local(),
    }
}
fn addresses() -> [Option<Ipv4Addr>; 2] {
    let mut out = [None, None];
    unsafe {
        let mut head = std::ptr::null_mut();
        if libc::getifaddrs(&mut head) != 0 {
            return out;
        }
        let mut node = head;
        while !node.is_null() {
            let entry = &*node;
            node = entry.ifa_next;
            if entry.ifa_addr.is_null()
                || entry.ifa_flags & libc::IFF_UP as u32 == 0
                || (*entry.ifa_addr).sa_family as i32 != libc::AF_INET
            {
                continue;
            }
            let addr = &*entry.ifa_addr.cast::<libc::sockaddr_in>();
            let ip = Ipv4Addr::from(addr.sin_addr.s_addr.to_ne_bytes());
            if local(ip.into(), true) && !ip.is_loopback() {
                out[tail(ip) as usize].get_or_insert(ip);
            }
        }
        libc::freeifaddrs(head);
    }
    out
}
fn trusted(host: &str) -> bool {
    if !host
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b".-:[]".contains(&b))
    {
        return false;
    }
    let Ok(url) = url::Url::parse(&format!("http://{host}/")) else {
        return false;
    };
    match url.host() {
        Some(url::Host::Domain(name)) => {
            let name = name.trim_end_matches('.');
            name == "localhost" || name.ends_with(".local") || name.ends_with(".ts.net")
        }
        Some(_) => true,
        None => false,
    }
}
fn policy() -> String {
    let hash = |tag: &str| {
        let data = HTML
            .split_once(&format!("<{tag}>"))
            .unwrap()
            .1
            .split_once(&format!("</{tag}>"))
            .unwrap()
            .0;
        STANDARD.encode(digest(&SHA256, data.as_bytes()))
    };
    format!(
        "default-src 'none'; script-src 'sha256-{}'; style-src 'sha256-{}'; img-src data:; font-src data:; connect-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'",
        hash("script"),
        hash("style")
    )
}
struct Access {
    code: String,
    view: bool,
    tailscale: bool,
}
fn respond(socket: &mut TcpStream, status: u16) -> io::Result<()> {
    write!(
        socket,
        "HTTP/1.1 {status} Response\r\nCache-Control: no-store\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
    )
}
fn serve(mut socket: TcpStream, state: &Shared, access: &Access, id: &Arc<()>) -> io::Result<()> {
    socket.set_nonblocking(false)?;
    socket.set_read_timeout(Some(SECOND * 3))?;
    socket.set_write_timeout(Some(SECOND * 3))?;
    let mut data = [0u8; 12288];
    let mut used = 0;
    let start = Instant::now();
    let end = loop {
        if used >= 8192 {
            return respond(&mut socket, 431);
        }
        let count = socket.read(&mut data[used..])?;
        if count == 0 || start.elapsed() > SECOND * 4 {
            return Ok(());
        }
        used += count;
        if let Some(i) = data[..used].windows(4).position(|s| s == b"\r\n\r\n") {
            break i + 4;
        }
    };
    let (head, body) = data.split_at_mut(end);
    let mut slots = [httparse::EMPTY_HEADER; 48];
    let mut req = httparse::Request::new(&mut slots);
    if end > 8192 || !matches!(req.parse(head), Ok(httparse::Status::Complete(_))) {
        return respond(&mut socket, 400);
    }
    let mut headers = BTreeMap::new();
    for h in req.headers.iter() {
        let Ok(value) = std::str::from_utf8(h.value) else {
            return respond(&mut socket, 400);
        };
        if headers.insert(h.name.to_ascii_lowercase(), value).is_some() {
            return respond(&mut socket, 400);
        }
    }
    let header = |k: &str| headers.get(k).copied().unwrap_or_default();
    if headers.contains_key("transfer-encoding") {
        return respond(&mut socket, 400);
    }
    let host = header("host");
    if !trusted(host) {
        return respond(&mut socket, 403);
    }
    let path = req.path.unwrap_or_default();
    let (path, query) = path.split_once('?').unwrap_or((path, ""));
    let cookie = url::form_urlencoded::byte_serialize(access.code.as_bytes()).collect::<String>();
    let same = |s: &str| !cookie.is_empty() && bool::from(s.as_bytes().ct_eq(cookie.as_bytes()));
    let link = url::form_urlencoded::parse(query.as_bytes())
        .any(|(k, v)| k == "code" && bool::from(v.as_bytes().ct_eq(access.code.as_bytes())));
    if !access.code.is_empty()
        && !link
        && !header("cookie").split(';').any(|s| {
            s.trim()
                .split_once('=')
                .is_some_and(|(name, v)| name == COOKIE && same(v))
        })
    {
        return respond(&mut socket, 403);
    }
    match (req.method, path) {
        (Some(method @ ("GET" | "HEAD")), "/") => {
            let set = if link && !cookie.is_empty() {
                format!("Set-Cookie: {COOKIE}={cookie}; Path=/; HttpOnly; SameSite=Strict\r\n")
            } else {
                String::new()
            };
            write!(
                socket,
                "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nX-Frame-Options: DENY\r\nReferrer-Policy: no-referrer\r\nContent-Security-Policy: {}\r\n{set}Connection: close\r\n\r\n",
                HTML.len(),
                policy()
            )?;
            if method == "GET" {
                socket.write_all(HTML.as_bytes())?
            }
            Ok(())
        }
        (Some("HEAD"), "/events") => respond(&mut socket, 200),
        (Some("GET"), "/events") => {
            let (tx, rx) = mpsc::sync_channel(32);
            let initial = {
                let mut s = state.lock().unwrap();
                if !s.connections.iter().any(|(key, _)| Arc::ptr_eq(id, key)) {
                    return Ok(());
                }
                s.clients.push((id.clone(), tx));
                s.snapshot.values().cloned().collect::<Vec<_>>()
            };
            write!(
                socket,
                "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nCache-Control: no-store\r\nConnection: close\r\n\r\ndata: {}\n\n",
                json!({"event":"remote","access":if access.view{"view"}else{"control"}})
            )?;
            for data in initial {
                socket.write_all(data.as_bytes())?
            }
            loop {
                match rx.recv_timeout(SECOND * 2) {
                    Ok(data) => socket.write_all(data.as_bytes())?,
                    Err(mpsc::RecvTimeoutError::Timeout) => {
                        socket.write_all(b"data: {\"event\":\"ping\"}\n\n")?
                    }
                    Err(_) => return Ok(()),
                }
            }
        }
        (Some("POST"), "/command") => {
            if access.view
                || headers
                    .get("origin")
                    .is_some_and(|v| *v != format!("http://{host}"))
            {
                return respond(&mut socket, 403);
            }
            if !header("content-type")
                .split(';')
                .next()
                .unwrap_or_default()
                .trim()
                .eq_ignore_ascii_case("application/json")
            {
                return respond(&mut socket, 415);
            }
            let Ok(len) = header("content-length").parse::<usize>() else {
                return respond(&mut socket, 400);
            };
            if len > 4096 {
                return respond(&mut socket, 413);
            }
            if len > used - end {
                socket.read_exact(&mut body[used - end..len])?
            }
            let Some(cmd) = serde_json::from_slice(&body[..len])
                .ok()
                .as_ref()
                .and_then(command)
            else {
                return respond(&mut socket, 400);
            };
            let mut s = state.lock().unwrap();
            if !s.connections.iter().any(|(key, _)| Arc::ptr_eq(id, key)) || !s.allow() {
                return respond(&mut socket, 429);
            }
            println!("{cmd}");
            drop(s);
            respond(&mut socket, 204)
        }
        _ => respond(&mut socket, 404),
    }
}

struct Listener(UnixStream, Option<thread::JoinHandle<()>>);
impl Drop for Listener {
    fn drop(&mut self) {
        let _ = self.0.shutdown(Shutdown::Both);
        let _ = self.1.take().unwrap().join();
    }
}
fn listen(port: u16, access: Access, state: Shared) -> io::Result<Listener> {
    let ipv4 = TcpListener::bind(("0.0.0.0", port))?;
    let mut servers = vec![ipv4];
    if let Ok(ipv6) = TcpListener::bind(("::", port)) {
        servers.push(ipv6)
    }
    for s in &servers {
        s.set_nonblocking(true)?
    }
    let (stop, wake) = UnixStream::pair()?;
    let handle = thread::spawn(move || {
        let mut poll = std::iter::once(wake.as_raw_fd())
            .chain(servers.iter().map(AsRawFd::as_raw_fd))
            .map(|fd| libc::pollfd {
                fd,
                events: libc::POLLIN,
                revents: 0,
            })
            .collect::<Vec<_>>();
        let access = Arc::new(access);
        state.lock().unwrap().active = true;
        loop {
            let result = unsafe { libc::poll(poll.as_mut_ptr(), poll.len() as _, -1) };
            if result < 0 && io::Error::last_os_error().kind() == io::ErrorKind::Interrupted {
                continue;
            }
            if result <= 0 || poll[0].revents != 0 {
                break;
            }
            for server in &servers {
                let Ok((socket, peer)) = server.accept() else {
                    continue;
                };
                if !local(peer.ip(), access.tailscale) {
                    continue;
                }
                let Ok(handle) = socket.try_clone() else {
                    continue;
                };
                let id = Arc::new(());
                let mut s = state.lock().unwrap();
                if s.connections.len() >= 8 {
                    let _ = s.connections.remove(0).1.shutdown(Shutdown::Both);
                }
                s.connections.push((id.clone(), handle));
                drop(s);
                let state = state.clone();
                let access = access.clone();
                thread::spawn(move || {
                    let _ = serve(socket, &state, &access, &id);
                    let mut s = state.lock().unwrap();
                    s.connections.retain(|(key, _)| !Arc::ptr_eq(&id, key));
                    s.clients.retain(|(key, _)| !Arc::ptr_eq(&id, key));
                });
            }
        }
        let mut s = state.lock().unwrap();
        s.active = false;
        for (_, socket) in s.connections.drain(..) {
            let _ = socket.shutdown(Shutdown::Both);
        }
        s.clients.clear();
    });
    Ok(Listener(stop, Some(handle)))
}
fn setting(key: &str, value: &str) {
    println!("{}", json!({"cmd":"setting","key":key,"value":value}))
}
pub fn run() {
    let state = Shared::default();
    let mut listener = None;
    let mut skin = json!({"event":"skin","base":true});
    let mut colors = true;
    let mut rows = vec![];
    for line in io::stdin().lines().map_while(Result::ok) {
        let Ok(mut v) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        match v["event"].as_str() {
            Some("quit") => break,
            Some("settings" | "hello") => {
                drop(listener.take());
                let settings = &v["settings"];
                let mut code = settings["code"]
                    .as_str()
                    .unwrap_or_default()
                    .trim()
                    .to_owned();
                if settings["codeMode"] == "No code" {
                    code.clear()
                } else if code.is_empty()
                    || v["event"] == "hello" && settings["codeMode"] == "New on each start"
                {
                    let mut bytes = [0; 12];
                    SystemRandom::new().fill(&mut bytes).expect("system random");
                    code = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes);
                    setting("code", &code)
                }
                let port = settings["port"]
                    .as_u64()
                    .filter(|n| (1024..=65535).contains(n))
                    .unwrap_or(8095) as u16;
                let tailscale = settings["tailscale"] == true;
                let view = settings["access"] == "View only";
                colors = settings["skinColors"] != false;
                let mut links = [
                    "Offline: enable Internet in Setup".to_string(),
                    "Off: turn on Allow Tailscale".to_string(),
                ];
                if tailscale {
                    links[1] = links[0].clone()
                }
                if v["offline"] == false {
                    listener = listen(
                        port,
                        Access {
                            code: code.clone(),
                            view,
                            tailscale,
                        },
                        state.clone(),
                    )
                    .ok();
                    let hosts = addresses();
                    for i in 0..=usize::from(tailscale) {
                        links[i] = if listener.is_none() {
                            "Cannot listen on this port".into()
                        } else if let Some(ip) = hosts[i] {
                            let mut url = url::Url::parse(&format!("http://{ip}:{port}/")).unwrap();
                            if !code.is_empty() {
                                url.query_pairs_mut().append_pair("code", &code);
                            }
                            url.to_string()
                        } else if i == 0 {
                            "No local network: connect to Wi-Fi or Ethernet".into()
                        } else {
                            "Tailscale is not running on this Mac".into()
                        }
                    }
                }
                for (key, value) in ["link", "tailscaleLink"].into_iter().zip(links) {
                    if settings[key] != value {
                        setting(key, &value)
                    }
                }
                v = skin.clone();
            }
            Some("skin") => skin = v.clone(),
            Some("track") => {
                public_track(&mut v);
                v["event"] = json!("track");
            }
            Some("playlist") => {
                let offset = v["offset"].as_u64().unwrap_or(0) as usize;
                if offset == 0 {
                    rows.clear()
                }
                if offset != rows.len() {
                    continue;
                }
                let Some(batch) = v["tracks"].as_array_mut() else {
                    continue;
                };
                for mut track in batch.drain(..) {
                    public_track(&mut track);
                    rows.push(track)
                }
                if v["more"] == true {
                    continue;
                }
                v = json!({"event":"playlist"});
                v["tracks"] = Value::Array(std::mem::take(&mut rows));
            }
            Some("state" | "seek" | "balance" | "volume" | "options" | "eq") => {}
            _ => continue,
        }
        if v["event"] == "skin" && !colors {
            v = json!({"event":"skin","base":true})
        }
        state.lock().unwrap().publish(v)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn access_and_commands() {
        assert!(
            trusted("player.local:8000")
                && trusted("[::1]:8095")
                && !trusted("player.local.example.org")
        );
        assert!(
            !local("100.64.1.1".parse().unwrap(), false)
                && local("100.64.1.1".parse().unwrap(), true)
        );
        assert!(policy().contains("script-src 'sha256-"));
        assert_eq!(
            command(&json!({"cmd":"play","index":5000,"path":"/private"})),
            Some(json!({"cmd":"play","index":5000}))
        );
        for v in [
            json!({"cmd":"eq","on":1}),
            json!({"cmd":"play","index":0}),
            json!({"cmd":"setting","key":"code"}),
            json!({"cmd":"seek","seconds":-1}),
            json!({"cmd":"volume","value":101}),
        ] {
            assert!(command(&v).is_none())
        }
    }
}
