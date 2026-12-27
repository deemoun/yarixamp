use super::*;
use std::ffi::{CString, c_void};

unsafe extern "C" {
    fn yarix_acquire(uid: *const std::ffi::c_char, exclusive: bool) -> *mut c_void;
    fn yarix_set_rate(lease: *mut c_void, rate: u32) -> bool;
    fn yarix_rate_valid(lease: *mut c_void) -> bool;
    fn yarix_release(lease: *mut c_void);
}

pub(super) struct Lease {
    raw: *mut c_void,
    device: cpal::Device,
    checked: std::cell::Cell<std::time::Instant>,
}
impl Lease {
    pub fn acquire(device: cpal::Device, exclusive: bool) -> Result<Self> {
        let uid = CString::new(device.id()?.1)?;
        let lease = unsafe { yarix_acquire(uid.as_ptr(), exclusive) };
        if lease.is_null() {
            return Err(format!(
                "Core Audio: cannot acquire{}",
                if exclusive {
                    " exclusive stereo output"
                } else {
                    " output"
                }
            )
            .into());
        }
        Ok(Self {
            raw: lease,
            device,
            checked: std::cell::Cell::new(std::time::Instant::now()),
        })
    }
    pub fn start(self, rate: SampleRate, channels: ChannelCount) -> Result<Output> {
        if !unsafe { yarix_set_rate(self.raw, rate.get()) } {
            return Err(format!("Core Audio: cannot switch to {rate} Hz").into());
        }
        let builder = DeviceSinkBuilder::default()
            .with_device(self.device.clone())
            .with_channels(channels)
            .with_sample_rate(rate);
        let mut output = Output::from_builder(builder, rate)?;
        output.lease = Some(self);
        Ok(output)
    }

    pub fn valid(&self) -> bool {
        if self.checked.get().elapsed() < Duration::from_millis(250) {
            return true;
        }
        self.checked.set(std::time::Instant::now());
        unsafe { yarix_rate_valid(self.raw) }
    }
}
impl Drop for Lease {
    fn drop(&mut self) {
        unsafe { yarix_release(self.raw) }
    }
}
