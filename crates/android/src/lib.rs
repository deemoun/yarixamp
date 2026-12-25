//! Android calls the player on a single serialized worker, never on its UI thread.
#![cfg(target_os = "android")]

use jni::{
    JNIEnv,
    objects::{GlobalRef, JByteArray, JFloatArray, JLongArray, JObject, JString},
    sys::{jboolean, jint, jintArray, jstring},
};
use std::{
    cell::RefCell,
    os::fd::BorrowedFd,
    sync::{OnceLock, RwLock, atomic::AtomicBool},
};
use yarixamp_core::{
    audio::presets,
    live,
    playback::{MixerDeviceSink, Session, open_interactive_output},
    queue::Queue,
    skin,
};

struct Playback {
    session: Session,
    _sink: MixerDeviceSink,
}

thread_local! {
    static RADIO: RefCell<Option<live::Tuner>> = const { RefCell::new(None) };
    static MIX: RefCell<Option<[f32; 19]>> = const { RefCell::new(None) };
    static QUEUE: RefCell<Queue> = RefCell::new(Queue::default());
    static PLAYER: RefCell<Option<Playback>> = const { RefCell::new(None) };
}

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn initialize(env: &JNIEnv, context: JObject) -> Result<()> {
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
    Ok(())
}

fn open(
    env: &mut JNIEnv,
    context: JObject,
    fd: jint,
    extension: JString,
    resume_ms: jint,
) -> Result<Playback> {
    initialize(env, context)?;
    if fd < 0 {
        return Err("Invalid audio descriptor".into());
    }
    // Kotlin holds the ParcelFileDescriptor open through this call. Only Rust owns the duplicate.
    let file = unsafe { BorrowedFd::borrow_raw(fd) }.try_clone_to_owned()?;
    let ext: String = env.get_string(&extension)?.into();
    let mut session = Session::default();
    session.enable_scope();
    apply_mix(&session);
    let position = std::time::Duration::from_millis(resume_ms.max(0) as u64);
    let track = session.prepare_file_at(file.into(), position, &ext)(&AtomicBool::new(false))?;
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
    resume_ms: jint,
) {
    PLAYER.with_borrow_mut(|player| {
        *player = None;
        RADIO.set(None);
        match open(&mut env, context, fd, extension, resume_ms) {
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
    RADIO.set(None);
    PLAYER.set(None);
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
        for (band, db) in values[4..14].iter().enumerate() {
            player.set_eq_band(band, *db);
        }
        player.enable_eq(values[2] != 0.);
        player.set_speed(values[14], values[15]);
        player.set_reverb(values[16], values[17] as u32);
        player.set_lfe_mix(values[18]);
    });
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_deemoun_yarixamp_Native_mix(
    env: JNIEnv,
    _: JObject,
    values: JFloatArray,
) {
    let mut data = [0.; 19];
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
    let mut read = || -> Option<jintArray> {
        let name: String = env.get_string(&name).ok()?.into();
        let selected = SKIN.read().ok()?;
        pixels(&env, selected.as_ref(), &name)
    };
    read().unwrap_or_default()
}

fn pixels(env: &JNIEnv, selected: Option<&skin::Skin>, name: &str) -> Option<jintArray> {
    static BASE: OnceLock<Option<skin::Skin>> = OnceLock::new();
    static SPRITES: OnceLock<Vec<skin::sprites::Sprite>> = OnceLock::new();
    let s = SPRITES
        .get_or_init(skin::sprites::catalog)
        .iter()
        .find(|s| s.name == name)?;
    let base = BASE
        .get_or_init(|| skin::load_wsz(include_bytes!("../../../resources/Afterglow.wsz")))
        .as_ref()?;
    let image = selected
        .and_then(|skin| skin.images.get(s.sheet))
        .filter(|image| s.x + s.width <= image.width() && s.y + s.height <= image.height())
        .or_else(|| base.images.get(s.sheet))?;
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
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_deemoun_yarixamp_Native_walPreview(
    env: JNIEnv,
    _: JObject,
    archive: JByteArray,
) -> jintArray {
    let preview = || -> Option<jintArray> {
        if env.get_array_length(&archive).ok()? > 8 << 20 {
            return None;
        }
        let skin = skin::load_wal(&env.convert_byte_array(&archive).ok()?)?;
        pixels(&env, Some(&skin), "MAIN_BG")
    };
    preview().unwrap_or_default()
}

static SKIN: RwLock<Option<skin::Skin>> = RwLock::new(None);

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_deemoun_yarixamp_Native_skin(
    env: JNIEnv,
    _: JObject,
    archive: JByteArray,
    modern: jboolean,
) -> jboolean {
    let Ok(size) = env.get_array_length(&archive) else {
        return 0;
    };
    if size > 8 << 20 {
        return 0;
    }
    let next = if size == 0 {
        None
    } else {
        let Ok(bytes) = env.convert_byte_array(&archive) else {
            return 0;
        };
        let skin = if modern != 0 {
            skin::load_wal(&bytes)
        } else {
            skin::load_wsz(&bytes)
        };
        if !skin
            .as_ref()
            .and_then(|s| s.images.get("MAIN"))
            .is_some_and(|i| i.width() >= 275 && i.height() >= 116)
        {
            return 0;
        }
        skin
    };
    let Ok(mut selected) = SKIN.write() else {
        return 0;
    };
    *selected = next;
    1
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_deemoun_yarixamp_Native_tune(
    mut env: JNIEnv,
    _: JObject,
    context: JObject,
    address: JString,
) {
    let start = || -> Result<()> {
        initialize(&env, context)?;
        let raw: String = env.get_string(&address)?.into();
        live::address(&raw)?;
        RADIO.set(Some(live::Tuner::start(&raw)));
        Ok(())
    };
    if let Err(e) = start() {
        let _ = env.throw_new("java/io/IOException", e.to_string());
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_deemoun_yarixamp_Native_ready(
    mut env: JNIEnv,
    _: JObject,
) -> jboolean {
    let result = RADIO.with_borrow_mut(|tuner| -> Result<bool> {
        let Some(source) = tuner.as_mut().ok_or("Station stopped")?.poll()? else {
            return Ok(false);
        };
        let mut session = Session::default();
        session.enable_scope();
        apply_mix(&session);
        let sink = open_interactive_output(None)?;
        session.set_output_channels(sink.config().channel_count());
        session.load(sink.mixer(), source, true, 0.)?;
        PLAYER.set(Some(Playback {
            session,
            _sink: sink,
        }));
        Ok(true)
    });
    match result {
        Ok(ready) => ready as jboolean,
        Err(e) => {
            let _ = env.throw_new("java/io/IOException", e.to_string());
            0
        }
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_deemoun_yarixamp_Native_nowPlaying(
    env: JNIEnv,
    _: JObject,
) -> jstring {
    RADIO
        .with_borrow(|tuner| {
            let info = tuner.as_ref()?.info();
            let title = if info.title.is_empty() {
                info.station
            } else {
                info.title
            };
            env.new_string(title).ok().map(JString::into_raw)
        })
        .unwrap_or_default()
}
