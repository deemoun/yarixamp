#![no_std]

#[panic_handler]
fn panic(_: &core::panic::PanicInfo<'_>) -> ! {
    core::arch::wasm32::unreachable()
}

// Retain the user's adjustments and leave headroom for the bass boost.
#[unsafe(no_mangle)]
pub extern "C" fn yarix_eq_v1(band: i32, db: f32) -> f32 {
    let delta = match band {
        0 => -2.0,
        1 | 2 => 2.0,
        3 => 1.0,
        9 | 10 => -1.0,
        _ => 0.0,
    };
    (db + delta).clamp(-12.0, 12.0)
}
