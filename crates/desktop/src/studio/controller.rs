use super::*;
impl App {
    pub fn studio_key(&self) -> bool {
        self.studio.is_some() && unsafe { studio_key() || studio_editor_key() }
    }
    pub fn studio_action(&mut self, name: &str) {
        if let Err(e) = self.try_studio(name) {
            if self.studio.is_none() {
                unsafe { studio_end() }
            }
            profile::warn(e)
        }
    }
    pub(super) fn try_studio(&mut self, name: &str) -> Result<()> {
        if name == "close" && unsafe { studio_editor_key() } {
            unsafe { studio_editor(std::ptr::null()) }
            if let Some(s) = &mut self.studio {
                s.editor = None;
            }
            return Ok(());
        }
        if name == "studio-closed" && self.studio.is_none() {
            return Ok(());
        }
        if name == "studio-settings" && self.studio.is_none() {
            let dir = &self.profile.as_ref().ok_or("No profile")?.dir;
            if let Some(o) = Options::read(dir)?.panel()? {
                o.save(dir)?
            }
            return Ok(());
        }
        if name == "studio-editor"
            && !matches!(
                self.studio.as_ref().map(|s| &s.engine),
                Some(Engine::Avs { .. })
            )
        {
            self.try_studio("avs")?;
        }
        if matches!(
            name,
            "avs"
                | "goom"
                | "milk"
                | "studio-next"
                | "studio-prev"
                | "studio-pick"
                | "close"
                | "studio-closed"
        ) && self.studio.as_ref().is_some_and(|s| s.dirty)
            && !profile::confirm("Discard unsaved AVS changes?")
        {
            return Ok(());
        }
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
                    match name {
                        "studio-next" => s.select(1)?,
                        "studio-prev" => s.select(-1)?,
                        "studio-editor" => s.edit("node", 0, "")?,
                        "studio-editor-end" => s.editor = None,
                        _ if name.starts_with("studio-edit:") => {
                            let (action, i, value): (String, usize, String) =
                                serde_json::from_str(&name[12..])?;
                            s.edit(&action, i, &value)?;
                        }
                        _ if name.starts_with("studio-effect:")
                            && matches!(s.engine, Engine::Goom { .. }) =>
                        {
                            let i = name[14..].parse::<isize>()?;
                            s.select(i - s.index as isize)?;
                        }
                        _ if name.starts_with("studio-slot:") => s.hotkey(&name[12..])?,
                        _ => s.action(name)?,
                    }
                }
            }
        }
        if let Some(s) = &self.studio
            && matches!(name, "studio-dock" | "avs" | "milk" | "goom")
        {
            use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
            if let RawWindowHandle::AppKit(raw) =
                self.win(crate::Panel::Main).window_handle()?.as_raw()
            {
                unsafe { studio_dock(raw.ns_view.as_ptr(), s.options.dock) }
            }
        }
        if let Some(s) = &mut self.studio {
            s.draw(&self.state.scope.as_ref().map_or([0.; 2048], |x| x.stereo()))?
        }
        Ok(())
    }
}
