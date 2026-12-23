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
}

// Each symbol belongs to the bundled engine kept alive by Studio.
macro_rules! symbol {
    ($lib:expr,$name:ident,$ty:ty) => {
        *$lib.get::<$ty>(stringify!($name).as_bytes())?
    };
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
pub struct Studio {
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
        unsafe {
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

fn catalog(root: &Path, ext: &str, depth: u8, out: &mut Vec<PathBuf>) -> Result<()> {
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
        let mut presets = vec![];
        let root = dir.join(folder);
        if mode == "avs" {
            catalog(&contents.join("Resources/AVS"), ext, 1, &mut presets)?;
        }
        if !ext.is_empty() {
            fs::create_dir_all(&root)?;
            catalog(&root, ext, 8, &mut presets)?;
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
                    let id = symbol!(lib, projectm_create, unsafe extern "C" fn() -> Handle)();
                    if id.is_null() {
                        return Err("projectM initialization failed".into());
                    }
                    lock(id, true);
                    fps(id, 30);
                    textures(id, &path.as_ptr(), 1);
                    Engine::Milk {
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
                    let stop = symbol!(lib, macamp_goom_stop, unsafe extern "C" fn());
                    if !symbol!(
                        lib,
                        macamp_goom_start,
                        unsafe extern "C" fn(u32, u32, bool) -> bool
                    )(640, 480, false)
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
            engine,
            _lib: lib,
            presets,
            index: 0,
            auto: true,
            elapsed: Duration::ZERO,
            last: None,
        };
        s.select(0)?;
        Ok(s)
    }
    fn select(&mut self, step: isize) -> Result<()> {
        let n = if matches!(self.engine, Engine::Goom { .. }) {
            8
        } else {
            self.presets.len().max(1)
        };
        let i = (self.index as isize + step).rem_euclid(n as isize) as usize;
        let path = self.presets.get(i);
        let title = unsafe {
            match &mut self.engine {
                Engine::Avs { id, preset, .. } => {
                    let p = path.ok_or("Missing AVS presets")?;
                    use std::io::Read;
                    let mut data = Vec::new();
                    fs::File::open(p)?
                        .take(4 * 1024 * 1024 + 1)
                        .read_to_end(&mut data)?;
                    if data.len() > 4 * 1024 * 1024
                        || !data.starts_with(b"Nullsoft AVS Preset 0.")
                        || !preset(*id, data.as_ptr(), data.len())
                    {
                        return Err("Cannot load AVS preset".into());
                    }
                    "AVS".to_owned()
                }
                Engine::Milk { id, preset, .. } => {
                    if let Some(p) = path {
                        studio_current(&mut 0, &mut 0);
                        preset(
                            *id,
                            CString::new(p.as_os_str().as_encoded_bytes())?.as_ptr(),
                            step != 0,
                        );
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
        self.elapsed = Duration::ZERO;
        let label = path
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
                    studio_present(pixels.as_ptr(), 640, 480)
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
                    studio_present(pixels, 640, 480)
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
            if dt < Duration::from_millis(30) {
                return Ok(());
            }
            self.elapsed += dt.min(Duration::from_millis(100));
        }
        self.last = Some(now);
        let period = if matches!(self.engine, Engine::Milk { .. }) {
            30
        } else {
            10
        };
        if self.auto
            && self.elapsed.as_secs() >= period
            && (self.presets.len() > 1 || matches!(self.engine, Engine::Goom { .. }))
        {
            self.select(1)?
        }
        if let Some(scope) = &state.scope {
            self.draw(&scope.stereo())?
        }
        Ok(())
    }
}
impl App {
    pub fn verify_studio(&mut self) {
        let root = self.profile.as_ref().unwrap().dir.join("MilkDrop");
        fs::create_dir_all(&root).unwrap();
        for (index, red) in [0.4, 1.0].iter().enumerate() {
            fs::write(root.join(format!("Test {index}.milk")),format!("[preset00]\nfDecay=0.98\nfWaveAlpha=1.0\nwave_r={red}\nwave_g=0.6\nwave_b=0.5\nob_size=0.15\nob_r={red}\nob_a=1.0\nper_pixel_1=zoom=1.02;\n")).unwrap();
        }
        let tone = std::array::from_fn(|i| (i as f32 * 0.03).sin());
        for name in ["avs", "goom", "milk", "avs"] {
            self.try_studio(name).unwrap();
            let studio = self.studio.as_mut().unwrap();
            unsafe { studio_probe() }
            let now = Instant::now();
            for i in 0..24 {
                if i == 12 {
                    studio.select(1).unwrap()
                }
                studio.draw(&tone).unwrap()
            }
            let elapsed = now.elapsed();
            assert!(unsafe { studio_lit() }, "No colored pixels from {name}");
            if name == "avs" {
                assert_eq!(studio.presets.len(), 35);
                for _ in 0..35 {
                    studio.select(1).unwrap();
                    studio.draw(&tone).unwrap();
                }
            }
            let paused = State {
                status: Status::Paused,
                ..Default::default()
            };
            studio.tick(&paused).unwrap();
            assert!(studio.last.is_none());
            println!("{name}: 24 frames and preset advance in {:?}", elapsed);
            self.try_studio("close").unwrap();
        }
    }
    pub fn studio_key(&self) -> bool {
        self.studio.is_some() && unsafe { studio_key() }
    }
    pub fn studio_action(&mut self, name: &str) {
        if let Err(e) = self.try_studio(name) {
            self.studio = None;
            unsafe { studio_end() }
            profile::warn(e)
        }
    }
    fn try_studio(&mut self, name: &str) -> Result<()> {
        match name {
            "studio-closed" | "close" => {
                self.studio = None;
                return Ok(());
            }
            "avs" | "milk" | "goom" => {
                self.studio = None;
                let exe = std::env::current_exe()?;
                let contents = exe.ancestors().nth(2).ok_or("Missing application bundle")?;
                if !contents.ends_with("Contents") {
                    return Err("Launch the macOS application bundle for visualizers".into());
                }
                let dir = &self.profile.as_ref().ok_or("Missing profile")?.dir;
                self.studio = Some(Studio::open(name, contents, dir)?);
            }
            _ => {
                if let Some(s) = &mut self.studio {
                    let step = match name {
                        "studio-next" => 1,
                        "studio-prev" => -1,
                        "studio-auto" => {
                            s.auto = !s.auto;
                            s.elapsed = Duration::ZERO;
                            unsafe { studio_auto(s.auto) }
                            return Ok(());
                        }
                        _ => return Ok(()),
                    };
                    s.select(step)?;
                }
            }
        }
        if let Some(s) = &mut self.studio {
            s.draw(&self.state.scope.as_ref().map_or([0.; 2048], |x| x.stereo()))?
        }
        Ok(())
    }
}
