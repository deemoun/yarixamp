#[cfg(not(target_os = "macos"))]
fn main() {}
#[cfg(target_os = "macos")]
fn main() -> std::io::Result<()> {
    tags::run()
}

#[cfg(target_os = "macos")]
mod tags {
    use objc2::{AnyThread, rc::autoreleasepool, runtime::AnyObject};
    use objc2_foundation::{
        NSArray, NSData, NSPropertyListFormat, NSPropertyListReadOptions,
        NSPropertyListSerialization as Plist, NSString, NSUserDefaults,
    };
    use serde_json::{Value, json};
    use std::{
        collections::HashSet,
        fs::{File, OpenOptions},
        io::{self, Read},
        os::unix::{
            fs::OpenOptionsExt,
            io::{AsRawFd, FromRawFd},
        },
        path::Path,
    };

    const KEY: &std::ffi::CStr = c"com.apple.metadata:_kMDItemUserTags";
    const COLORS: [(&str, u8); 7] = [
        ("Red", 6),
        ("Orange", 7),
        ("Yellow", 5),
        ("Green", 2),
        ("Blue", 4),
        ("Purple", 3),
        ("Gray", 1),
    ];
    fn name(tag: &str) -> &str {
        tag.split('\n').next().unwrap_or_default()
    }
    fn open(path: &str) -> io::Result<File> {
        let file = OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .open(path)?;
        if !file.metadata()?.is_file() {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        Ok(file)
    }

    fn read(f: &File) -> io::Result<Vec<String>> {
        let mut data = vec![0u8; 65536];
        let n = unsafe {
            libc::fgetxattr(
                f.as_raw_fd(),
                KEY.as_ptr(),
                data.as_mut_ptr().cast(),
                data.len(),
                0,
                0,
            )
        };
        if n < 0 {
            let error = io::Error::last_os_error();
            if error.raw_os_error() == Some(libc::ENOATTR) {
                return Ok(vec![]);
            }
            return Err(error);
        }
        let bytes = NSData::with_bytes(&data[..n as usize]);
        let value = unsafe {
            Plist::propertyListWithData_options_format_error(
                &bytes,
                NSPropertyListReadOptions::Immutable,
                std::ptr::null_mut(),
            )
        }
        .map_err(|_| io::ErrorKind::InvalidData)?;
        let items = value
            .downcast::<NSArray<AnyObject>>()
            .map_err(|_| io::ErrorKind::InvalidData)?;
        items
            .iter()
            .map(|item| {
                item.downcast::<NSString>()
                    .map(|s| s.to_string())
                    .map_err(|_| io::ErrorKind::InvalidData.into())
            })
            .collect()
    }
    fn write(f: &File, tags: &[String]) -> io::Result<()> {
        let fd = f.as_raw_fd();
        let result = if tags.is_empty() {
            unsafe { libc::fremovexattr(fd, KEY.as_ptr(), 0) }
        } else {
            let values = NSArray::from_retained_slice(
                &tags
                    .iter()
                    .map(|s| NSString::from_str(s))
                    .collect::<Vec<_>>(),
            );
            let bytes = unsafe {
                Plist::dataWithPropertyList_format_options_error(
                    &values,
                    NSPropertyListFormat::BinaryFormat_v1_0,
                    0,
                )
            }
            .map_err(|_| io::ErrorKind::InvalidData)?
            .to_vec();
            unsafe { libc::fsetxattr(fd, KEY.as_ptr(), bytes.as_ptr().cast(), bytes.len(), 0, 0) }
        };
        if result != 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }

    #[derive(Default)]
    struct Panel {
        files: Vec<String>,
        lines: Vec<String>,
        visible: bool,
        watch: Vec<File>,
    }
    fn send(value: Value) {
        println!("{value}");
    }
    impl Panel {
        fn draw(&mut self, error: Option<String>) {
            let favorites = NSUserDefaults::initWithSuiteName(
                NSUserDefaults::alloc(),
                Some(&NSString::from_str("com.apple.finder")),
            )
            .and_then(|d| d.stringArrayForKey(&NSString::from_str("FavoriteTagNames")))
            .map(|a| {
                a.iter()
                    .map(|s| s.to_string())
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
            self.lines = COLORS
                .iter()
                .enumerate()
                .map(|(i, (label, n))| {
                    format!(
                        "{}\n{n}",
                        if favorites.len() == 7 {
                            favorites[i].as_str()
                        } else {
                            label
                        }
                    )
                })
                .collect();
            let mut counts = std::collections::HashMap::new();
            for path in &self.files {
                let mut seen = HashSet::new();
                for t in open(path).and_then(|f| read(&f)).unwrap_or_default() {
                    if !seen.insert(name(&t).to_owned()) {
                        continue;
                    }
                    let n = counts.entry(name(&t).to_owned()).or_insert(0);
                    if *n == 0 && !self.lines.iter().any(|v| name(v) == name(&t)) {
                        self.lines.push(t);
                    }
                    *n += 1;
                }
            }
            let lines: Vec<_> = self
                .lines
                .iter()
                .map(|t| {
                    let n = counts.get(name(t)).copied().unwrap_or_default();
                    let mark = if n == 0 {
                        "  "
                    } else if n == self.files.len() {
                        "x"
                    } else {
                        "-"
                    };
                    let dot = t
                        .split_once('\n')
                        .and_then(|(_, i)| i.parse::<usize>().ok())
                        .and_then(|i| {
                            ["", "⚪ ", "🟢 ", "🟣 ", "🔵 ", "🟡 ", "🔴 ", "🟠 "]
                                .get(i)
                                .copied()
                        })
                        .unwrap_or_default();
                    format!("[{mark}] {dot}{}", name(t))
                })
                .collect();
            let text = error.unwrap_or_else(|| match self.files.as_slice() {
                [] => "No files selected: streams have no Finder tags.".into(),
                [p] => format!("1 file: {}", p.rsplit('/').next().unwrap_or_default()),
                files => format!("{} files", files.len()),
            });
            send(json!({"cmd":"window_lines","window":"tags","lines":lines}));
            send(json!({"cmd":"window_set","window":"tags","id":"status","text":text}));
        }
        fn change(&mut self, tag: String, toggle: bool) {
            let has = |tags: &[String]| tags.iter().any(|s| name(s) == name(&tag));
            let remove = toggle
                && self
                    .files
                    .iter()
                    .all(|p| open(p).and_then(|f| read(&f)).is_ok_and(|s| has(&s)));
            let mut failures = vec![];
            for path in &self.files {
                let result = open(path).and_then(|f| {
                    let mut tags = read(&f)?;
                    if remove {
                        tags.retain(|t| name(t) != name(&tag));
                    } else if has(&tags) {
                        return Ok(());
                    } else {
                        tags.push(tag.clone());
                    }
                    write(&f, &tags)
                });
                if let Err(e) = result {
                    failures.push((path, e));
                }
            }
            self.draw(failures.first().map(|(path, e)| {
                let who = if failures.len() == 1 {
                    path.rsplit('/').next().unwrap_or_default().to_owned()
                } else {
                    format!("{} files", failures.len())
                };
                format!(
                    "Could not tag {who}: {}",
                    e.to_string().split(" (os error").next().unwrap_or_default()
                )
            }));
        }
        fn event(&mut self, e: Value) {
            match e["event"].as_str().unwrap_or_default() {
                "hello" => {
                    send(json!({"cmd":"menu","items":[{"id":"tags","title":"Finder Tags..."}]}));
                    send(json!({"cmd":"window","id":"tags","title":"Finder Tags","height":232}));
                    send(
                        json!({"cmd":"window_controls","window":"tags","controls":[{"id":"name","type":"edit","text":""},{"id":"add","type":"button","text":"Add"},{"id":"status","type":"label","text":"","bar":"bottom"}]}),
                    );
                }
                "selection" | "menu_click" => {
                    let menu = e["event"] == "menu_click";
                    if menu && e["id"] != "tags" {
                        return;
                    }
                    let mut seen = HashSet::new();
                    self.files = e["tracks"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(|r| r["url"].as_str())
                        .filter(|p| Path::new(p).is_absolute() && seen.insert(*p))
                        .take(2000)
                        .map(str::to_owned)
                        .collect();
                    if menu || self.visible {
                        self.draw(None);
                    }
                    if menu {
                        send(json!({"cmd":"window_show","window":"tags"}));
                    }
                }
                "window_shown" => {
                    self.visible = true;
                    self.draw(None);
                }
                "window_hidden" => self.visible = false,
                "window_click" => {
                    if let Some(tag) = e["line"].as_u64().and_then(|i| self.lines.get(i as usize)) {
                        self.change(tag.clone(), true);
                    }
                }
                "window_control" => {
                    let text: String = e["values"]["name"]
                        .as_str()
                        .unwrap_or_default()
                        .trim()
                        .replace(['\n', '\r'], " ")
                        .chars()
                        .take(100)
                        .collect();
                    if text.is_empty() {
                        return;
                    }
                    let tag = self
                        .lines
                        .iter()
                        .find(|t| name(t).to_lowercase() == text.to_lowercase())
                        .cloned()
                        .unwrap_or_else(|| format!("{text}\n0"));
                    self.change(tag, false);
                    send(json!({"cmd":"window_set","window":"tags","id":"name","text":""}));
                }
                _ => (),
            }
        }
        fn watches(&mut self, q: i32) {
            self.watch.clear();
            if self.visible {
                for path in self.files.iter().take(100) {
                    if let Ok(f) = open(path) {
                        let change = libc::kevent {
                            ident: f.as_raw_fd() as _,
                            filter: libc::EVFILT_VNODE,
                            flags: libc::EV_ADD | libc::EV_CLEAR,
                            fflags: libc::NOTE_ATTRIB | libc::NOTE_DELETE | libc::NOTE_RENAME,
                            data: 0,
                            udata: std::ptr::null_mut(),
                        };
                        if unsafe {
                            libc::kevent(q, &change, 1, std::ptr::null_mut(), 0, std::ptr::null())
                        } == 0
                        {
                            self.watch.push(f);
                        }
                    }
                }
            }
        }
    }
    pub fn run() -> io::Result<()> {
        let fd = unsafe { libc::kqueue() };
        if fd < 0 {
            return Err(io::Error::last_os_error());
        }
        let _queue = unsafe { File::from_raw_fd(fd) };
        let mut p = Panel::default();
        let mut bytes = vec![];
        let mut input = io::stdin().lock();
        let mut buffer = [0; 8192];
        loop {
            let mut fds = [0, fd].map(|fd| libc::pollfd {
                fd,
                events: libc::POLLIN,
                revents: 0,
            });
            if unsafe { libc::poll(fds.as_mut_ptr(), 2, -1) } < 0 {
                return Err(io::Error::last_os_error());
            }
            if fds[0].revents != 0 {
                let n = input.read(&mut buffer)?;
                if n == 0 {
                    break;
                }
                for &b in &buffer[..n] {
                    if b == b'\n' {
                        if let Ok(e) = serde_json::from_slice::<Value>(&bytes) {
                            if e["event"] == "quit" {
                                return Ok(());
                            }
                            autoreleasepool(|_| p.event(e));
                        }
                        bytes.clear();
                    } else if bytes.len() < 1048576 {
                        bytes.push(b);
                    } else {
                        return Err(io::ErrorKind::InvalidData.into());
                    }
                }
            } else {
                std::thread::sleep(std::time::Duration::from_millis(200));
                if p.visible {
                    autoreleasepool(|_| p.draw(None));
                }
            }
            p.watches(fd);
        }
        Ok(())
    }
    #[test]
    fn roundtrip() {
        let file = tempfile::tempfile().unwrap();
        assert!(read(&file).unwrap().is_empty());
        let tags = ["Red\n6".to_owned(), "Pick\n0".to_owned()];
        write(&file, &tags).unwrap();
        assert_eq!(read(&file).unwrap(), tags);
        write(&file, &[]).unwrap();
        assert!(read(&file).unwrap().is_empty());
    }
}
