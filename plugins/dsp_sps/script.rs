use super::Preset;
use std::ffi::{CStr, CString, c_char, c_void};
type Handle = *mut c_void;

#[link(name = "eel2", kind = "static")]
unsafe extern "C" {
    fn NSEEL_init() -> i32;
    fn NSEEL_VM_alloc() -> Handle;
    fn NSEEL_VM_free(vm: Handle);
    fn NSEEL_VM_setramsize(vm: Handle, n: i32) -> i32;
    fn NSEEL_VM_regvar(vm: Handle, name: *const c_char) -> *mut f64;
    fn NSEEL_code_compile(vm: Handle, text: *const c_char, offset: i32) -> Handle;
    fn NSEEL_code_getcodeerror(vm: Handle) -> *const c_char;
    fn NSEEL_code_execute(code: Handle);
    fn NSEEL_code_free(code: Handle);
}
// Compilation and execution share one thread.
#[unsafe(no_mangle)]
extern "C" fn NSEEL_HOSTSTUB_EnterMutex() {}
#[unsafe(no_mangle)]
extern "C" fn NSEEL_HOSTSTUB_LeaveMutex() {}
pub fn init() {
    assert_eq!(unsafe { NSEEL_init() }, 0)
}

pub struct Script {
    vm: Handle,
    code: [Handle; 3],
    vars: [*mut f64; 12],
    pub error: Option<String>,
}
impl Drop for Script {
    fn drop(&mut self) {
        unsafe {
            for handle in self.code {
                if !handle.is_null() {
                    NSEEL_code_free(handle)
                }
            }
            NSEEL_VM_free(self.vm);
        }
    }
}
impl Script {
    pub fn compile(p: &Preset) -> Self {
        unsafe {
            let vm = NSEEL_VM_alloc();
            assert!(!vm.is_null());
            NSEEL_VM_setramsize(vm, 1 << 21);
            let vars = [
                c"spl0", c"spl1", c"nch", c"srate", c"slider1", c"slider2", c"slider3", c"slider4",
                c"trig1", c"trig2", c"trig3", c"trig4",
            ]
            .map(|name| NSEEL_VM_regvar(vm, name.as_ptr()));
            assert!(vars.iter().all(|v| !v.is_null()));
            let mut error = None;
            let code = std::array::from_fn(|i| {
                let text = CString::new(p.code[i].as_str()).unwrap();
                let h = NSEEL_code_compile(vm, text.as_ptr(), 0);
                let e = NSEEL_code_getcodeerror(vm);
                if !e.is_null() && error.is_none() {
                    error = Some(format!(
                        "{}: {}",
                        ["init", "per sample", "slider change"][i],
                        CStr::from_ptr(e).to_string_lossy()
                    ));
                }
                h
            });
            Self {
                vm,
                code,
                vars,
                error,
            }
        }
    }
    fn run(&mut self, i: usize) {
        if !self.code[i].is_null() {
            unsafe { NSEEL_code_execute(self.code[i]) }
        }
    }
    pub fn configure(&mut self, new: Option<(f64, usize)>, sliders: [i64; 4]) {
        unsafe {
            for (v, n) in self.vars[4..8].iter().zip(sliders) {
                **v = n as f64 / 1000.;
            }
            if let Some((rate, ch)) = new {
                *self.vars[2] = ch as f64;
                *self.vars[3] = rate;
                self.run(0);
            }
        }
        self.run(2);
    }
    pub fn trigger(&mut self, i: usize) {
        unsafe { *self.vars[8 + i] = 1. }
    }
    pub fn process(&mut self, f: &mut [f64]) {
        if f.len() > 2 {
            return;
        }
        unsafe {
            *self.vars[0] = f[0];
            *self.vars[1] = *f.last().unwrap();
            self.run(1);
            for (v, p) in f.iter_mut().zip(self.vars.iter()) {
                let x = **p;
                *v = if x.is_nan() { 0. } else { x.clamp(-1., 1.) };
            }
        }
    }
}
