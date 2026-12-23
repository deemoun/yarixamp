use crate::{
    playlist::{self, Entry, Format},
    queue, tags,
};

#[repr(C)]
#[derive(Default)]
pub struct Buffer {
    data: *mut u8,
    len: usize,
}

impl Buffer {
    fn from_bytes(bytes: Vec<u8>) -> Self {
        let len = bytes.len();
        Self {
            data: Box::into_raw(bytes.into_boxed_slice()).cast(),
            len,
        }
    }
}

// A bad request or a panic returns a null buffer. Input is borrowed only during the call.
unsafe fn transform(
    data: *const u8,
    len: usize,
    f: impl FnOnce(&[u8]) -> Option<Vec<u8>> + std::panic::UnwindSafe,
) -> Buffer {
    if len > isize::MAX as usize || (len > 0 && data.is_null()) {
        return Buffer::default();
    }
    let bytes = if len == 0 {
        &[]
    } else {
        unsafe { std::slice::from_raw_parts(data, len) }
    };
    std::panic::catch_unwind(|| f(bytes))
        .ok()
        .flatten()
        .map(Buffer::from_bytes)
        .unwrap_or_default()
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn yarixamp_free(buffer: Buffer) {
    if !buffer.data.is_null() {
        unsafe {
            drop(Box::from_raw(std::ptr::slice_from_raw_parts_mut(
                buffer.data,
                buffer.len,
            )))
        }
    }
}

fn format(code: u32) -> Option<Format> {
    match code {
        1 => Some(Format::M3u),
        2 => Some(Format::Pls),
        3 => Some(Format::Xspf),
        4 => Some(Format::Cue),
        _ => None,
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn yarixamp_playlist(data: *const u8, len: usize, kind: u32) -> Buffer {
    unsafe {
        transform(data, len, |bytes| {
            serde_json::to_vec(&playlist::parse(bytes, format(kind)?)).ok()
        })
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn yarixamp_export(
    data: *const u8,
    len: usize,
    kind: u32,
    extended: bool,
) -> Buffer {
    unsafe {
        transform(data, len, |bytes| {
            let entries: Vec<Entry> = serde_json::from_slice(bytes).ok()?;
            Some(playlist::export(&entries, format(kind)?, extended)?.into_bytes())
        })
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn yarixamp_text(data: *const u8, len: usize, repair: bool) -> Buffer {
    unsafe {
        transform(data, len, |bytes| {
            let text = if repair {
                tags::repair(std::str::from_utf8(bytes).ok()?)
            } else {
                tags::decode(bytes)
            };
            Some(text.into_owned().into_bytes())
        })
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn yarixamp_icy_title(data: *const u8, len: usize) -> Buffer {
    unsafe {
        transform(data, len, |bytes| {
            tags::icy_title(bytes).map(String::into_bytes)
        })
    }
}

#[cfg(target_os = "macos")]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn yarixamp_id3_draft(action: u8, data: *const u8, len: usize) -> Buffer {
    unsafe {
        transform(data, len, |bytes| {
            if action == 3 {
                return serde_json::to_vec(&crate::tag_edit::GENRES[..]).ok();
            }
            let mut draft: crate::tag_edit::Id3Draft = serde_json::from_slice(bytes).ok()?;
            match action {
                0 => draft.reconcile(),
                1 => draft.copy_to_v1(),
                2 => draft.copy_to_v2(),
                _ => return None,
            }
            serde_json::to_vec(&draft).ok()
        })
    }
}

#[cfg(unix)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn yarixamp_id3v1_file(fd: i32) -> Buffer {
    unsafe { read_file(fd, |file| tags::read_id3v1(file).ok().flatten()) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn yarixamp_cue_seconds(data: *const u8, len: usize) -> f64 {
    if data.is_null() || len > isize::MAX as usize {
        return -1.0;
    }
    std::str::from_utf8(unsafe { std::slice::from_raw_parts(data, len) })
        .ok()
        .and_then(playlist::cue_seconds)
        .unwrap_or(-1.0)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn yarixamp_shuffle(order: *mut usize, count: usize, rate: f64, seed: u64) {
    if !order.is_null() && count <= isize::MAX as usize / size_of::<usize>() {
        queue::shuffle(
            unsafe { std::slice::from_raw_parts_mut(order, count) },
            rate,
            seed,
        )
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn yarixamp_edit(
    selected: *const u8,
    count: usize,
    action: u32,
    destination: usize,
    order: *mut usize,
) -> isize {
    if selected.is_null() || order.is_null() || count > isize::MAX as usize / size_of::<usize>() {
        return -1;
    }
    let action = match action {
        1 => queue::Edit::Remove,
        2 => queue::Edit::Crop,
        3 => queue::Edit::Move(destination),
        4 => queue::Edit::Up,
        5 => queue::Edit::Down,
        _ => return -1,
    };
    let selected = unsafe { std::slice::from_raw_parts(selected, count) };
    let Some(rows) = queue::edit(selected, action) else {
        return -1;
    };
    unsafe { std::ptr::copy_nonoverlapping(rows.as_ptr(), order, rows.len()) };
    rows.len() as isize
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn yarixamp_vorbis_entries(data: *const u8, len: usize) -> Buffer {
    unsafe {
        transform(data, len, |bytes| {
            serde_json::to_vec(&crate::vorbis::entries(bytes)).ok()
        })
    }
}

#[cfg(unix)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn yarixamp_vorbis_file(fd: i32) -> Buffer {
    unsafe {
        read_file(fd, |file| {
            crate::vorbis::read(std::io::BufReader::new(file))
        })
    }
}

#[cfg(unix)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn yarixamp_id3v2_file(fd: i32) -> Buffer {
    unsafe { read_file(fd, tags::id3v2) }
}

#[cfg(unix)]
unsafe fn read_file<T: serde::Serialize>(
    fd: i32,
    read: impl FnOnce(std::fs::File) -> Option<T> + std::panic::UnwindSafe,
) -> Buffer {
    use std::{fs::File, os::fd::BorrowedFd};
    if fd < 0 {
        return Buffer::default();
    }
    let descriptor = unsafe { BorrowedFd::borrow_raw(fd) };
    descriptor
        .try_clone_to_owned()
        .ok()
        .and_then(|owned| {
            std::panic::catch_unwind(|| read(File::from(owned)))
                .ok()
                .flatten()
        })
        .and_then(|pairs| serde_json::to_vec(&pairs).ok())
        .map(Buffer::from_bytes)
        .unwrap_or_default()
}

#[repr(C)]
pub struct Insertion {
    position: usize,
    current: usize,
}

#[unsafe(no_mangle)]
pub extern "C" fn yarixamp_insertion(
    count: usize,
    current: isize,
    requested: usize,
    added: usize,
) -> Insertion {
    let (position, current) = queue::insertion(count, current.try_into().ok(), requested, added)
        .unwrap_or((usize::MAX, usize::MAX));
    Insertion { position, current }
}

type Compare = extern "C" fn(*const std::ffi::c_void, usize, usize) -> i32;

#[unsafe(no_mangle)]
pub unsafe extern "C" fn yarixamp_sort(
    order: *mut usize,
    count: usize,
    context: *const std::ffi::c_void,
    compare: Option<Compare>,
) -> bool {
    let Some(compare) = compare else { return false };
    if order.is_null() || count > isize::MAX as usize / size_of::<usize>() {
        return false;
    }
    let rows = unsafe { std::slice::from_raw_parts_mut(order, count) };
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        queue::sort(rows, |a, b| compare(context, a, b).cmp(&0));
    }))
    .is_ok()
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn yarixamp_unique(data: *const u8, len: usize) -> Buffer {
    unsafe {
        transform(data, len, |bytes| {
            let keys: Vec<String> = serde_json::from_slice(bytes).ok()?;
            serde_json::to_vec(&queue::unique(&keys)).ok()
        })
    }
}

pub(crate) fn json(value: impl serde::Serialize) -> Buffer {
    serde_json::to_vec(&value)
        .map(Buffer::from_bytes)
        .unwrap_or_default()
}

#[unsafe(no_mangle)]
pub extern "C" fn yarixamp_sprites() -> Buffer {
    json(crate::skin::sprites::catalog())
}

#[unsafe(no_mangle)]
pub extern "C" fn yarixamp_font() -> Buffer {
    json(crate::skin::font::bitmap_font())
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn yarixamp_regions(data: *const u8, len: usize) -> Buffer {
    unsafe {
        transform(data, len, |bytes| {
            serde_json::to_vec(&crate::skin::regions(std::str::from_utf8(bytes).ok()?)).ok()
        })
    }
}

unsafe fn input_path(path: *const std::ffi::c_char) -> Option<std::path::PathBuf> {
    if path.is_null() {
        return None;
    }
    let path = unsafe { std::ffi::CStr::from_ptr(path) };
    Some(std::path::PathBuf::from(path.to_str().ok()?))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn yarixamp_skin_readme(path: *const std::ffi::c_char) -> Buffer {
    std::panic::catch_unwind(|| {
        let path = unsafe { input_path(path) }?;
        crate::skin::readme(&path)
    })
    .ok()
    .flatten()
    .map(Buffer::from_bytes)
    .unwrap_or_default()
}

type Asset = extern "C" fn(*mut std::ffi::c_void, *const u8, usize, usize, usize, Buffer);

#[unsafe(no_mangle)]
pub unsafe extern "C" fn yarixamp_skin(
    path: *const std::ffi::c_char,
    context: *mut std::ffi::c_void,
    receive: Option<Asset>,
) -> Buffer {
    let Some(emit) = receive else {
        return Buffer::default();
    };
    let Some(skin) = std::panic::catch_unwind(|| {
        let path = unsafe { input_path(path) }?;
        crate::skin::load(&path)
    })
    .ok()
    .flatten() else {
        return Buffer::default();
    };
    let description = json(&skin);
    for (name, image) in skin.images {
        emit(
            context,
            name.as_ptr(),
            name.len(),
            image.width() as usize,
            image.height() as usize,
            Buffer::from_bytes(image.into_raw()),
        );
    }
    for (name, bytes) in skin.cursors {
        emit(
            context,
            name.as_ptr(),
            name.len(),
            0,
            0,
            Buffer::from_bytes(bytes),
        );
    }
    description
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn yarixamp_font_profile(cells: *const u8, colors: *mut u32) -> bool {
    if cells.is_null() || colors.is_null() {
        return false;
    }
    let (rows, short) = crate::skin::font::profile(unsafe { &*cells.cast::<[u8; 360]>() });
    unsafe { std::ptr::copy_nonoverlapping(rows.as_ptr(), colors, 6) };
    short
}

use crate::library::{Library, MIGRATIONS, Station};
use std::{
    ffi::{CStr, c_char},
    sync::Mutex,
};

#[derive(serde::Serialize, serde::Deserialize)]
struct Migration {
    version: i32,
    sql: String,
}

#[unsafe(no_mangle)]
pub extern "C" fn yarixamp_library_views() -> Buffer {
    json(crate::library::View::defaults())
}

#[unsafe(no_mangle)]
pub extern "C" fn yarixamp_library_migrations() -> Buffer {
    json(
        MIGRATIONS
            .iter()
            .map(|&(version, sql)| Migration {
                version,
                sql: sql.into(),
            })
            .collect::<Vec<_>>(),
    )
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn yarixamp_library_open(
    path: *const c_char,
    migrations: *const c_char,
    version: *mut i32,
    read_only: *mut bool,
) -> *mut Mutex<Library> {
    std::panic::catch_unwind(|| {
        let path = unsafe { input_path(path) }?;
        if migrations.is_null() || version.is_null() || read_only.is_null() {
            return None;
        }
        let mut steps: Vec<Migration> =
            serde_json::from_slice(unsafe { CStr::from_ptr(migrations) }.to_bytes()).ok()?;
        steps.sort_by_key(|m| m.version);
        let steps: Vec<_> = steps.iter().map(|m| (m.version, m.sql.as_str())).collect();
        let lib = Library::with_migrations(&path, &steps).ok()?;
        unsafe {
            *version = lib.version;
            *read_only = lib.read_only;
        }
        Some(Box::into_raw(Box::new(Mutex::new(lib))))
    })
    .ok()
    .flatten()
    .unwrap_or_default()
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn yarixamp_library_close(handle: *mut Mutex<Library>) {
    if !handle.is_null() {
        unsafe { drop(Box::from_raw(handle)) }
    }
}

#[derive(serde::Deserialize)]
struct Replacement {
    provider: String,
    updated: f64,
    stations: Vec<Station>,
}
#[derive(serde::Deserialize)]
struct Favorite {
    provider: String,
    station: String,
    added: Option<f64>,
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn yarixamp_library_call(
    handle: *mut Mutex<Library>,
    operation: *const c_char,
    data: *const u8,
    len: usize,
) -> Buffer {
    if handle.is_null() || operation.is_null() {
        return Buffer::default();
    }
    let handle = unsafe { &*handle };
    let op = unsafe { CStr::from_ptr(operation) }.to_bytes();
    unsafe {
        transform(data, len, |bytes| {
            let mut lib = handle.lock().ok()?;
            match op {
                b"load" => return serde_json::to_vec(&lib.load().ok()?).ok(),
                b"save" => lib.save(&serde_json::from_slice(bytes).ok()?).ok()?,
                b"replace" => {
                    let r: Replacement = serde_json::from_slice(bytes).ok()?;
                    lib.replace_stations(&r.provider, r.updated, &r.stations)
                        .ok()?;
                }
                b"error" => {
                    let [provider, message]: [String; 2] = serde_json::from_slice(bytes).ok()?;
                    lib.record_error(&provider, &message).ok()?;
                }
                b"meta" => {
                    return serde_json::to_vec(
                        &lib.source(&serde_json::from_slice::<String>(bytes).ok()?)
                            .ok()?,
                    )
                    .ok();
                }
                b"languages" => {
                    return serde_json::to_vec(
                        &lib.has_languages(&serde_json::from_slice::<String>(bytes).ok()?)
                            .ok()?,
                    )
                    .ok();
                }
                b"query" => {
                    return serde_json::to_vec(
                        &lib.stations(serde_json::from_slice(bytes).ok()?).ok()?,
                    )
                    .ok();
                }
                b"genres" => {
                    return serde_json::to_vec(
                        &lib.genres(&serde_json::from_slice::<Vec<_>>(bytes).ok()?)
                            .ok()?,
                    )
                    .ok();
                }
                b"favorites" => return serde_json::to_vec(&lib.favorites().ok()?).ok(),
                b"favorite" => {
                    let f: Favorite = serde_json::from_slice(bytes).ok()?;
                    lib.set_favorite(&f.provider, &f.station, f.added).ok()?;
                }
                _ => return None,
            }
            Some(b"true".to_vec())
        })
    }
}

#[cfg(unix)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn yarixamp_metadata(fd: i32, cover: *mut Buffer) -> Buffer {
    unsafe {
        read_file(fd, |file| {
            let mut meta = crate::metadata::read_for_playback(file, !cover.is_null())?;
            if !cover.is_null() && !meta.cover.is_empty() {
                *cover = Buffer::from_bytes(std::mem::take(&mut meta.cover));
            }
            Some(meta)
        })
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn yarixamp_bookmarks(data: *const u8, len: usize) -> Buffer {
    #[derive(serde::Deserialize)]
    struct Request {
        items: Vec<crate::bookmarks::Bookmark>,
        edit: crate::bookmarks::Edit,
    }
    unsafe {
        transform(data, len, |bytes| {
            let Request { mut items, edit } = serde_json::from_slice(bytes).ok()?;
            edit.apply(&mut items);
            serde_json::to_vec(&items).ok()
        })
    }
}

use crate::audio::dsp::{Controls, Processor};
#[unsafe(no_mangle)]
pub extern "C" fn yarixamp_controls_new() -> *mut Controls {
    Box::into_raw(Box::default())
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn yarixamp_controls_free(ptr: *mut Controls) {
    if !ptr.is_null() {
        unsafe { drop(Box::from_raw(ptr)) }
    }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn yarixamp_control(ptr: *const Controls, index: u32, value: f32) {
    if let Some(state) = unsafe { ptr.as_ref() } {
        state.set(index as usize, value)
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn yarixamp_processor_new(rate: u32, channels: u32) -> *mut Processor {
    Processor::new(rate, channels as usize)
        .map(|s| Box::into_raw(Box::new(s)))
        .unwrap_or_default()
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn yarixamp_processor_free(ptr: *mut Processor) {
    if !ptr.is_null() {
        unsafe { drop(Box::from_raw(ptr)) }
    }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn yarixamp_process(
    ptr: *mut Processor,
    controls: *const Controls,
    planes: *mut *mut f32,
    channels: u32,
    frames: u32,
    reset: bool,
) {
    if planes.is_null() || channels > 8 || frames > 65536 {
        return;
    }
    let (Some(dsp), Some(params)) = (unsafe { ptr.as_mut() }, unsafe { controls.as_ref() }) else {
        return;
    };
    if reset {
        dsp.reset()
    }
    dsp.update(params);
    for ch in 0..channels as usize {
        let plane = unsafe { *planes.add(ch) };
        if !plane.is_null() {
            dsp.process(ch, unsafe {
                std::slice::from_raw_parts_mut(plane, frames as usize)
            })
        }
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn yarixamp_eq_builtins() -> Buffer {
    use crate::audio::presets::{BUILTINS, builtin};
    unsafe {
        transform(std::ptr::null(), 0, |_| {
            serde_json::to_vec(&BUILTINS.map(builtin)).ok()
        })
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn yarixamp_plugin_capabilities() -> Buffer {
    Buffer::from_bytes(serde_json::to_vec(&*crate::plugins::CAPABILITIES).unwrap())
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn yarixamp_plugin_general(data: *const u8, len: usize) -> Buffer {
    unsafe {
        transform(data, len, |bytes| {
            serde_json::to_vec(&crate::plugins::parse(bytes)?).ok()
        })
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn yarixamp_eq_load(data: *const u8, len: usize) -> Buffer {
    unsafe {
        transform(data, len, |bytes| {
            serde_json::to_vec(&crate::audio::presets::decode(bytes)?).ok()
        })
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn yarixamp_eq_save(data: *const u8, len: usize) -> Buffer {
    use crate::audio::presets::{Preset, encode};
    unsafe {
        transform(data, len, |bytes| {
            encode(&serde_json::from_slice::<Vec<Preset>>(bytes).ok()?)
        })
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn yarixamp_eq_users(
    path: *const c_char,
    data: *const u8,
    len: usize,
) -> Buffer {
    use crate::audio::presets::{Edit, edit_users, users};
    unsafe {
        transform(data, len, |bytes| {
            let path = input_path(path)?;
            let list = if bytes.is_empty() {
                users(&path)
            } else {
                edit_users(&path, Edit::Save(serde_json::from_slice(bytes).ok()?))
            }
            .ok()?;
            serde_json::to_vec(&list).ok()
        })
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn yarixamp_eq_genre(
    genre: *const c_char,
    data: *const u8,
    len: usize,
) -> Buffer {
    use crate::audio::presets::{Preset, for_genre};
    unsafe {
        transform(data, len, |bytes| {
            if genre.is_null() {
                return None;
            }
            let users: Vec<Preset> = serde_json::from_slice(bytes).ok()?;
            serde_json::to_vec(&for_genre(CStr::from_ptr(genre).to_str().ok()?, &users)?).ok()
        })
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn yarixamp_hls(
    base: *const c_char,
    data: *const u8,
    len: usize,
    next: i64,
) -> Buffer {
    unsafe {
        transform(data, len, |bytes| {
            if base.is_null() {
                return None;
            }
            let base = url::Url::parse(CStr::from_ptr(base).to_str().ok()?).ok()?;
            serde_json::to_vec(&crate::hls::parse(
                std::str::from_utf8(bytes).ok()?,
                &base,
                next.try_into().ok(),
            )?)
            .ok()
        })
    }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn yarixamp_hls_audio(data: *const u8, len: usize, aac: *mut bool) -> Buffer {
    unsafe {
        transform(data, len, |bytes| {
            if aac.is_null() {
                return None;
            }
            let (kind, out) = crate::hls::audio(bytes)?;
            *aac = kind;
            Some(out)
        })
    }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn yarixamp_stations(
    provider: *const c_char,
    source: *const c_char,
    data: *const u8,
    len: usize,
    limit: usize,
) -> Buffer {
    unsafe {
        transform(data, len, |bytes| {
            if provider.is_null() || source.is_null() {
                return None;
            }
            let id = CStr::from_ptr(provider).to_str().ok()?;
            let src = CStr::from_ptr(source).to_str().ok()?;
            if data.is_null() {
                return serde_json::to_vec(&crate::directory::urls(id, src, limit)).ok();
            }
            serde_json::to_vec(&crate::directory::parse(
                id,
                &url::Url::parse(src).ok()?,
                bytes,
                limit,
            )?)
            .ok()
        })
    }
}

#[cfg(target_os = "macos")]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn yarixamp_folder_art(path: *const std::ffi::c_char) -> Buffer {
    std::panic::catch_unwind(|| crate::tag_edit::folder_art(&unsafe { input_path(path) }?))
        .ok()
        .flatten()
        .map(Buffer::from_bytes)
        .unwrap_or_default()
}

#[cfg(target_os = "macos")]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn yarixamp_save_mp3(
    path: *const std::ffi::c_char,
    data: *const u8,
    len: usize,
    art: *const u8,
    size: usize,
) -> Buffer {
    if size > 16 << 20 || (size > 0 && art.is_null()) || len > 2 << 20 {
        return Buffer::default();
    }
    unsafe {
        transform(data, len, |bytes| {
            let mut edit: crate::tag_edit::Legacy = serde_json::from_slice(bytes).ok()?;
            edit.artwork = Some(if size == 0 {
                vec![]
            } else {
                std::slice::from_raw_parts(art, size).to_vec()
            });
            Some(match edit.save(&input_path(path)?) {
                Ok(()) => b"OK".to_vec(),
                Err(e) => e.to_string().into_bytes(),
            })
        })
    }
}
