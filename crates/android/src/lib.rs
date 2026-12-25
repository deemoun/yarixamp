//! Android calls the player on a single serialized worker, never on its UI thread.
#![cfg(target_os = "android")]

use jni::{
    JNIEnv,
    objects::{GlobalRef, JFloatArray, JObject, JString},
    sys::{jboolean, jint},
};
use std::{
    cell::RefCell,
    os::fd::BorrowedFd,
    sync::{OnceLock, atomic::AtomicBool},
};
use yarixamp_core::playback::{MixerDeviceSink, Session, open_interactive_output};

struct Playback {
    session: Session,
    _sink: MixerDeviceSink,
}

thread_local! {
    static PLAYER: RefCell<Option<Playback>> = const { RefCell::new(None) };
}

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn open(env: &mut JNIEnv, context: JObject, fd: jint, extension: JString) -> Result<Playback> {
    static APP: OnceLock<GlobalRef> = OnceLock::new();
    let vm = env.get_java_vm()?;
    let app = env.new_global_ref(context)?;
    APP.get_or_init(|| {
        // CPAL needs the application context for process-wide AudioManager queries.
        unsafe {
            ndk_context::initialize_android_context(
                vm.get_java_vm_pointer().cast(),
                app.as_obj().as_raw().cast(),
            )
        };
        app
    });
    if fd < 0 {
        return Err("Invalid audio descriptor".into());
    }
    // Kotlin holds the ParcelFileDescriptor open through this call. Only Rust owns the duplicate.
    let file = unsafe { BorrowedFd::borrow_raw(fd) }.try_clone_to_owned()?;
    let ext: String = env.get_string(&extension)?.into();
    let mut session = Session::default();
    session.enable_scope();
    let track = session.prepare_file(file.into(), &ext)(&AtomicBool::new(false))?;
    let sink = open_interactive_output(None)?;
    session.set_output_channels(sink.config().channel_count());
    session.play_prepared(sink.mixer(), track, 0.)?;
    Ok(Playback {
        session,
        _sink: sink,
    })
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_deemoun_yarixamp_Native_open(
    mut env: JNIEnv,
    _: JObject,
    context: JObject,
    fd: jint,
    extension: JString,
) {
    PLAYER.with_borrow_mut(|player| {
        *player = None;
        match open(&mut env, context, fd, extension) {
            Ok(stream) => *player = Some(stream),
            Err(e) => {
                let _ = env.throw_new("java/io/IOException", e.to_string());
            }
        }
    });
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_deemoun_yarixamp_Native_pause(
    _: JNIEnv,
    _: JObject,
    paused: jboolean,
) {
    PLAYER.with_borrow_mut(|player| {
        if let Some(p) = player {
            if paused != 0 {
                p.session.player().pause();
            } else {
                p.session.player().play();
            }
            p.session.tick(0.);
        }
    });
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_deemoun_yarixamp_Native_seek(
    mut env: JNIEnv,
    _: JObject,
    millis: jint,
) {
    PLAYER.with_borrow_mut(|player| {
        if let Some(p) = player
            && let Err(e) = p.session.seek(f64::from(millis) / 1000.)
        {
            let _ = env.throw_new("java/io/IOException", e.to_string());
        }
    });
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_deemoun_yarixamp_Native_stop(_: JNIEnv, _: JObject) {
    PLAYER.with_borrow_mut(|player| *player = None);
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_deemoun_yarixamp_Native_poll(
    env: JNIEnv,
    _: JObject,
    snapshot: JFloatArray,
) -> jboolean {
    PLAYER.with_borrow_mut(|player| {
        let Some(p) = player else { return 0 };
        let session = &mut p.session;
        if session.tick(0.).is_some() {
            *player = None;
            return 0;
        }
        while session.player().poll_event().is_some() {}
        let mut data = [0.; 21];
        data[0] = session.position() as f32;
        data[1] = session.player().duration() as f32;
        data[2..].copy_from_slice(&session.spectrum());
        env.set_float_array_region(&snapshot, 0, &data).is_ok() as jboolean
    })
}
