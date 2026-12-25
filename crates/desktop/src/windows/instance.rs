// A message-only window survives skin changes and runs on winit's UI thread.
use std::{
    cell::RefCell,
    error::Error,
    hash::{DefaultHasher, Hash, Hasher},
    io,
    os::windows::io::{FromRawHandle, OwnedHandle},
    path::{Path, PathBuf},
    ptr::{null, null_mut},
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::{ERROR_ALREADY_EXISTS, GetLastError, HWND},
    System::{
        DataExchange::COPYDATASTRUCT, LibraryLoader::GetModuleHandleW, Threading::CreateMutexW,
    },
    UI::WindowsAndMessaging::*,
};

const OPEN: usize = 0x59415201;
const LIMIT: usize = 256 * 1024;
type Receiver = Box<dyn Fn(Vec<PathBuf>) -> bool>;
thread_local! {
    static RECEIVE: RefCell<Option<Receiver>> = const { RefCell::new(None) };
}

pub(crate) struct Instance {
    window: HWND,
    _mutex: OwnedHandle,
}

impl Drop for Instance {
    fn drop(&mut self) {
        unsafe { DestroyWindow(self.window) };
        RECEIVE.set(None);
    }
}

fn decode(data: &[u8]) -> Option<Vec<PathBuf>> {
    let paths: Vec<PathBuf> = serde_json::from_slice(data).ok()?;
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

unsafe extern "system" fn receive(hwnd: HWND, msg: u32, w: usize, l: isize) -> isize {
    if msg != WM_COPYDATA {
        return unsafe { DefWindowProcW(hwnd, msg, w, l) };
    }
    // Windows owns the marshalled buffer only for the duration of this call.
    let Some(packet) = (unsafe { (l as *const COPYDATASTRUCT).as_ref() }) else {
        return 0;
    };
    if packet.dwData != OPEN || packet.lpData.is_null() || packet.cbData as usize > LIMIT {
        return 0;
    }
    let bytes = unsafe { std::slice::from_raw_parts(packet.lpData.cast(), packet.cbData as usize) };
    let Some(files) = decode(bytes) else { return 0 };
    RECEIVE.with_borrow(|r| r.as_ref().is_some_and(|send| send(files))) as isize
}

pub(crate) fn open(
    dir: &Path,
    files: &[PathBuf],
    send: impl Fn(Vec<PathBuf>) -> bool + 'static,
) -> Result<Option<Instance>, Box<dyn Error>> {
    let mut hash = DefaultHasher::new();
    dir.to_string_lossy().to_lowercase().hash(&mut hash);
    let name: Vec<_> = format!("YarixAmp.Open.{:016x}\0", hash.finish())
        .encode_utf16()
        .collect();
    // Elect a single listener even if Explorer starts several processes at once.
    let handle = unsafe { CreateMutexW(null(), 0, name.as_ptr()) };
    if handle.is_null() {
        return Err(io::Error::last_os_error().into());
    }
    let existing = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
    let mutex = unsafe { OwnedHandle::from_raw_handle(handle) };
    if existing {
        forward(&name, files)?;
        return Ok(None);
    }
    let class = WNDCLASSW {
        lpfnWndProc: Some(receive),
        hInstance: unsafe { GetModuleHandleW(null()) },
        lpszClassName: name.as_ptr(),
        ..Default::default()
    };
    if unsafe { RegisterClassW(&class) } == 0 {
        return Err(io::Error::last_os_error().into());
    }
    let window = unsafe {
        CreateWindowExW(
            0,
            name.as_ptr(),
            null(),
            0,
            0,
            0,
            0,
            0,
            HWND_MESSAGE,
            null_mut(),
            class.hInstance,
            null(),
        )
    };
    if window.is_null() {
        return Err(io::Error::last_os_error().into());
    }
    RECEIVE.set(Some(Box::new(send)));
    Ok(Some(Instance {
        window,
        _mutex: mutex,
    }))
}

fn forward(name: &[u16], files: &[PathBuf]) -> Result<(), Box<dyn Error>> {
    let paths = files
        .iter()
        .map(std::path::absolute)
        .collect::<io::Result<Vec<_>>>()?;
    let mut data = serde_json::to_vec(&paths)?;
    if data.len() > LIMIT {
        return Err("Too many files to open at once.".into());
    }
    let packet = COPYDATASTRUCT {
        dwData: OPEN,
        cbData: data.len() as u32,
        lpData: data.as_mut_ptr().cast(),
    };
    let start = Instant::now();
    loop {
        let window = unsafe { FindWindowExW(HWND_MESSAGE, null_mut(), name.as_ptr(), null()) };
        if !window.is_null() {
            let mut pid = 0;
            let mut accepted = 0;
            unsafe {
                GetWindowThreadProcessId(window, &mut pid);
                AllowSetForegroundWindow(pid);
                if SendMessageTimeoutW(
                    window,
                    WM_COPYDATA,
                    0,
                    (&packet as *const _) as isize,
                    SMTO_BLOCK | SMTO_ABORTIFHUNG | SMTO_ERRORONEXIT,
                    5000,
                    &mut accepted,
                ) != 0
                    && accepted == 1
                {
                    return Ok(());
                }
            }
            break;
        }
        if start.elapsed() >= Duration::from_secs(5) {
            break;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    Err("The running player did not accept the request. Try again.".into())
}

#[test]
fn forwards_to_the_profile_owner() {
    const PROFILE: &str = "YARIXAMP_TEST_FORWARD_DIR";
    let files = [
        PathBuf::from(r"C:\Music\Мой трек.flac"),
        PathBuf::from(r"C:\Music\mix.m3u8"),
    ];
    let batches = [&files[..], &files[..1], &files[1..], &[]];
    if let Some(dir) = std::env::var_os(PROFILE) {
        for batch in batches {
            assert!(open(Path::new(&dir), batch, |_| false).unwrap().is_none());
        }
        return;
    }

    let dir = tempfile::tempdir().unwrap();
    let (tx, rx) = std::sync::mpsc::channel();
    let _owner = open(dir.path(), &[], move |paths| tx.send(paths).is_ok())
        .unwrap()
        .unwrap();
    let mut child = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "windows::instance::forwards_to_the_profile_owner",
        ])
        .env(PROFILE, dir.path())
        .spawn()
        .unwrap();
    let start = Instant::now();
    while child.try_wait().unwrap().is_none() {
        // Dispatch synchronous messages without starting the player or an audio device.
        unsafe { PeekMessageW(&mut MSG::default(), null_mut(), 0, 0, PM_NOREMOVE) };
        assert!(start.elapsed() < Duration::from_secs(15));
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(child.wait().unwrap().success());
    for batch in batches {
        assert_eq!(rx.try_recv().unwrap(), batch);
    }
    for invalid in [
        r"relative.mp3",
        r"\\server\share\song.wav",
        "https://example.org/radio",
        "C:\\bad\0.mp3",
    ] {
        assert!(decode(&serde_json::to_vec(&[invalid]).unwrap()).is_none());
    }
}
