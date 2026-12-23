mod relay;
use core_foundation::{
    base::{CFType, TCFType},
    boolean::CFBoolean,
    data::CFData,
    dictionary::CFDictionary,
    string::{CFString, CFStringRef},
};
pub use relay::Relay;
use security_framework_sys::{
    access_control::kSecAttrAccessibleWhenUnlockedThisDeviceOnly, item::*, keychain_item::*,
};
unsafe extern "C" {
    static kSecAttrAccessible: CFStringRef;
}
use serde_json::{Value, json};
use std::{
    io::{self, BufRead},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};
use ureq::http::{Request, Response};
pub type Result<T> = std::result::Result<T, &'static str>;
pub const BAD: &str = "Invalid server response";
const KEY: &str = "Keychain unavailable";
fn key(service: &str, account: &str) -> Vec<(CFString, CFType)> {
    unsafe {
        vec![
            (
                CFString::wrap_under_get_rule(kSecClass),
                CFString::wrap_under_get_rule(kSecClassGenericPassword).as_CFType(),
            ),
            (
                CFString::wrap_under_get_rule(kSecAttrService),
                CFString::new(service).as_CFType(),
            ),
            (
                CFString::wrap_under_get_rule(kSecAttrAccount),
                CFString::new(account).as_CFType(),
            ),
        ]
    }
}
pub fn load(service: &str, account: &str) -> Result<Value> {
    let mut pairs = key(service, account);
    unsafe {
        pairs.push((
            CFString::wrap_under_get_rule(kSecReturnData),
            CFBoolean::true_value().as_CFType(),
        ));
        let query = CFDictionary::from_CFType_pairs(&pairs);
        let mut data = std::ptr::null();
        match SecItemCopyMatching(query.as_concrete_TypeRef(), &mut data) {
            -25300 => Ok(Value::Null),
            0 if !data.is_null() => {
                let raw = CFType::wrap_under_create_rule(data);
                let bytes = raw.downcast::<CFData>().ok_or(KEY)?;
                serde_json::from_slice(bytes.bytes()).map_err(|_| KEY)
            }
            _ => Err(KEY),
        }
    }
}
pub fn save(service: &str, account: &str, v: &Value) -> Result<()> {
    let mut pairs = key(service, account);
    let query = CFDictionary::from_CFType_pairs(&pairs);
    unsafe {
        if v.is_null() {
            return match SecItemDelete(query.as_concrete_TypeRef()) {
                0 | -25300 => Ok(()),
                _ => Err(KEY),
            };
        }
        let data = (
            CFString::wrap_under_get_rule(kSecValueData),
            CFData::from_buffer(v.to_string().as_bytes()).as_CFType(),
        );
        let fields = CFDictionary::from_CFType_pairs(std::slice::from_ref(&data));
        let mut code = SecItemUpdate(query.as_concrete_TypeRef(), fields.as_concrete_TypeRef());
        if code == -25300 {
            pairs.push(data);
            pairs.push((
                CFString::wrap_under_get_rule(kSecAttrAccessible),
                CFString::wrap_under_get_rule(kSecAttrAccessibleWhenUnlockedThisDeviceOnly)
                    .as_CFType(),
            ));
            let add = CFDictionary::from_CFType_pairs(&pairs);
            code = SecItemAdd(add.as_concrete_TypeRef(), std::ptr::null_mut());
        }
        if code == 0 { Ok(()) } else { Err(KEY) }
    }
}
pub fn digest(s: &str, n: usize) -> String {
    ring::digest::digest(&ring::digest::SHA256, s.as_bytes()).as_ref()[..n]
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}
pub fn text(v: &Value) -> &str {
    v.as_str().unwrap_or("")
}
pub fn send(v: Value) {
    let line = v.to_string();
    if line.len() < 65536 {
        println!("{line}")
    }
}
pub fn status(s: &str) {
    send(json!({"cmd":"setting","key":"status","value":s.chars().take(180).collect::<String>()}))
}
pub fn events() -> impl Iterator<Item = Value> {
    io::stdin()
        .lock()
        .lines()
        .map_while(std::result::Result::ok)
        .filter_map(|s| serde_json::from_str::<Value>(&s).ok())
        .take_while(|v| v["event"] != "quit")
}
pub fn param(s: &str) -> String {
    url::form_urlencoded::byte_serialize(s.as_bytes())
        .collect::<String>()
        .replace('+', "%20")
}
pub fn valid_token(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 8192
        && s.bytes()
            .all(|b| (33..=126).contains(&b) && !matches!(b, b'"' | b'\\'))
}
#[derive(Clone)]
pub struct Web {
    base: String,
    headers: Vec<(&'static str, String)>,
    agent: ureq::Agent,
    pub active: Arc<AtomicBool>,
}
impl Web {
    pub fn new(
        base: &str,
        headers: Vec<(&'static str, String)>,
        active: Arc<AtomicBool>,
    ) -> Result<Self> {
        let u = url::Url::parse(base).map_err(|_| BAD)?;
        if u.host_str().is_none()
            || !u.username().is_empty()
            || u.password().is_some()
            || u.query().is_some()
            || u.fragment().is_some()
            || !(u.scheme() == "https"
                || u.scheme() == "http"
                    && matches!(u.host_str(), Some("127.0.0.1" | "[::1]" | "localhost")))
        {
            return Err(BAD);
        }
        let agent = ureq::Agent::config_builder()
            .max_redirects(0)
            .proxy(None)
            .timeout_global(Some(Duration::from_secs(8)))
            .build()
            .into();
        Ok(Self {
            base: base.trim_end_matches('/').into(),
            headers,
            agent,
            active,
        })
    }
    fn request(
        &self,
        path: &str,
        method: &str,
        body: Option<Value>,
        range: Option<&str>,
    ) -> Result<Response<ureq::Body>> {
        if !self.active.load(Ordering::Acquire) {
            return Err("Offline");
        }
        if !path.starts_with('/')
            || path.starts_with("//")
            || path.contains(['\r', '\n', '#', '\\'])
        {
            return Err(BAD);
        }
        let mut req = Request::builder()
            .method(method)
            .uri(format!("{}{path}", self.base))
            .header("Accept-Encoding", "identity");
        for (k, v) in &self.headers {
            req = req.header(*k, v)
        }
        if let Some(r) = range {
            req = req.header("Range", r)
        }
        if body.is_some() {
            req = req.header("Content-Type", "application/json")
        }
        let req = req
            .body(body.map(|v| v.to_string()).unwrap_or_default())
            .map_err(|_| BAD)?;
        let res = self.agent.run(req).map_err(|_| "Server request failed")?;
        if !res.status().is_success() {
            return Err("Server rejected request");
        }
        Ok(res)
    }
    pub fn json(&self, method: &str, path: &str, body: Option<Value>) -> Result<Value> {
        let mut response = self.request(path, method, body, None)?;
        let data = response
            .body_mut()
            .with_config()
            .limit(16 << 20)
            .read_to_vec()
            .map_err(|_| BAD)?;
        if data.is_empty() {
            return Ok(Value::Null);
        }
        serde_json::from_slice(&data).map_err(|_| BAD)
    }
    pub fn get(&self, path: &str) -> Result<Value> {
        self.json("GET", path, None)
    }
}
#[cfg(test)]
pub fn fixture(
    replies: Vec<(&'static str, Value)>,
) -> (String, std::thread::JoinHandle<Vec<String>>) {
    use std::{
        io::{Read, Write},
        net::TcpListener,
    };
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let handle = std::thread::spawn(move || {
        let mut logs = vec![];
        for (target, v) in replies {
            let start = std::time::Instant::now();
            let mut stream = loop {
                if let Ok((s, _)) = listener.accept() {
                    break s;
                }
                assert!(start.elapsed() < Duration::from_secs(6), "missing {target}");
                std::thread::sleep(Duration::from_millis(5));
            };
            stream.set_nonblocking(false).unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(3)))
                .unwrap();
            let mut reader = io::BufReader::new(&stream);
            let mut req = String::new();
            while !req.ends_with("\r\n\r\n") {
                assert!(reader.read_line(&mut req).unwrap() > 0)
            }
            let first = req.lines().next().unwrap();
            assert!(first.starts_with(target), "{first} expected {target}");
            assert!(!first.contains("fixture-token"));
            let len = req
                .to_ascii_lowercase()
                .lines()
                .find_map(|s| s.strip_prefix("content-length: ")?.parse::<usize>().ok())
                .unwrap_or_default();
            let mut body = vec![0; len];
            reader.read_exact(&mut body).unwrap();
            req += &String::from_utf8(body).unwrap();
            logs.push(req);
            let data = v.to_string();
            write!(stream,"HTTP/1.1 200 OK\r\nContent-Length: {}\r\nContent-Type: application/json\r\nConnection: close\r\n\r\n{data}",data.len()).unwrap();
        }
        logs
    });
    (base, handle)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn transport() {
        for url in [
            "http://example.test",
            "https://user:pass@host",
            "https://host?token=x",
            "file:///tmp/x",
        ] {
            assert!(Web::new(url, vec![], Arc::default()).is_err())
        }
        assert!(
            Web::new("https://example.test", vec![], Arc::default())
                .unwrap()
                .get("/")
                .is_err()
        );
    }
    #[test]
    #[ignore = "Uses a unique disposable Keychain item"]
    fn credentials() -> Result<()> {
        let service = uuid::Uuid::new_v4().to_string();
        let data = json!({"token":"fixture"});
        assert!(load(&service, "test")?.is_null());
        save(&service, "test", &data)?;
        let got = load(&service, "test");
        save(&service, "test", &Value::Null)?;
        assert_eq!(got?, data);
        assert!(load(&service, "test")?.is_null());
        Ok(())
    }
}
