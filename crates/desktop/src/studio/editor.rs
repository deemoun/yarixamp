//! Mirror the public avs_editor.h ABI. Copy engine-owned lists before another call.
use super::*;
use serde_json::{Value, json};
use std::{ffi::CStr, ptr};

#[repr(C)]
#[derive(Default)]
struct Info {
    group: *const c_char,
    name: *const c_char,
    help: *const c_char,
    count: u32,
    keys: *const u32,
    container: bool,
    creatable: bool,
}
#[repr(C)]
#[derive(Default)]
struct Param {
    kind: i32,
    name: *const c_char,
    description: *const c_char,
    global: bool,
    min: i64,
    max: i64,
    low: f64,
    high: f64,
    n: i64,
    options: *const *const c_char,
    count: u32,
    min_len: u32,
    max_len: u32,
    keys: *const u32,
}
#[repr(C)]
#[derive(Default)]
struct Props {
    enabled: bool,
    comment: *const c_char,
}
fn text(p: *const c_char) -> String {
    if p.is_null() {
        String::new()
    } else {
        unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned()
    }
}
fn list(p: *const u32, n: u32) -> Vec<u32> {
    if p.is_null() || n == 0 || n > 65536 {
        vec![]
    } else {
        unsafe { std::slice::from_raw_parts(p, n as usize) }.to_vec()
    }
}
struct Field {
    key: u32,
    path: Vec<i64>,
    info: Param,
    display: Value,
}
struct Node {
    key: u32,
    depth: usize,
    container: bool,
    label: String,
    enabled: bool,
}
pub(super) struct Editor<'a> {
    id: u32,
    lib: &'a Library,
    nodes: Vec<Node>,
    effects: Vec<(String, u32)>,
    fields: Vec<Field>,
    selected: usize,
    help: String,
}
macro_rules! call {
    ($s:expr,$fn:ident,($($ty:ty),*)->$ret:ty $(,$arg:expr)* ) => {{
        let func=unsafe{symbol!($s.lib,$fn,unsafe extern "C" fn(u32,$($ty),*)->$ret)};
        unsafe{func($s.id,$($arg),*)}
    }};
}
impl<'a> Editor<'a> {
    pub fn new(studio: &'a Studio, key: u32) -> Result<Self> {
        let Engine::Avs { id, .. } = studio.engine else {
            return Err("Open AVS first".into());
        };
        let mut s = Self {
            id,
            lib: &studio._lib,
            nodes: vec![],
            effects: vec![],
            fields: vec![],
            selected: 0,
            help: String::new(),
        };
        let root = call!(s,avs_component_root,()->u32);
        s.visit(root, 0)?;
        s.selected = s.nodes.iter().position(|n| n.key == key).unwrap_or(0);
        let mut count = 0;
        let effects = call!(s,avs_effect_library,(*mut u32)->*const u32,&mut count);
        for effect in list(effects, count) {
            let info = s.info(effect)?;
            if info.creatable {
                s.effects.push((
                    format!("{} / {}", text(info.group), text(info.name)),
                    effect,
                ))
            }
        }
        s.effects.sort();
        let effect = call!(s,avs_component_effect,(u32)->u32,s.key());
        let info = s.info(effect)?;
        s.help = text(info.help);
        s.parameters(effect, list(info.keys, info.count), vec![], "")?;
        Ok(s)
    }
    fn key(&self) -> u32 {
        self.nodes[self.selected].key
    }
    fn info(&self, effect: u32) -> Result<Info> {
        let mut info = Info::default();
        if !call!(self,avs_effect_info,(u32,*mut Info)->bool,effect,&mut info) {
            return Err("Invalid AVS effect".into());
        }
        Ok(info)
    }
    fn properties(&self, key: u32) -> Result<Props> {
        let mut p = Props::default();
        if !call!(self,avs_component_properties_get,(u32,*mut Props)->bool,key,&mut p) {
            return Err("Missing AVS component".into());
        }
        Ok(p)
    }
    fn visit(&mut self, key: u32, depth: usize) -> Result<()> {
        if depth > 64 || self.nodes.len() >= 4096 {
            return Err("AVS tree too large".into());
        }
        let effect = call!(self,avs_component_effect,(u32)->u32,key);
        let info = self.info(effect)?;
        let label = if depth == 0 {
            "Main".into()
        } else {
            text(info.name)
        };
        self.nodes.push(Node {
            key,
            depth,
            label,
            container: info.container,
            enabled: self.properties(key)?.enabled,
        });
        if info.container {
            let mut count = 0;
            let children =
                call!(self,avs_component_children,(u32,*mut u32)->*const u32,key,&mut count);
            for child in list(children, count) {
                self.visit(child, depth + 1)?
            }
        }
        Ok(())
    }
    fn parameters(
        &mut self,
        effect: u32,
        keys: Vec<u32>,
        mut path: Vec<i64>,
        prefix: &str,
    ) -> Result<()> {
        if path.len() > 12 {
            return Err("AVS parameter depth exceeded".into());
        }
        let depth = path.len() as u32;
        let indices = if path.is_empty() {
            ptr::null_mut()
        } else {
            path.as_mut_ptr()
        };
        for key in keys {
            if self.fields.len() >= 4096 {
                return Err("Too many AVS fields".into());
            }
            let mut info = Param::default();
            if !call!(self,avs_parameter_info,(u32,u32,*mut Param)->bool,effect,key,&mut info) {
                continue;
            }
            let name = format!("{prefix}{}", text(info.name));
            macro_rules! get{($fn:ident,$ty:ty)=>{call!(self,$fn,(u32,u32,u32,*mut i64)->$ty,self.key(),key,depth,indices)}}
            let mut options = vec![];
            let mut count = 0;
            let value = match info.kind {
                0 => {
                    count = get!(avs_parameter_list_length, i64);
                    count.to_string()
                }
                1 => String::new(),
                2 => get!(avs_parameter_get_bool, bool).to_string(),
                3 => get!(avs_parameter_get_int, i64).to_string(),
                4 => get!(avs_parameter_get_float, f64).to_string(),
                5 => format!("#{:06X}", get!(avs_parameter_get_color, u64)),
                6 | 8 => text(get!(avs_parameter_get_string, *const c_char)),
                7 => {
                    if !info.options.is_null() && (1..=16384).contains(&info.n) {
                        options =
                            unsafe { std::slice::from_raw_parts(info.options, info.n as usize) }
                                .iter()
                                .map(|&x| text(x))
                                .collect();
                    }
                    get!(avs_parameter_get_int, i64).to_string()
                }
                _ => continue,
            };
            let children = list(info.keys, info.count);
            let display = json!({"name":name,"value":value,"kind":info.kind,"options":options,"hint":text(info.description)});
            self.fields.push(Field {
                key,
                path: path.clone(),
                info,
                display,
            });
            for i in 0..count.min(4096) {
                let mut child = path.clone();
                child.push(i);
                self.parameters(
                    effect,
                    children.clone(),
                    child,
                    &format!("{name} {} / ", i + 1),
                )?;
            }
        }
        Ok(())
    }
    fn set(&self, index: usize, action: &str, value: &str) -> Result<()> {
        let f = self.fields.get(index).ok_or("Select a parameter")?;
        let mut path = f.path.clone();
        let (d, p) = (
            path.len() as u32,
            if path.is_empty() {
                ptr::null_mut()
            } else {
                path.as_mut_ptr()
            },
        );
        let (node, key, i) = (self.key(), f.key, &f.info);
        macro_rules! set{($fn:ident,$ty:ty,$val:expr)=>{call!(self,$fn,(u32,u32,$ty,u32,*mut i64)->bool,node,key,$val,d,p)}}
        let ok = match i.kind {
            0 => {
                let n =
                    call!(self,avs_parameter_list_length,(u32,u32,u32,*mut i64)->i64,node,key,d,p);
                if action == "append" && (i.max_len == 0 || n < i.max_len as i64) {
                    call!(self,avs_parameter_list_element_add,(u32,u32,i64,u32,*const c_void,u32,*mut i64)->bool,node,key,n,0,ptr::null(),d,p)
                } else if action == "trim" && n > i.min_len as i64 {
                    call!(self,avs_parameter_list_element_remove,(u32,u32,i64,u32,*mut i64)->bool,node,key,n-1,d,p)
                } else {
                    false
                }
            }
            1 => call!(self,avs_parameter_run_action,(u32,u32,u32,*mut i64)->bool,node,key,d,p),
            2 => set!(avs_parameter_set_bool, bool, value.parse()?),
            3 | 7 => {
                let v = value.parse::<i64>()?;
                if (i.kind == 7 && !(0..i.n).contains(&v))
                    || (i.kind == 3 && i.max > i.min && !(i.min..=i.max).contains(&v))
                {
                    return Err("Value outside parameter range".into());
                }
                set!(avs_parameter_set_int, i64, v)
            }
            4 => {
                let v = value.parse::<f64>()?;
                if !v.is_finite() || (i.high > i.low && !(i.low..=i.high).contains(&v)) {
                    return Err("Value outside parameter range".into());
                }
                set!(avs_parameter_set_float, f64, v)
            }
            5 => {
                let v = u32::from_str_radix(value.trim_start_matches('#'), 16)?;
                if v > 0xffffff {
                    return Err("Expected #RRGGBB".into());
                }
                set!(avs_parameter_set_color, u64, v as u64)
            }
            6 | 8 => {
                let v = CString::new(value)?;
                set!(avs_parameter_set_string, *const c_char, v.as_ptr())
            }
            _ => false,
        };
        if !ok {
            return Err("AVS rejected this parameter change".into());
        }
        Ok(())
    }
    pub fn apply(&self, action: &str, index: usize, value: &str) -> Result<u32> {
        let k = self.key();
        let n = &self.nodes[self.selected];
        let root = self.nodes[0].key;
        let mut next = k;
        let ok = match action {
            "node" => return Ok(self.nodes.get(index).ok_or("Invalid component")?.key),
            "new" => {
                next = 0;
                call!(self,avs_preset_set,(*const c_char)->bool,c"{}".as_ptr())
            }
            "add" => {
                let effect = self.effects.get(index).ok_or("Select an effect")?.1;
                next = call!(self,avs_component_create,(u32,u32,i32)->u32,effect,k,if n.container{2}else{1});
                next != 0
            }
            "enable" => {
                let mut props = self.properties(k)?;
                props.enabled = !props.enabled;
                call!(self,avs_component_properties_set,(u32,Props)->bool,k,props)
            }
            "duplicate" if k != root => {
                next = call!(self,avs_component_duplicate,(u32)->u32,k);
                next != 0
            }
            "delete" if k != root => {
                next = self.nodes[self.selected - 1].key;
                call!(self,avs_component_delete,(u32)->bool,k)
            }
            "move" | "inside" if k != root => {
                let target = self.nodes.get(index).ok_or("Choose destination")?;
                if target.key == k
                    || (index > self.selected
                        && self.nodes[self.selected + 1..=index]
                            .iter()
                            .all(|t| t.depth > n.depth))
                {
                    return Err("Cannot move into this subtree".into());
                }
                call!(self,avs_component_move,(u32,u32,i32)->bool,k,target.key,if target.key==root || action=="inside"{2}else{0})
            }
            "set" | "append" | "trim" => {
                self.set(index, action, value)?;
                true
            }
            _ => false,
        };
        if !ok {
            return Err("AVS rejected this edit".into());
        }
        Ok(next)
    }
    pub fn bytes(&self) -> Result<Vec<u8>> {
        let mut n = 0;
        let p = call!(self,avs_preset_get_legacy,(*mut usize)->*const u8,&mut n);
        if p.is_null() || !(24..=4194304).contains(&n) {
            return Err("Cannot serialize AVS preset".into());
        }
        Ok(unsafe { std::slice::from_raw_parts(p, n) }.to_vec())
    }
    pub fn show(&self) -> Result<()> {
        let tree: Vec<_> = self
            .nodes
            .iter()
            .enumerate()
            .map(|(i, n)| {
                format!(
                    "{}{}  {}{}",
                    "   ".repeat(n.depth),
                    i + 1,
                    if n.enabled { "" } else { "[off] " },
                    n.label
                )
            })
            .collect();
        let effects: Vec<_> = self.effects.iter().map(|e| &e.0).collect();
        let fields: Vec<_> = self.fields.iter().map(|f| &f.display).collect();
        let json=CString::new(json!({"tree":tree,"effects":effects,"fields":fields,"selected":self.selected,"help":self.help}).to_string())?;
        unsafe { studio_editor(json.as_ptr()) }
        Ok(())
    }
}

impl Studio {
    pub(super) fn edit(&mut self, action: &str, index: usize, value: &str) -> Result<()> {
        if action == "new" && self.dirty && !profile::confirm("Discard unsaved AVS changes?") {
            return Ok(());
        }
        let current = self.editor.unwrap_or_default();
        let model = Editor::new(self, current)?;
        if action == "save" {
            if let Some(path) = rfd::FileDialog::new()
                .set_directory(self.dir.join("AVS"))
                .set_file_name("Custom.avs")
                .add_filter("AVS preset", &["avs"])
                .save_file()
            {
                if !path
                    .extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case("avs"))
                {
                    return Err("Choose an .avs file".into());
                }
                let bytes = model.bytes()?;
                profile::write(&path, &bytes)?;
                self.dirty = false;
                if path.starts_with(self.dir.join("AVS")) {
                    if !self.presets.contains(&path) {
                        self.presets.push(path.clone())
                    }
                    self.index = self.presets.iter().position(|p| p == &path).unwrap();
                    self.remember();
                }
            }
            return Ok(());
        }
        let next = model.apply(action, index, value)?;
        if action != "node" {
            self.dirty = true;
            self.transition = None;
        }
        let model = Editor::new(self, next)?;
        model.show()?;
        self.editor = Some(model.key());
        Ok(())
    }
}

pub(super) fn verify(s: &mut Studio) -> Result<()> {
    let model = Editor::new(s, 0)?;
    let effects = model.effects.clone();
    assert!(effects.len() > 40);
    model.apply("new", 0, "")?;
    for (i, (_, effect)) in effects.iter().enumerate() {
        let root = Editor::new(s, 0)?;
        let id = root.apply("add", i, "")?;
        let panel = Editor::new(s, id)?;
        assert_eq!(panel.key(), id);
        assert!(panel.info(*effect)?.creatable);
    }
    let root = Editor::new(s, 0)?;
    assert_eq!(root.nodes.len(), effects.len() + 1);
    let first = root.nodes[1].key;
    let copy = Editor::new(s, first)?.apply("duplicate", 0, "")?;
    let panel = Editor::new(s, copy)?;
    panel.apply("enable", 0, "")?;
    panel.apply("delete", 0, "")?;
    let last = root.nodes.last().unwrap().key;
    Editor::new(s, last)?.apply("move", 1, "")?;
    let root = Editor::new(s, 0)?;
    assert_eq!(root.nodes[1].key, last);
    root.apply("new", 0, "")?;
    let scope = effects
        .iter()
        .position(|e| e.0.ends_with("SuperScope"))
        .unwrap();
    let key = Editor::new(s, 0)?.apply("add", scope, "")?;
    let model = Editor::new(s, key)?;
    let colors = model
        .fields
        .iter()
        .position(|f| f.display["name"] == "Colors")
        .unwrap();
    model.apply("append", colors, "")?;
    let model = Editor::new(s, key)?;
    let color = model
        .fields
        .iter()
        .position(|f| f.info.kind == 5 && f.path == [1])
        .unwrap();
    model.apply("set", color, "#ff8000")?;
    let point = model
        .fields
        .iter()
        .position(|f| f.display["name"] == "Point")
        .unwrap();
    model.apply("set", point, "x=i*2-1; y=v")?;
    let model = Editor::new(s, key)?;
    assert_eq!(model.fields[color].display["value"], "#FF8000");
    assert_eq!(model.fields[point].display["value"], "x=i*2-1; y=v");
    model.show()?;
    model.apply("trim", colors, "")?;
    unsafe { studio_editor(ptr::null()) }
    println!(
        "AVS editor verified {} effects, tree edits, colors and expressions",
        effects.len()
    );
    Ok(())
}

impl Editor<'_> {
    pub fn fireworks(&self, source: &Path) -> usize {
        let n = self.nodes.iter().filter(|n| n.label == "FyrewurX").count();
        if n > 0 {
            let bytes = self.bytes().unwrap();
            let marker = b"FunkyFX FyrewurX v1";
            let payloads = |data: &[u8]| {
                data.windows(44)
                    .filter(|w| w.starts_with(marker))
                    .map(|w| w[32..44].to_vec())
                    .collect::<Vec<_>>()
            };
            assert_eq!(payloads(&bytes), payloads(&fs::read(source).unwrap()));
            assert_eq!(
                bytes.windows(marker.len()).filter(|w| *w == marker).count(),
                n
            );
        }
        n
    }
}

impl Studio {
    pub(super) fn hotkey(&mut self, key: &str) -> Result<()> {
        let n = key.parse::<u8>()?;
        if n >= 64 {
            return Err("Invalid slot".into());
        }
        let path = self
            .dir
            .join("AVS")
            .join(format!("PRESET{:02}.APH", n % 32));
        if n >= 32 {
            if path.try_exists()? && !profile::confirm("Replace this AVS hotkey preset?") {
                return Ok(());
            }
            profile::write(&path, &Editor::new(self, 0)?.bytes()?)?;
            self.dirty = false;
            return Ok(());
        }
        if self.dirty && !profile::confirm("Discard unsaved AVS changes?") {
            return Ok(());
        }
        if !path.is_file() {
            return Err("Empty AVS hotkey. Use Control with this key to save.".into());
        }
        let len = self.presets.len();
        let saved = self.index;
        self.presets.push(path);
        let result = self.select(len as isize - saved as isize);
        self.presets.pop();
        self.index = saved;
        self.remember();
        result
    }
}
