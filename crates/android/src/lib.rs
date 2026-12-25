//! Android calls the player on a single serialized worker, never on its UI thread.
#![cfg(target_os = "android")]

use jni::{
    JNIEnv,
    objects::{GlobalRef, JFloatArray, JLongArray, JObject, JString},
    sys::{jboolean, jint, jintArray, jstring},
};
use std::{
    cell::RefCell,
    os::fd::BorrowedFd,
    sync::{OnceLock, atomic::AtomicBool},
};
use yarixamp_core::{
    audio::presets,
    playback::{MixerDeviceSink, Session, open_interactive_output},
    queue::Queue,
    skin,
};

struct Playback {
    session: Session,
    _sink: MixerDeviceSink,
}

thread_local! {
    static MIX: RefCell<Option<[f32; 14]>> = const { RefCell::new(None) };
    static QUEUE: RefCell<Queue> = RefCell::new(Queue::default());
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
    apply_mix(&session);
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

fn apply_mix(session: &Session) {
    MIX.with_borrow(|mix| {
        let Some(values) = mix else { return };
        let player = session.player();
        player.set_volume(values[0]);
        player.set_balance(values[1]);
        player.set_preamp(values[3]);
        for (band, db) in values[4..].iter().enumerate() {
            player.set_eq_band(band, *db);
        }
        player.enable_eq(values[2] != 0.);
    });
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_deemoun_yarixamp_Native_mix(
    env: JNIEnv,
    _: JObject,
    values: JFloatArray,
) {
    let mut data = [0.; 14];
    if env.get_float_array_region(&values, 0, &mut data).is_err()
        || !data.iter().all(|v| v.is_finite())
    {
        return;
    }
    MIX.set(Some(data));
    PLAYER.with_borrow(|player| {
        if let Some(p) = player {
            apply_mix(&p.session)
        }
    });
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_deemoun_yarixamp_Native_preset(
    env: JNIEnv,
    _: JObject,
    index: jint,
    values: JFloatArray,
) -> jstring {
    let Some(&entry) = presets::BUILTINS.get(index as usize) else {
        return std::ptr::null_mut();
    };
    let preset = presets::builtin(entry);
    if env
        .set_float_array_region(&values, 0, &preset.gains())
        .is_err()
    {
        return std::ptr::null_mut();
    }
    env.new_string(preset.name)
        .map(JString::into_raw)
        .unwrap_or_default()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_deemoun_yarixamp_Native_sync(
    env: JNIEnv,
    _: JObject,
    ids: JLongArray,
    current: jint,
    shuffle: jboolean,
    repeat: jboolean,
    seed: i64,
) {
    let Ok(n) = env.get_array_length(&ids) else {
        return;
    };
    let mut rows = vec![0i64; n as usize];
    if env.get_long_array_region(&ids, 0, &mut rows).is_err() {
        return;
    }
    let keys: Vec<_> = rows.iter().map(|&id| (id as u128).to_le_bytes()).collect();
    QUEUE.with_borrow_mut(|q| {
        q.repeat = repeat != 0;
        q.sync(&keys, current as usize, shuffle != 0, false, seed as u64);
    });
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_deemoun_yarixamp_Native_step(
    _: JNIEnv,
    _: JObject,
    current: jint,
    back: jboolean,
    seed: i64,
) -> jint {
    QUEUE.with_borrow_mut(|q| {
        q.select(current as usize);
        q.advance(back != 0, 1., seed as u64)
            .map_or(-1, |i| i as jint)
    })
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_deemoun_yarixamp_Native_sprite(
    mut env: JNIEnv,
    _: JObject,
    name: JString,
) -> jintArray {
    static SKIN: OnceLock<Option<skin::Skin>> = OnceLock::new();
    static SPRITES: OnceLock<Vec<skin::sprites::Sprite>> = OnceLock::new();
    let mut read = || -> Option<jintArray> {
        let name: String = env.get_string(&name).ok()?.into();
        let s = SPRITES
            .get_or_init(skin::sprites::catalog)
            .iter()
            .find(|s| s.name == name)?;
        let skin = SKIN
            .get_or_init(|| skin::load_wsz(include_bytes!("../../../resources/Afterglow.wsz")))
            .as_ref()?;
        let image = skin.images.get(s.sheet)?;
        if s.x + s.width > image.width() || s.y + s.height > image.height() {
            return None;
        }
        let mut pixels = vec![s.width as i32, s.height as i32];
        for y in s.y..s.y + s.height {
            for x in s.x..s.x + s.width {
                let [r, g, b, a] = image.get_pixel(x, y).0;
                pixels.push(i32::from_be_bytes([a, r, g, b]));
            }
        }
        let result = env.new_int_array(pixels.len() as i32).ok()?;
        env.set_int_array_region(&result, 0, &pixels).ok()?;
        Some(result.into_raw())
    };
    read().unwrap_or_default()
}
