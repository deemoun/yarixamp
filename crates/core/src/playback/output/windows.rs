use super::*;
use std::{ffi::c_void, sync::mpsc, thread};

unsafe extern "C" {
    fn yarix_asio_devices(
        ctx: *mut c_void,
        add: unsafe extern "C" fn(*mut c_void, *const u16, usize),
    );
    fn yarix_direct_open(
        id: *const u16,
        asio: bool,
        hz: u32,
        strict: bool,
        source: *mut c_void,
        pull: unsafe extern "C" fn(*mut c_void) -> f32,
        status: *mut i32,
    ) -> *mut c_void;
    fn yarix_direct_pump(stream: *mut c_void) -> bool;
    fn yarix_direct_close(stream: *mut c_void);
}

pub(super) fn devices() -> Vec<(String, String)> {
    unsafe extern "C" fn add(ctx: *mut c_void, ptr: *const u16, n: usize) {
        let entries = unsafe { &mut *ctx.cast::<Vec<(String, String)>>() };
        if let Ok(name) = String::from_utf16(unsafe { std::slice::from_raw_parts(ptr, n) })
            && !name.contains(char::is_control)
        {
            entries.push((format!("asio:{name}"), format!("ASIO · {name}")));
        }
    }
    let mut entries = Vec::new();
    unsafe { yarix_asio_devices(std::ptr::from_mut(&mut entries).cast(), add) };
    entries
}

struct Driver {
    stop: Arc<AtomicBool>,
    worker: Option<thread::JoinHandle<()>>,
}
impl Drop for Driver {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

pub(super) fn open(id: Option<&str>, rate: SampleRate, strict: bool) -> Result<Output> {
    let (asio, endpoint) = match id {
        Some(s) if s.starts_with("asio:") => (true, s[5..].to_owned()),
        Some(s) => {
            let raw = s.strip_prefix("exclusive:").unwrap_or(s);
            let id = raw.parse::<cpal::DeviceId>()?;
            if id.0 != cpal::HostId::Wasapi || id.1.is_empty() {
                return Err("Invalid playback endpoint".into());
            }
            (false, id.1)
        }
        None => (false, String::new()),
    };
    if endpoint.contains('\0') {
        return Err("Invalid audio device".into());
    }
    let name: Vec<_> = endpoint.encode_utf16().chain([0]).collect();
    let channels = ChannelCount::new(2).unwrap();
    let (bus, source) = rodio::mixer::mixer(channels, rate);
    let stop = Arc::new(AtomicBool::new(false));
    let quit = stop.clone();
    let failed = Arc::new(AtomicBool::new(false));
    let error = failed.clone();
    let (tx, rx) = mpsc::sync_channel(1);
    // The driver and all COM interfaces stay on their owning apartment.
    let worker = thread::Builder::new()
        .name("direct audio".into())
        .spawn(move || {
            unsafe extern "C" fn pull(ptr: *mut c_void) -> f32 {
                unsafe { &mut *ptr.cast::<rodio::mixer::MixerSource>() }
                    .next()
                    .unwrap_or(0.)
            }
            let mut status = 0;
            let mut source = Box::new(source);
            let stream = unsafe {
                yarix_direct_open(
                    name.as_ptr(),
                    asio,
                    rate.get(),
                    strict,
                    std::ptr::from_mut(&mut *source).cast(),
                    pull,
                    &mut status,
                )
            };
            if stream.is_null() {
                let _ = tx.send(Err(status));
                return;
            }
            let _ = tx.send(Ok(()));
            while !quit.load(Ordering::Acquire) {
                if !unsafe { yarix_direct_pump(stream) } {
                    error.store(true, Ordering::Release);
                    break;
                }
            }
            unsafe { yarix_direct_close(stream) };
        })?;
    let driver = Driver {
        stop,
        worker: Some(worker),
    };
    if let Err(code) = rx.recv()? {
        return Err(format!(
            "{}: cannot open {rate} Hz ({code:#x})",
            if asio { "ASIO" } else { "WASAPI Exclusive" }
        )
        .into());
    }
    Ok(Output {
        pinned_default: None,
        bus,
        channels,
        rate,
        _stream: Box::new(driver),
        failed,
    })
}
