// A single writer owns the mixer iterator. Only the control thread changes the USB route.
use super::*;
use std::{
    sync::{Arc, atomic::Ordering},
    thread,
};

pub(super) struct Device {
    vm: jni::JavaVM,
    object: GlobalRef,
}

impl Drop for Device {
    fn drop(&mut self) {
        if let Ok(mut env) = self.vm.attach_current_thread() {
            let _ = env.call_method(self.object.as_obj(), "close", "()V", &[]);
        }
    }
}

struct Writer {
    stop: Arc<AtomicBool>,
    writer: Option<thread::JoinHandle<()>>,
}

impl Drop for Writer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(thread) = self.writer.take() {
            let _ = thread.join();
        }
    }
}

impl Device {
    pub(super) fn open(env: &mut JNIEnv, context: JObject) -> Result<Self> {
        let object = env
            .call_static_method(
                "com/deemoun/yarixamp/UsbOutput",
                "open",
                "(Landroid/content/Context;)Lcom/deemoun/yarixamp/UsbOutput;",
                &[(&context).into()],
            )?
            .l()?;
        if object.is_null() {
            return Err("No bit-perfect USB route (Android 14+ required).".into());
        }
        Ok(Self {
            vm: env.get_java_vm()?,
            object: env.new_global_ref(object)?,
        })
    }

    pub(super) fn output(
        &self,
        env: &mut JNIEnv,
        format: yarixamp_core::playback::PcmFormat,
    ) -> Result<Output> {
        Output::android_usb(format, |mut source, failed| {
            let hz = format.1.get() as jint;
            let object = self.object.clone();
            if !env
                .call_method(object.as_obj(), "configure", "(I)Z", &[hz.into()])?
                .z()?
            {
                return Err(format!("Cannot switch USB stereo output to {hz} Hz.").into());
            }
            let stop = Arc::<AtomicBool>::default();
            let mut route = Writer {
                stop: stop.clone(),
                writer: None,
            };
            let vm = env.get_java_vm()?;
            route.writer = Some(thread::Builder::new().name("USB audio".into()).spawn(
                move || {
                    let result = (|| -> Result<()> {
                        let mut env = vm.attach_current_thread()?;
                        let mut pcm = [0.; 1024];
                        let samples = env.new_float_array(pcm.len() as jint)?;
                        while !stop.load(Ordering::Acquire) {
                            for value in &mut pcm {
                                *value = source.next().unwrap_or_default();
                            }
                            env.set_float_array_region(&samples, 0, &pcm)?;
                            if !env
                                .call_method(
                                    object.as_obj(),
                                    "write",
                                    "([F)Z",
                                    &[(&samples).into()],
                                )?
                                .z()?
                            {
                                return Err("USB route lost".into());
                            }
                        }
                        Ok(())
                    })();
                    if result.is_err() {
                        failed.store(true, Ordering::Release);
                    }
                },
            )?);
            Ok(Box::new(route))
        })
    }
}
