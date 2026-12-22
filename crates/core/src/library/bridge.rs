use super::{
    Query,
    scan::{self, Index},
};
use crate::ffi::{Buffer, json};
use std::ffi::{CStr, c_char, c_void};

unsafe fn string<'a>(ptr: *const c_char) -> Option<&'a str> {
    if ptr.is_null() {
        return None;
    }
    unsafe { CStr::from_ptr(ptr) }.to_str().ok()
}

#[unsafe(no_mangle)]
pub extern "C" fn yarixamp_index_new() -> *mut Index {
    Box::into_raw(Box::default())
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn yarixamp_index_free(index: *mut Index) {
    if !index.is_null() {
        unsafe { drop(Box::from_raw(index)) }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn yarixamp_index_upsert(
    index: *const Index,
    path: *const c_char,
    modified: f64,
    append: usize,
) -> usize {
    let (Some(index), Some(path)) = (unsafe { index.as_ref() }, unsafe { string(path) }) else {
        return usize::MAX;
    };
    index.upsert(path, modified.is_finite().then_some(modified), append)
}

#[unsafe(no_mangle)]
pub extern "C" fn yarixamp_scan_batch() -> usize {
    scan::BATCH_SIZE
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn yarixamp_scan(
    index: *const Index,
    root: *const c_char,
    extensions: *const c_char,
    context: *const c_void,
    cancelled: extern "C" fn() -> bool,
    receive: extern "C" fn(*const c_void, Buffer) -> bool,
) -> bool {
    std::panic::catch_unwind(|| {
        let index = unsafe { index.as_ref() }?;
        let root = unsafe { string(root) }?;
        let extensions = serde_json::from_str(unsafe { string(extensions) }?).ok()?;
        scan::scan(
            root.as_ref(),
            &extensions,
            index,
            || cancelled(),
            |batch| receive(context, json(batch)),
        )
        .ok()
    })
    .ok()
    .flatten()
    .is_some()
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn yarixamp_query(
    text: *const c_char,
    search: bool,
    error: *mut Buffer,
) -> *mut Query {
    std::panic::catch_unwind(|| {
        let text = unsafe { string(text) }?;
        let q = if search {
            Query::search(text)
        } else {
            match Query::parse(text) {
                Ok(query) => query,
                Err(message) => {
                    if !error.is_null() {
                        unsafe { *error = json(message) }
                    }
                    return None;
                }
            }
        };
        Some(Box::into_raw(Box::new(q)))
    })
    .ok()
    .flatten()
    .unwrap_or_default()
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn yarixamp_query_free(query: *mut Query) {
    if !query.is_null() {
        unsafe { drop(Box::from_raw(query)) }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn yarixamp_matches(
    query: *const Query,
    filename: *const c_char,
    artist: *const c_char,
    title: *const c_char,
    album: *const c_char,
    genre: *const c_char,
    year: *const c_char,
    comment: *const c_char,
    length: f64,
    track: i64,
    video: bool,
) -> bool {
    let Some(query) = (unsafe { query.as_ref() }) else {
        return false;
    };
    std::panic::catch_unwind(|| {
        query.test(
            |key| {
                let ptr = match key {
                    "ARTIST" => artist,
                    "TITLE" => title,
                    "ALBUM" => album,
                    "GENRE" => genre,
                    "YEAR" => year,
                    "COMMENT" => comment,
                    _ => filename,
                };
                unsafe { string(ptr) }.unwrap_or_default()
            },
            length,
            track,
            video,
        )
    })
    .unwrap_or(false)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn yarixamp_missing_file(path: *const c_char) -> bool {
    unsafe { string(path) }.is_some_and(|p| scan::missing(p.as_ref()))
}
