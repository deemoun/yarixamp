//! Android calls the player on a single serialized worker, never on its UI thread.
#![cfg(target_os = "android")]

mod usb;
use jni::{
    JNIEnv,
    objects::{
        GlobalRef, JByteArray, JFloatArray, JIntArray, JLongArray, JObject, JObjectArray, JString,
    },
    sys::{jboolean, jint, jintArray, jobjectArray, jstring},
};
use std::{
    cell::RefCell,
    os::fd::BorrowedFd,
    sync::{OnceLock, RwLock, atomic::AtomicBool},
};
use yarixamp_core::{
    audio::presets,
    live,
    playback::{Output, OutputMode, PreparedTrack, Session, replaygain::tagged_gain},
    playlist::{self, Format},
    queue::Queue,
    skin,
};

struct Playback {
    session: Session,
    sink: Output,
    // Drop the sink first to join its writer before releasing the device.
    usb: Option<usb::Device>,
    next: Option<Next>,
}

impl Playback {
    fn switch_usb(mut self, env: &mut JNIEnv, track: PreparedTrack) -> Result<Self> {
        let device = self.usb.as_ref().ok_or("Missing USB output")?;
        if self.sink.failed() {
            return Err("USB output lost".into());
        }
        let format = track.format();
        if self.sink.rate() != format.1 {
            self.session.finish_direct_skip();
            drop(self.sink);
            self.sink = device.output(env, format)?;
        }
        self.session.play_prepared(self.sink.mixer(), track, 0.)?;
        self.next = None;
        Ok(self)
    }
}

struct Next {
    index: jint,
    prepared: Option<PreparedTrack>,
    overlap: f64,
}

thread_local! {
    static RADIO: RefCell<Option<live::Tuner>> = const { RefCell::new(None) };
    static MIX: RefCell<Option<[f32; 19]>> = const { RefCell::new(None) };
    static REPEAT_ONE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static QUEUE: RefCell<Queue> = RefCell::new(Queue::default());
    static PLAYER: RefCell<Option<Playback>> = const { RefCell::new(None) };
}

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn initialize(env: &JNIEnv, context: &JObject) -> Result<()> {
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

fn prepare(
    env: &mut JNIEnv,
    session: &Session,
    fd: jint,
    extension: JString,
    resume_ms: jint,
    gain: jint,
    range: (f64, f64),
) -> Result<PreparedTrack> {
    if fd < 0 {
        return Err("Invalid audio descriptor".into());
    }
    // Kotlin owns the descriptor until this call returns.
    let mut file = std::fs::File::from(unsafe { BorrowedFd::borrow_raw(fd) }.try_clone_to_owned()?);
    let ext: String = env.get_string(&extension)?.into();
    let db = if gain == 0 {
        None
    } else {
        tagged_gain(&mut file, gain == 2)
    };
    let position = std::time::Duration::from_millis(resume_ms.max(0) as u64);
    let start = std::time::Duration::try_from_secs_f64(range.0)?;
    let end = (range.1 != -1.)
        .then(|| std::time::Duration::try_from_secs_f64(range.1))
        .transpose()?;
    let track =
        session.prepare_file_range(file, position, &ext, start, end)(&AtomicBool::new(false))?;
    if let Some(db) = db {
        track.set_gain_db(db);
    }
    Ok(track)
}

fn cancel_next() {
    PLAYER.with_borrow_mut(|player| {
        if let Some(p) = player {
            p.next = None;
            p.session.cancel_preload();
        }
    });
}

fn successor(q: &Queue) -> Option<usize> {
    if REPEAT_ONE.get() {
        q.current()
    } else {
        q.peek()
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_deemoun_yarixamp_Native_peek(
    _: JNIEnv,
    _: JObject,
    current: jint,
) -> jint {
    QUEUE.with_borrow_mut(|q| {
        q.select(current as usize);
        successor(q).map_or(-1, |i| i as jint)
    })
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_deemoun_yarixamp_Native_preload(
    mut env: JNIEnv,
    _: JObject,
    index: jint,
    fd: jint,
    extension: JString,
    gain: jint,
    seconds: jint,
    start: f64,
    end: f64,
) -> jboolean {
    PLAYER.with_borrow_mut(|player| {
        let Some(p) = player else { return 0 };
        if p.next.is_some() || index < 0 || QUEUE.with_borrow(successor) != Some(index as usize) {
            return 0;
        }
        let gain = if p.usb.is_some() { 0 } else { gain };
        let Ok(track) = prepare(&mut env, &p.session, fd, extension, 0, gain, (start, end)) else {
            return 0;
        };
        let overlap = if p.usb.is_some() {
            0.
        } else {
            f64::from(seconds.clamp(0, 12))
        };
        let prepared = if p.usb.is_some() {
            Some(track)
        } else if overlap == 0. || p.session.player().duration() <= 2. * overlap {
            p.session.append_file(track)
        } else {
            Some(track)
        };
        p.next = Some(Next {
            index,
            prepared,
            overlap,
        });
        1
    })
}

fn mode_for(mode: jint) -> Result<OutputMode> {
    match mode {
        0 => Ok(OutputMode::System),
        1 => Ok(OutputMode::Follow),
        _ => Err("Output: Select System or Match track rate for radio.".into()),
    }
}

fn open(
    env: &mut JNIEnv,
    context: JObject,
    fd: jint,
    extension: JString,
    resume_ms: jint,
    (gain, mode): (jint, jint),
    range: (f64, f64),
) -> Result<Playback> {
    initialize(env, &context)?;
    let strict = mode == 2;
    let mut session = Session::default();
    session.enable_scope();
    apply_mix(&session);
    session.set_bit_perfect(strict);
    if strict && session.player().volume() != 1. {
        return Err("Output: Lower DAC volume first, then set player volume to 100%.".into());
    }
    let track = prepare(
        env,
        &session,
        fd,
        extension,
        resume_ms,
        if strict { 0 } else { gain },
        range,
    )?;
    let format = track.format();
    let usb = strict
        .then(|| usb::Device::open(env, context))
        .transpose()
        .map_err(|e| format!("Output: {e}"))?;
    let sink = if let Some(device) = &usb {
        device.output(env, format)
    } else {
        Output::for_track(None, mode_for(mode)?, format)
    }
    .map_err(|e| format!("Output: {e}"))?;
    session.set_output_channels(sink.channels());
    session.play_prepared(sink.mixer(), track, 0.)?;
    Ok(Playback {
        usb,
        session,
        sink,
        next: None,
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
    gain: jint,
    start: f64,
    end: f64,
    mode: jint,
) {
    PLAYER.with_borrow_mut(|player| {
        RADIO.set(None);
        let result = if let Some(previous) = player.take().filter(|p| mode == 2 && p.usb.is_some())
        {
            prepare(
                &mut env,
                &previous.session,
                fd,
                extension,
                resume_ms,
                0,
                (start, end),
            )
            .and_then(|track| {
                previous
                    .switch_usb(&mut env, track)
                    .map_err(|e| format!("Output: {e}").into())
            })
        } else {
            open(
                &mut env,
                context,
                fd,
                extension,
                resume_ms,
                (gain, mode),
                (start, end),
            )
        };
        match result {
            Ok(stream) => *player = Some(stream),
            Err(e) => {
                let _ = env.throw_new("java/io/IOException", e.to_string());
            }
        }
    });
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_deemoun_yarixamp_Native_outputDevice(
    _: JNIEnv,
    _: JObject,
) -> jint {
    PLAYER.with_borrow(|player| player.as_ref().map_or(0, |p| p.sink.android_device_id()))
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
    cancel_next();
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
pub extern "system" fn Java_com_deemoun_yarixamp_Native_visualization(
    env: JNIEnv,
    _: JObject,
    samples: JFloatArray,
) -> jboolean {
    PLAYER.with_borrow_mut(|player| {
        let Some(p) = player else { return 0 };
        let session = &mut p.session;
        let result = match env.get_array_length(&samples) {
            Ok(19) => env.set_float_array_region(&samples, 0, &session.spectrum()),
            Ok(76) => env.set_float_array_region(&samples, 0, &session.waveform()),
            Ok(2) => {
                let Some(scope) = session.scope() else {
                    return 0;
                };
                let mut rms = [0_f32; 2];
                for pair in scope.stereo().chunks_exact(2) {
                    rms[0] += pair[0] * pair[0];
                    rms[1] += pair[1] * pair[1];
                }
                env.set_float_array_region(&samples, 0, &rms.map(|sum| (sum / 1024.).sqrt()))
            }
            _ => return 0,
        };
        result.is_ok() as jboolean
    })
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_deemoun_yarixamp_Native_tick(
    mut env: JNIEnv,
    _: JObject,
    snapshot: JFloatArray,
    spectrum: jboolean,
) -> jint {
    PLAYER.with_borrow_mut(|player| {
        let Some(p) = player else { return -2 };
        let session = &mut p.session;
        if p.sink.failed() || (p.usb.is_some() && session.player().volume() != 1.) {
            *player = None;
            return -3;
        }
        let mut row = -1;
        let fade = p.next.as_ref().map_or(0., |n| n.overlap);
        // tick clears the deck on EOF. Preserve its final source position for short reads.
        let end = [
            session.position() as f32,
            session.player().duration() as f32,
        ];
        if let Some(overlap) = session.tick(fade) {
            let Some(next) = p.next.take() else {
                let _ = env.set_float_array_region(&snapshot, 0, &end);
                *player = None;
                return -2;
            };
            if p.usb.is_some() {
                let previous = player.take().unwrap();
                *player = next
                    .prepared
                    .and_then(|track| previous.switch_usb(&mut env, track).ok());
                if player.is_none() {
                    return -3;
                }
            } else {
                let started = match next.prepared {
                    Some(track) => session
                        .play_prepared(p.sink.mixer(), track, overlap)
                        .is_ok(),
                    None => session.advance_file(),
                };
                if !started {
                    *player = None;
                    return -2;
                }
            }
            if !REPEAT_ONE.get() {
                QUEUE.with_borrow_mut(|q| q.advance(false, 1., 0));
            }
            row = next.index;
        }
        let session = &mut player.as_mut().unwrap().session;
        while session.player().poll_event().is_some() {}
        let mut data = [0.; 21];
        data[0] = session.position() as f32;
        data[1] = session.player().duration() as f32;
        if spectrum != 0 {
            data[2..].copy_from_slice(&session.spectrum());
        }
        if env.set_float_array_region(&snapshot, 0, &data).is_ok() {
            row
        } else {
            -2
        }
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
    one: jboolean,
    priority: jint,
) {
    let Ok(n) = env.get_array_length(&ids) else {
        return;
    };
    let mut rows = vec![0i64; n as usize];
    if env.get_long_array_region(&ids, 0, &mut rows).is_err() {
        return;
    }
    cancel_next();
    REPEAT_ONE.set(one != 0);
    let keys: Vec<_> = rows.iter().map(|&id| (id as u128).to_le_bytes()).collect();
    QUEUE.with_borrow_mut(|q| {
        q.repeat = repeat != 0;
        let current = current as usize;
        q.sync(&keys, current, shuffle != 0, false, seed as u64);
        // Play Next must also precede the random tail without losing shuffle history.
        if shuffle != 0 && priority > 0 && current < keys.len() {
            let range = current + 1..(current + 1 + priority as usize).min(keys.len());
            let mut order = q.order().to_vec();
            order.retain(|i| !range.contains(i));
            if let Some(at) = order.iter().position(|&i| i == current) {
                order.splice(at + 1..at + 1, range);
                q.restore_shuffle(order);
            }
        }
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
        pixels(&env, selected.as_ref(), &name).map(JIntArray::into_raw)
    };
    read().unwrap_or_default()
}

fn pixels<'a>(
    env: &JNIEnv<'a>,
    selected: Option<&skin::Skin>,
    name: &str,
) -> Option<JIntArray<'a>> {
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
    Some(result)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_deemoun_yarixamp_Native_skinAccent(_: JNIEnv, _: JObject) -> jint {
    let rgb = SKIN
        .read()
        .ok()
        .and_then(|s| s.as_ref()?.colors.get("CURRENT").copied());
    (0xff000000 | rgb.unwrap_or(0x55fafa)) as jint
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_deemoun_yarixamp_Native_skinPreview(
    mut env: JNIEnv,
    _: JObject,
    archive: JByteArray,
    modern: jboolean,
    keys: JObjectArray,
    atlas: JObject,
) -> jobjectArray {
    let mut preview = || -> Option<jobjectArray> {
        let count = env.get_array_length(&keys).ok()?;
        if !(1..=32).contains(&count) || env.get_array_length(&archive).ok()? > 8 << 20 {
            return None;
        }
        let skin = decode_skin(&env.convert_byte_array(&archive).ok()?, modern)?;
        if wal_atlas(&mut env, &skin, &atlas, false).ok()? {
            return Some(
                env.new_object_array(0, "[I", JObject::null())
                    .ok()?
                    .into_raw(),
            );
        }
        let parts = env.new_object_array(count, "[I", JObject::null()).ok()?;
        for i in 0..count {
            let key = JString::from(env.get_object_array_element(&keys, i).ok()?);
            let name: String = env.get_string(&key).ok()?.into();
            let data = pixels(&env, Some(&skin), &name)?;
            env.set_object_array_element(&parts, i, data).ok()?;
        }
        Some(parts.into_raw())
    };
    preview().unwrap_or_default()
}

fn decode_skin(bytes: &[u8], modern: jboolean) -> Option<skin::Skin> {
    let skin = if modern != 0 {
        skin::load_wal(bytes)
    } else {
        skin::load_wsz(bytes)
    }?;
    let main = skin.images.get("MAIN")?;
    (main.width() >= 275 && main.height() >= 116).then_some(skin)
}

// The core supplies only validated player parts and local skin coordinates.
fn wal_atlas<'a>(
    env: &mut JNIEnv<'a>,
    skin: &skin::Skin,
    atlas: &JObject,
    palette: bool,
) -> jni::errors::Result<bool> {
    let map = env.get_map(atlas)?;
    let put = |env: &mut JNIEnv<'a>, id: &str, pixels: &[i32]| -> jni::errors::Result<()> {
        let key = env.auto_local(env.new_string(id)?);
        let data = env.auto_local(env.new_int_array(pixels.len() as i32)?);
        env.set_int_array_region(&data, 0, pixels)?;
        map.put(env, &key, &data)?;
        Ok(())
    };
    if palette
        || skin
            .wal_layout
            .as_ref()
            .is_some_and(|layout| layout.parts.contains_key("mainframe"))
    {
        let colors = ["NORMALBG", "NORMAL", "CURRENT", "SELECTEDBG"]
            .map(|key| (0xff000000 | skin.colors.get(key).copied().unwrap_or_default()) as i32);
        put(env, "@colors", &colors)?;
    }
    let parts = if let Some(layout) = &skin.wal_layout {
        for (id, rect) in &layout.regions {
            put(env, &format!("@{id}"), &rect.map(|v| v as i32))?;
        }
        &layout.parts
    } else if skin.images.contains_key("player.main.left") {
        &skin.images
    } else {
        return Ok(false);
    };
    for (id, image) in parts {
        if skin.wal_layout.is_none()
            && (!id.contains('.') || id.starts_with("shade.") || id.ends_with(".pressed"))
        {
            continue;
        }
        let (w, h) = image.dimensions();
        let mut pixels = Vec::with_capacity((w * h + 2) as usize);
        pixels.extend([w as i32, h as i32]);
        pixels.extend(image.pixels().map(|p| {
            let [r, g, b, a] = p.0;
            i32::from_be_bytes([a, r, g, b])
        }));
        put(env, id, &pixels)?;
    }
    Ok(true)
}

static SKIN: RwLock<Option<skin::Skin>> = RwLock::new(None);

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_deemoun_yarixamp_Native_skin(
    mut env: JNIEnv,
    _: JObject,
    archive: JByteArray,
    modern: jboolean,
    atlas: JObject,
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
        let Some(skin) = decode_skin(&bytes, modern) else {
            return 0;
        };
        let palette = modern != 0 || skin.colors.contains_key("NORMALBG");
        if wal_atlas(&mut env, &skin, &atlas, palette).is_err() {
            return 0;
        }
        Some(skin)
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
    let mut start = || -> Result<()> {
        initialize(&env, &context)?;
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
    mode: jint,
) -> jboolean {
    let result = RADIO.with_borrow_mut(|tuner| -> Result<bool> {
        let Some(source) = tuner.as_mut().ok_or("Station stopped")?.poll()? else {
            return Ok(false);
        };
        let mut session = Session::default();
        session.enable_scope();
        apply_mix(&session);
        let sink = Output::for_track(
            None,
            mode_for(mode)?,
            (source.channels(), source.sample_rate()),
        )
        .map_err(|e| format!("Output: {e}"))?;
        session.set_output_channels(sink.channels());
        session.load(sink.mixer(), source, true, 0.)?;
        PLAYER.set(Some(Playback {
            usb: None,
            session,
            sink,
            next: None,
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
    kbps: JIntArray,
) -> jstring {
    RADIO
        .with_borrow(|tuner| {
            let info = tuner.as_ref()?.info();
            env.set_int_array_region(&kbps, 0, &[info.bitrate as jint])
                .ok()?;
            let title = if info.title.is_empty() {
                info.station
            } else {
                info.title
            };
            env.new_string(title).ok().map(JString::into_raw)
        })
        .unwrap_or_default()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_deemoun_yarixamp_Native_parseList(
    mut env: JNIEnv,
    _: JObject,
    data: JByteArray,
    extension: JString,
) -> jstring {
    let mut read = || -> Option<jstring> {
        if env.get_array_length(&data).ok()? > 2 << 20 {
            return None;
        }
        let ext: String = env.get_string(&extension).ok()?.into();
        let format = Format::from_extension(&ext)?;
        let data = env.convert_byte_array(&data).ok()?;
        if data
            .split(|b| matches!(b, b'\r' | b'\n'))
            .take(50001)
            .count()
            > 50000
        {
            return None;
        }
        let mut rows = playlist::parse(&data, format).entries;
        if rows.is_empty() || rows.len() > 10000 {
            return None;
        }
        let mut budget = 4usize << 20;
        for row in &mut rows {
            budget = budget.checked_sub(row.location.len() + row.title.len() + row.artist.len())?;
            if !matches!(format, Format::Cue) {
                let (path, start, end) = yarixamp_core::playback::media_range(row).ok()?;
                row.location.truncate(path.len());
                row.start = Some(start);
                row.end = end;
            }
        }
        env.new_string(serde_json::to_string(&rows).ok()?)
            .ok()
            .map(|s| s.into_raw())
    };
    read().unwrap_or_default()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_deemoun_yarixamp_Native_exportList(
    mut env: JNIEnv,
    _: JObject,
    entries: JString,
    extension: JString,
) -> jstring {
    let mut write = || -> Option<jstring> {
        let ext: String = env.get_string(&extension).ok()?.into();
        let data: String = env.get_string(&entries).ok()?.into();
        let rows: Vec<playlist::Entry> = serde_json::from_str(&data).ok()?;
        let text = playlist::export(&rows, Format::from_extension(&ext)?, true)?;
        env.new_string(text).ok().map(|s| s.into_raw())
    };
    write().unwrap_or_default()
}

#[cfg(feature = "wasm-plugins")]
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_deemoun_yarixamp_Wasm_preview(
    env: JNIEnv,
    _: JObject,
    module: JByteArray,
    values: JFloatArray,
) -> jstring {
    use yarixamp_core::plugins::wasm;
    let run = || -> std::result::Result<(), &'static str> {
        let mut gains = [0.; 11];
        env.get_float_array_region(&values, 0, &mut gains)
            .map_err(|_| "Invalid EQ input.")?;
        let bytes;
        let source = if module.is_null() {
            wasm::WARMTH
        } else {
            if env.get_array_length(&module).unwrap_or(i32::MAX) as usize > wasm::MAX_BYTES {
                return Err("WebAssembly module exceeds 64 KiB.");
            }
            bytes = env
                .convert_byte_array(&module)
                .map_err(|_| "Cannot read WebAssembly module.")?;
            &bytes
        };
        let result = wasm::preview(source, gains)?;
        env.set_float_array_region(&values, 0, &result)
            .map_err(|_| "Cannot return EQ preview.")
    };
    run()
        .err()
        .and_then(|e| env.new_string(e).ok())
        .map(JString::into_raw)
        .unwrap_or_default()
}
