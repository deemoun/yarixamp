//! Offline EQ actions. No WASI, host functions or persistent guest state.
use wasmi::{Config, EnforcedLimits, Engine, Linker, Module, Store, StoreLimitsBuilder};

pub const MAX_BYTES: usize = 64 * 1024;
pub const WARMTH: &[u8] = include_bytes!("../../../../plugins/wasm/warmth.wasm");

/// Run on a worker. The caller must confirm the full preview before applying it.
pub fn preview(bytes: &[u8], gains: [f32; 11]) -> Result<[f32; 11], &'static str> {
    if bytes.len() > MAX_BYTES || !bytes.starts_with(b"\0asm") {
        return Err("Choose a WebAssembly module up to 64 KiB.");
    }
    let mut config = Config::default();
    config
        .consume_fuel(true)
        .allow_start_fn(false)
        .enforced_limits(EnforcedLimits::strict())
        .set_max_recursion_depth(64)
        .set_max_stack_height(64 * 1024)
        .ignore_custom_sections(true);
    let engine = Engine::new(&config);
    let module =
        Module::new(&engine, bytes).map_err(|_| "Invalid or unsupported WebAssembly module.")?;
    if module.imports().next().is_some() {
        return Err("WebAssembly imports are disabled.");
    }
    let limits = StoreLimitsBuilder::new()
        .memory_size(2 << 20)
        .memories(1)
        .instances(1)
        .tables(1)
        .table_elements(1024)
        .trap_on_grow_failure(true)
        .build();
    let mut store = Store::new(&engine, limits);
    store.limiter(|s| s);
    store
        .set_fuel(100_000)
        .map_err(|_| "Cannot limit WebAssembly execution.")?;
    let instance = Linker::new(&engine)
        .instantiate_and_start(&mut store, &module)
        .map_err(|_| "WebAssembly instance exceeds limits.")?;
    let eq = instance
        .get_typed_func::<(i32, f32), f32>(&store, "yarix_eq_v1")
        .map_err(|_| "Missing yarix_eq_v1(i32, f32) -> f32.")?;
    let mut result = gains;
    for (band, db) in result.iter_mut().enumerate() {
        *db = eq
            .call(&mut store, (band as i32, *db))
            .map_err(|_| "WebAssembly trapped or exceeded its execution budget.")?;
        if !(-12.0..=12.0).contains(db) {
            return Err("Invalid EQ gain. Expected -12 to +12 dB.");
        }
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn portable_warmth() {
        let gains = preview(WARMTH, [0.; 11]).unwrap();
        assert_eq!(gains, [-2., 2., 2., 1., 0., 0., 0., 0., 0., -1., -1.]);
        assert_eq!(preview(WARMTH, [11.; 11]).unwrap()[1], 12.);
        assert!(preview(&[0; MAX_BYTES + 1], gains).is_err());
    }

    // Tiny binary fixtures keep the WAT compiler out of the runtime.
    fn module(extra: &[u8], code: &[u8]) -> Vec<u8> {
        let mut m = b"\0asm\x01\0\0\0\x01\x07\x01\x60\x02\x7f\x7d\x01\x7d\x03\x02\x01\0".to_vec();
        m.extend(extra);
        m.extend(b"\x07\x0f\x01\x0byarix_eq_v1\0\0");
        m.extend([10, code.len() as u8 + 4, 1, code.len() as u8 + 2, 0]);
        m.extend(code);
        m.push(11);
        m
    }

    #[test]
    fn rejects_unsafe_modules_and_invalid_results() {
        let run = |data: &[u8]| preview(data, [1.; 11]);
        let identity = b"\x20\x01";
        assert_eq!(run(&module(&[], identity)), Ok([1.; 11]));
        assert!(run(&module(b"\x05\x03\x01\0\x21", identity)).is_err());
        assert!(
            run(&module(&[], b"\x03\x40\x0c\0\x0b\x20\x01"))
                .unwrap_err()
                .contains("budget")
        );
        for value in [13_f32, -13., f32::NAN, f32::INFINITY] {
            let mut code = vec![0x43];
            code.extend(value.to_le_bytes());
            assert!(run(&module(&[], &code)).unwrap_err().contains("gain"));
        }
        let start =
            b"\0asm\x01\0\0\0\x01\x04\x01\x60\0\0\x03\x02\x01\0\x08\x01\0\x0a\x04\x01\x02\0\x0b";
        assert!(Module::new(&Engine::default(), start).is_ok());
        assert!(run(start).unwrap_err().contains("unsupported"));
        let import = b"\0asm\x01\0\0\0\x01\x04\x01\x60\0\0\x02\x0c\x01\x03env\x04open\0\0";
        assert!(run(import).unwrap_err().contains("imports"));
    }
}
