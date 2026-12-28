// Immediate, current-user MSI actions. Windows Settings owns removal and consent.
use std::ptr::null;

#[link(name = "advapi32")]
unsafe extern "system" {
    fn RegOpenKeyExW(
        root: isize,
        key: *const u16,
        options: u32,
        access: u32,
        result: *mut isize,
    ) -> i32;
    fn RegCloseKey(key: isize) -> i32;
}

#[link(name = "msi")]
unsafe extern "system" {
    fn MsiSetPropertyW(session: u32, name: *const u16, value: *const u16) -> u32;
}

#[link(name = "shell32")]
unsafe extern "system" {
    fn ShellExecuteW(
        owner: isize,
        verb: *const u16,
        file: *const u16,
        args: *const u16,
        directory: *const u16,
        show: i32,
    ) -> isize;
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

fn removed() -> bool {
    const HKCU: isize = 0x80000001u32 as i32 as isize;
    const QUERY_VALUE_64: u32 = 0x0101;
    let path = wide(env!("YARIXAMP_INNO_KEY"));
    let mut key = 0;
    let status = unsafe { RegOpenKeyExW(HKCU, path.as_ptr(), 0, QUERY_VALUE_64, &mut key) };
    if status == 0 {
        unsafe { RegCloseKey(key) };
    }
    // A partial uninstall or access error must not count as removal.
    matches!(status, 2 | 3)
}

#[unsafe(no_mangle)]
pub extern "system" fn CheckRemoval(session: u32) -> u32 {
    let value = wide(if removed() { "1" } else { "" });
    unsafe { MsiSetPropertyW(session, wide("LegacyRemoved").as_ptr(), value.as_ptr()) }
}

#[unsafe(no_mangle)]
pub extern "system" fn OpenApps(session: u32) -> u32 {
    if !removed() {
        let uri = wide("ms-settings:appsfeatures");
        // The dialog also shows the manual Settings path if URI handling is unavailable.
        unsafe { ShellExecuteW(0, null(), uri.as_ptr(), null(), null(), 1) };
    }
    CheckRemoval(session)
}
