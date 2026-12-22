//! CoreAudio HAL output ownership and routing. The host retains the graph and change listeners.
use std::ffi::c_void;

#[repr(C)]
struct Address {
    selector: u32,
    scope: u32,
    element: u32,
}
const fn global(selector: [u8; 4]) -> Address {
    Address {
        selector: u32::from_be_bytes(selector),
        scope: u32::from_be_bytes(*b"glob"),
        element: 0,
    }
}
const SYSTEM: u32 = 1;
const CURRENT_DEVICE: u32 = 2000;
const STREAM_FORMAT: u32 = 8;
const RENDER_CALLBACK: u32 = 23;
const INPUT_SCOPE: u32 = 1;
#[link(name = "CoreAudio", kind = "framework")]
unsafe extern "C" {
    fn AudioObjectGetPropertyData(
        obj: u32,
        key: &Address,
        qsize: u32,
        q: *const c_void,
        size: &mut u32,
        value: *mut c_void,
    ) -> i32;
    fn AudioObjectGetPropertyDataSize(
        obj: u32,
        key: &Address,
        qsize: u32,
        q: *const c_void,
        size: &mut u32,
    ) -> i32;
}
#[link(name = "AudioToolbox", kind = "framework")]
unsafe extern "C" {
    fn AudioUnitGetProperty(
        unit: *mut c_void,
        id: u32,
        scope: u32,
        element: u32,
        value: &mut u32,
        size: &mut u32,
    ) -> i32;
    fn AudioUnitSetProperty(
        unit: *mut c_void,
        id: u32,
        scope: u32,
        element: u32,
        value: *const c_void,
        size: u32,
    ) -> i32;
}
#[unsafe(no_mangle)]
pub extern "C" fn yarixamp_default_output() -> u32 {
    let mut id = 0u32;
    let mut size = 4;
    let status = unsafe {
        AudioObjectGetPropertyData(
            SYSTEM,
            &global(*b"dOut"),
            0,
            std::ptr::null(),
            &mut size,
            (&raw mut id).cast(),
        )
    };
    if status == 0 && size == 4 { id } else { 0 }
}
/// # Safety
/// Pass null to query capacity or a writable array of capacity device IDs.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn yarixamp_devices(ids: *mut u32, capacity: u32) -> u32 {
    let key = global(*b"dev#");
    let mut size = capacity.saturating_mul(4);
    let status = unsafe {
        if ids.is_null() {
            AudioObjectGetPropertyDataSize(SYSTEM, &key, 0, std::ptr::null(), &mut size)
        } else {
            AudioObjectGetPropertyData(SYSTEM, &key, 0, std::ptr::null(), &mut size, ids.cast())
        }
    };
    if status == 0 { size / 4 } else { 0 }
}
/// # Safety
/// The host must hold a live HAL output unit for this call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn yarixamp_route(
    unit: *mut c_void,
    requested: u32,
    force: bool,
    changed: *mut bool,
) -> i32 {
    if unit.is_null() || changed.is_null() {
        return -50;
    }
    let id = if requested == 0 {
        yarixamp_default_output()
    } else {
        requested
    };
    if id == 0 {
        return -50;
    }
    let mut current = 0;
    let mut size = 4;
    unsafe {
        *changed = AudioUnitGetProperty(unit, CURRENT_DEVICE, 0, 0, &mut current, &mut size) != 0
            || current != id;
        if force || *changed {
            AudioUnitSetProperty(unit, CURRENT_DEVICE, 0, 0, (&raw const id).cast(), 4)
        } else {
            0
        }
    }
}

// The HAL pulls the graph directly. The caller keeps the render context alive until close.
#[repr(C)]
struct Component {
    kind: u32,
    subtype: u32,
    manufacturer: u32,
    flags: u32,
    mask: u32,
}
#[repr(C)]
struct Callback {
    render: *const c_void,
    context: *mut c_void,
}
unsafe extern "C" {
    fn AudioComponentFindNext(previous: *mut c_void, description: &Component) -> *mut c_void;
    fn AudioComponentInstanceNew(component: *mut c_void, unit: &mut *mut c_void) -> i32;
    fn AudioComponentInstanceDispose(unit: *mut c_void) -> i32;
    fn AudioUnitInitialize(unit: *mut c_void) -> i32;
    fn AudioUnitUninitialize(unit: *mut c_void) -> i32;
    fn AudioOutputUnitStart(unit: *mut c_void) -> i32;
    fn AudioOutputUnitStop(unit: *mut c_void) -> i32;
}

/// # Safety
/// Provide a valid stereo ASBD and HAL render callback with a live context until close.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn yarixamp_output_open(
    id: u32,
    format: *const c_void,
    format_size: u32,
    render: *const c_void,
    context: *mut c_void,
) -> *mut c_void {
    let null = std::ptr::null_mut();
    if format.is_null() || render.is_null() || context.is_null() {
        return null;
    }
    let desc = Component {
        kind: u32::from_be_bytes(*b"auou"),
        subtype: u32::from_be_bytes(*b"ahal"),
        manufacturer: u32::from_be_bytes(*b"appl"),
        flags: 0,
        mask: 0,
    };
    let mut unit = null;
    let callback = Callback { render, context };
    let mut changed = false;
    unsafe {
        let component = AudioComponentFindNext(null, &desc);
        if component.is_null() || AudioComponentInstanceNew(component, &mut unit) != 0 {
            return null;
        }
        if yarixamp_route(unit, id, true, &mut changed) != 0
            || AudioUnitSetProperty(unit, STREAM_FORMAT, INPUT_SCOPE, 0, format, format_size) != 0
            || AudioUnitSetProperty(
                unit,
                RENDER_CALLBACK,
                INPUT_SCOPE,
                0,
                (&raw const callback).cast(),
                size_of::<Callback>() as u32,
            ) != 0
            || AudioUnitInitialize(unit) != 0
        {
            AudioComponentInstanceDispose(unit);
            return null;
        }
    }
    unit
}
/// # Safety
/// Use only a live handle returned by output_open on the control thread.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn yarixamp_output_run(unit: *mut c_void, start: bool) -> i32 {
    if unit.is_null() {
        return -50;
    }
    unsafe {
        if start {
            AudioOutputUnitStart(unit)
        } else {
            AudioOutputUnitStop(unit)
        }
    }
}
/// # Safety
/// Release a live output exactly once before releasing its render context.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn yarixamp_output_close(unit: *mut c_void) {
    if !unit.is_null() {
        unsafe {
            AudioOutputUnitStop(unit);
            AudioUnitUninitialize(unit);
            AudioComponentInstanceDispose(unit);
        }
    }
}
