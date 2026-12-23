//! Only the event loop owns engine handles and the current OpenGL context.
use crate::{App, State, Status, profile};
use libloading::Library;
use std::{
    ffi::{CString, c_char, c_void},
    fs,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
use yarixamp_core::studio::{
    GoomRender, MilkInput, VisData, yarixamp_goom_frame, yarixamp_milk_input,
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
type Handle = *mut c_void;
use std::sync::atomic::{AtomicBool, Ordering};
type Failed = unsafe extern "C" fn(*const c_char, *const c_char, Handle);
unsafe extern "C" fn milk_failed(_: *const c_char, _: *const c_char, context: Handle) {
    unsafe { &*context.cast::<AtomicBool>() }.store(true, Ordering::Relaxed);
}
unsafe extern "C" {
    fn studio_open(gl: bool) -> bool;
    fn studio_current(w: &mut usize, h: &mut usize);
    fn studio_visible() -> bool;
    fn studio_key() -> bool;
    fn studio_present(data: *const u32, w: usize, h: usize);
    fn studio_auto(enabled: bool);
    fn studio_title(title: *const c_char);
    fn studio_end();
    fn studio_probe();
    fn studio_lit() -> bool;
    fn studio_sync();
    fn studio_zoom(w: usize, h: usize);
}

// Each symbol belongs to the bundled engine kept alive by Studio.
macro_rules! symbol {
    ($lib:expr,$name:ident,$ty:ty) => {
        *$lib.get::<$ty>(stringify!($name).as_bytes())?
    };
}

mod controller;
mod cube;
mod editor;
mod options;
mod verify;
use options::Options;
unsafe extern "C" {
    fn studio_editor(data: *const c_char);
    fn studio_preferences(data: *const c_char) -> *mut c_char;
    fn studio_pick(data: *const c_char) -> isize;
    fn studio_folder(data: *const c_char);
    fn studio_retina(enabled: bool);
    fn studio_dock(parent: Handle, dock: bool);
    fn studio_mode(avs: bool);
    fn studio_editor_key() -> bool;
    fn desktop_types_free(data: *mut c_char);
}

enum Engine {
    Avs {
        id: u32,
        input: Box<VisData>,
        pixels: Vec<u32>,
        audio: unsafe extern "C" fn(u32, *const u8) -> bool,
        frame: unsafe extern "C" fn(u32, *mut u32, usize, usize, i64, bool, i32) -> bool,
        preset: unsafe extern "C" fn(u32, *const u8, usize) -> bool,
        free: unsafe extern "C" fn(u32),
    },
    Milk {
        id: Handle,
        max: u32,
        failed: Box<AtomicBool>,
        audio: MilkInput,
        dimensions: (usize, usize),
        size: unsafe extern "C" fn(Handle, usize, usize),
        frame: unsafe extern "C" fn(Handle),
        preset: unsafe extern "C" fn(Handle, *const c_char, bool),
        free: unsafe extern "C" fn(Handle),
    },
    Goom {
        effect: i32,
        frame: GoomRender,
        stop: unsafe extern "C" fn(),
    },
}
struct Outgoing {
    id: u32,
    pixels: Vec<u32>,
    start: Instant,
    free: unsafe extern "C" fn(u32),
}
impl Drop for Outgoing {
    fn drop(&mut self) {
        unsafe { (self.free)(self.id) }
    }
}
pub struct Studio {
    dir: PathBuf,
    options: Options,
    cube: cube::Cube,
    editor: Option<u32>,
    dirty: bool,
    delta: f32,
    transition: Option<Outgoing>,
    blended: Vec<u32>,
    engine: Engine,
    _lib: Library,
    presets: Vec<PathBuf>,
    index: usize,
    auto: bool,
    elapsed: Duration,
    last: Option<Instant>,
}
impl Drop for Studio {
    fn drop(&mut self) {
        self.transition = None;
        if let Err(e) = self.options.save(&self.dir) {
            eprintln!("Cannot save Studio settings: {e}")
        }
        unsafe {
            studio_editor(std::ptr::null());
            match self.engine {
                Engine::Avs { id, free, .. } => free(id),
                Engine::Milk { id, free, .. } => {
                    studio_current(&mut 0, &mut 0);
                    free(id)
                }
                Engine::Goom { stop, .. } => stop(),
            }
            studio_end();
        }
    }
}

pub(crate) fn validate_preset(ext: &str, data: &[u8]) -> std::result::Result<(), &'static str> {
    if data.len() > 4194304
        || data.is_empty()
        || (ext == "avs" && !data.starts_with(b"Nullsoft AVS Preset 0."))
        || (ext == "milk" && !data.windows(7).any(|s| s.eq_ignore_ascii_case(b"[preset")))
    {
        return Err("Invalid or oversized preset");
    }
    Ok(())
}
pub(crate) fn catalog(root: &Path, ext: &str, depth: u8, out: &mut Vec<PathBuf>) -> Result<()> {
    if depth == 0 {
        return Ok(());
    }
    for entry in fs::read_dir(root)? {
        if out.len() >= 16384 {
            break;
        }
        let entry = entry?;
        let kind = entry.file_type()?;
        let path = entry.path();
        if kind.is_dir() {
            catalog(&path, ext, depth - 1, out)?
        } else if kind.is_file()
            && path
                .extension()
                .is_some_and(|s| s.eq_ignore_ascii_case(ext))
            && entry.metadata()?.len() <= 4 * 1024 * 1024
        {
            out.push(path)
        }
    }
    Ok(())
}

impl Studio {
    fn open(mode: &str, contents: &Path, dir: &Path) -> Result<Self> {
        let (name, folder, ext) = match mode {
            "avs" => ("libavs.dylib", "AVS", "avs"),
            "milk" => ("libprojectM-4.4.dylib", "MilkDrop", "milk"),
            "goom" => ("libgoom.dylib", "", ""),
            _ => return Err("Unknown visualizer".into()),
        };
        let options = Options::read(dir)?;
        let mut presets = vec![];
        let root = dir.join(folder);
        if mode == "avs" {
            catalog(&contents.join("Resources/AVS"), ext, 1, &mut presets)?;
        }
        if !ext.is_empty() {
            fs::create_dir_all(&root)?;
            catalog(&root, ext, 8, &mut presets)?;
            crate::plugins::presets(dir, ext, &mut presets)?;
            presets.sort();
        }
        let path = CString::new(root.as_os_str().as_encoded_bytes())?;
        let lib = unsafe { Library::new(contents.join("Frameworks").join(name))? };
        let engine = unsafe {
            if !studio_open(mode == "milk") {
                return Err("Cannot create the OpenGL 4.1 visualizer window".into());
            }
            match mode {
                "avs" => {
                    let free = symbol!(lib, avs_free, unsafe extern "C" fn(u32));
                    let audio = symbol!(
                        lib,
                        avs_audio_set_legacy,
                        unsafe extern "C" fn(u32, *const u8) -> bool
                    );
                    let frame = symbol!(
                        lib,
                        avs_render_frame,
                        unsafe extern "C" fn(u32, *mut u32, usize, usize, i64, bool, i32) -> bool
                    );
                    let preset = symbol!(
                        lib,
                        avs_preset_set_legacy,
                        unsafe extern "C" fn(u32, *const u8, usize) -> bool
                    );
                    let id = symbol!(
                        lib,
                        avs_init,
                        unsafe extern "C" fn(*const c_char, i32, i32) -> u32
                    )(path.as_ptr(), 1, 1);
                    if id == 0 {
                        return Err("AVS initialization failed".into());
                    }
                    Engine::Avs {
                        id,
                        input: Box::default(),
                        pixels: vec![0; 640 * 480],
                        audio,
                        frame,
                        preset,
                        free,
                    }
                }
                "milk" => {
                    studio_retina(options.retina);
                    let free = symbol!(lib, projectm_destroy, unsafe extern "C" fn(Handle));
                    let audio = symbol!(lib, projectm_pcm_add_float, MilkInput);
                    let frame = symbol!(
                        lib,
                        projectm_opengl_render_frame,
                        unsafe extern "C" fn(Handle)
                    );
                    let size = symbol!(
                        lib,
                        projectm_set_window_size,
                        unsafe extern "C" fn(Handle, usize, usize)
                    );
                    let preset = symbol!(
                        lib,
                        projectm_load_preset_file,
                        unsafe extern "C" fn(Handle, *const c_char, bool)
                    );
                    let max = symbol!(
                        lib,
                        projectm_pcm_get_max_samples,
                        unsafe extern "C" fn() -> u32
                    )();
                    let lock = symbol!(
                        lib,
                        projectm_set_preset_locked,
                        unsafe extern "C" fn(Handle, bool)
                    );
                    let fps = symbol!(lib, projectm_set_fps, unsafe extern "C" fn(Handle, i32));
                    let textures = symbol!(
                        lib,
                        projectm_set_texture_search_paths,
                        unsafe extern "C" fn(Handle, *const *const c_char, usize)
                    );
                    let on_error = symbol!(
                        lib,
                        projectm_set_preset_switch_failed_event_callback,
                        unsafe extern "C" fn(Handle, Failed, Handle)
                    );
                    let id = symbol!(lib, projectm_create, unsafe extern "C" fn() -> Handle)();
                    if id.is_null() {
                        return Err("projectM initialization failed".into());
                    }
                    let failed = Box::new(AtomicBool::new(false));
                    on_error(
                        id,
                        milk_failed,
                        std::ptr::from_ref(failed.as_ref()).cast_mut().cast(),
                    );
                    lock(id, true);
                    fps(id, 30);
                    textures(id, &path.as_ptr(), 1);
                    Engine::Milk {
                        failed,
                        id,
                        audio,
                        frame,
                        dimensions: (0, 0),
                        size,
                        preset,
                        max,
                        free,
                    }
                }
                _ => {
                    let frame = symbol!(lib, macamp_goom_render, GoomRender);
                    let (w, h) = options.goom_size();
                    let stop = symbol!(lib, macamp_goom_stop, unsafe extern "C" fn());
                    if !symbol!(
                        lib,
                        macamp_goom_start,
                        unsafe extern "C" fn(u32, u32, bool) -> bool
                    )(w, h, options.cinema)
                    {
                        return Err("GOOM initialization failed".into());
                    }
                    Engine::Goom {
                        effect: 0,
                        frame,
                        stop,
                    }
                }
            }
        };
        let mut s = Self {
            options,
            dir: dir.into(),
            cube: Default::default(),
            editor: None,
            dirty: false,
            delta: 0.,
            transition: None,
            blended: vec![],
            engine,
            _lib: lib,
            presets,
            index: 0,
            auto: true,
            elapsed: Duration::ZERO,
            last: None,
        };
        unsafe { studio_mode(mode == "avs") }
        s.index = s.initial();
        s.auto = s.rotation();
        if let Err(e) = s.select(0) {
            if s.index == 0 {
                return Err(e);
            }
            eprintln!("Saved preset unavailable: {e}");
            s.index = 0;
            s.select(0)?;
        }
        Ok(s)
    }
    fn select(&mut self, step: isize) -> Result<()> {
        let n = self.count();
        let i = (self.index as isize + step).rem_euclid(n as isize) as usize;
        let path = self.presets.get(i);
        let title = unsafe {
            match &mut self.engine {
                Engine::Avs {
                    id,
                    preset,
                    pixels,
                    free,
                    ..
                } => {
                    let p = path.ok_or("Missing AVS presets")?;
                    use std::io::Read;
                    let mut data = Vec::new();
                    fs::File::open(p)?
                        .take(4 * 1024 * 1024 + 1)
                        .read_to_end(&mut data)?;
                    if data.len() > 4 * 1024 * 1024 || !data.starts_with(b"Nullsoft AVS Preset 0.")
                    {
                        return Err("Invalid AVS preset".into());
                    }
                    let base = CString::new(self.dir.join("AVS").as_os_str().as_encoded_bytes())?;
                    let next = symbol!(
                        self._lib,
                        avs_init,
                        unsafe extern "C" fn(*const c_char, i32, i32) -> u32
                    )(base.as_ptr(), 1, 1);
                    if next == 0 {
                        return Err("Cannot start AVS".into());
                    }
                    if !preset(next, data.as_ptr(), data.len()) {
                        free(next);
                        return Err("Cannot load AVS preset".into());
                    }
                    let previous = std::mem::replace(id, next);
                    if step != 0 && self.options.dissolve {
                        self.transition = Some(Outgoing {
                            id: previous,
                            free: *free,
                            start: Instant::now(),
                            pixels: std::mem::replace(pixels, vec![0; 640 * 480]),
                        });
                    } else {
                        self.transition = None;
                        free(previous);
                        pixels.fill(0);
                    }
                    "AVS".to_owned()
                }
                Engine::Milk {
                    id, preset, failed, ..
                } => {
                    if let Some(p) = path {
                        studio_current(&mut 0, &mut 0);
                        failed.store(false, Ordering::Relaxed);
                        preset(
                            *id,
                            CString::new(p.as_os_str().as_encoded_bytes())?.as_ptr(),
                            step != 0,
                        );
                        if failed.load(Ordering::Relaxed) {
                            return Err(format!("Cannot load {}", p.display()).into());
                        }
                    }
                    "MilkDrop".to_owned()
                }
                Engine::Goom { effect, .. } => {
                    *effect = i as i32 + 1;
                    format!("GOOM · Effect {}", *effect)
                }
            }
        };
        self.index = i;
        self.remember();
        self.dirty = false;
        if self.editor.is_some() {
            self.edit("node", 0, "")?;
        }
        self.elapsed = Duration::ZERO;
        let label = self
            .presets
            .get(i)
            .and_then(|p| p.file_stem())
            .map(|s| s.to_string_lossy())
            .unwrap_or_default();
        let auto = if self.auto { "Auto" } else { "Manual" };
        unsafe { studio_title(CString::new(format!("{title}  {label}  ·  {auto}"))?.as_ptr()) }
        Ok(())
    }
    fn draw(&mut self, pcm: &[f32; 2048]) -> Result<()> {
        unsafe {
            match &mut self.engine {
                Engine::Avs {
                    id,
                    input,
                    pixels,
                    audio,
                    frame,
                    ..
                } => {
                    let mut data = [0; 2304];
                    input.append(pcm);
                    let beat = input.analyze(&mut data);
                    if !audio(*id, data.as_ptr())
                        || !frame(*id, pixels.as_mut_ptr(), 640, 480, -1, beat, 0)
                    {
                        return Err("AVS render failed".into());
                    }
                    if let Some(old) = &mut self.transition
                        && old.start.elapsed().as_secs_f32() < 2.
                        && audio(old.id, data.as_ptr())
                        && frame(old.id, old.pixels.as_mut_ptr(), 640, 480, -1, beat, 0)
                    {
                        self.blended.resize(pixels.len(), 0);
                        yarixamp_core::studio::yarixamp_vis_blend(
                            old.pixels.as_ptr(),
                            pixels.as_ptr(),
                            self.blended.as_mut_ptr(),
                            pixels.len(),
                            (old.start.elapsed().as_secs_f32() * 128.) as u32,
                        );
                        studio_present(self.blended.as_ptr(), 640, 480);
                    } else {
                        self.transition = None;
                        studio_present(pixels.as_ptr(), 640, 480)
                    }
                }
                Engine::Milk {
                    id,
                    max,
                    audio,
                    dimensions,
                    size,
                    frame,
                    ..
                } => {
                    let (mut w, mut h) = (0, 0);
                    studio_current(&mut w, &mut h);
                    if *dimensions != (w, h) {
                        size(*id, w, h);
                        *dimensions = (w, h);
                    }
                    yarixamp_milk_input(*audio, *id, pcm.as_ptr(), 1024, *max);
                    frame(*id);
                    studio_present(std::ptr::null(), 0, 0)
                }
                Engine::Goom { effect, frame, .. } => {
                    let pixels =
                        yarixamp_goom_frame(*frame, pcm.as_ptr(), 1024, std::mem::take(effect));
                    if pixels.is_null() {
                        return Err("GOOM render failed".into());
                    }
                    if self.options.cube {
                        let texture = std::slice::from_raw_parts(pixels, 256 * 256);
                        let output =
                            self.cube
                                .render(texture, self.options.distance as f32, self.delta);
                        studio_present(output.as_ptr(), 480, 480)
                    } else {
                        studio_present(
                            pixels,
                            self.options.width as usize,
                            self.options.height as usize,
                        )
                    }
                }
            }
        }
        Ok(())
    }
    pub fn tick(&mut self, state: &State) -> Result<()> {
        if state.status != Status::Playing || !unsafe { studio_visible() } {
            self.last = None;
            return Ok(());
        }
        let now = Instant::now();
        if let Some(last) = self.last {
            let dt = now - last;
            let fps = if matches!(self.engine, Engine::Goom { .. }) {
                self.options.fps
            } else {
                30
            };
            if fps != 0 && dt.as_secs_f32() + 0.002 < 1. / fps as f32 {
                return Ok(());
            }
            self.delta = dt.as_secs_f32().min(0.1);
            self.elapsed += dt.min(Duration::from_millis(100));
        }
        self.last = Some(now);
        let period = match self.engine {
            Engine::Milk { .. } => self.options.milk_seconds,
            Engine::Avs { .. } => self.options.avs_seconds,
            Engine::Goom { .. } => 10,
        } as u64;
        if self.auto
            && !self.dirty
            && self.editor.is_none()
            && self.elapsed.as_secs() >= period
            && (self.presets.len() > 1 || matches!(self.engine, Engine::Goom { .. }))
        {
            let shuffle = match self.engine {
                Engine::Avs { .. } => self.options.avs_shuffle,
                Engine::Milk { .. } => self.options.milk_shuffle,
                _ => false,
            };
            let step = if shuffle {
                1 + uuid::Uuid::new_v4().as_u128() as usize % (self.count() - 1)
            } else {
                1
            };
            if let Err(e) = self.select(step as isize) {
                self.auto = false;
                unsafe { studio_auto(false) }
                profile::warn(e);
            }
        }
        if let Some(scope) = &state.scope {
            self.draw(&scope.stereo())?
        }
        Ok(())
    }
}
