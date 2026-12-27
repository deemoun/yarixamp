use super::*;

impl Manager {
    pub(super) fn setting(
        &mut self,
        i: usize,
        key: &str,
        value: Value,
        request: Option<&Value>,
    ) -> Result<()> {
        let user = request.is_none();
        let e = &mut self.entries[i];
        let mut reject = |code| {
            if let (Some(v), Some(h)) = (request, e.host.as_mut()) {
                h.reject(v, code)
            }
            Ok(())
        };
        let Some(s) = e
            .package
            .as_ref()
            .and_then(|p| p.general.as_ref())
            .and_then(|g| g.settings.iter().find(|s| s.key == key))
        else {
            return reject("not_found");
        };
        if !s.accepts(&value)
            || user && s.kind == "qr"
            || (!user
                && s.kind == "secret"
                && self.registry.packages[i].id != "com.yarixamp.plugin.remote")
        {
            return reject(if s.kind == "secret" {
                "denied"
            } else {
                "invalid"
            });
        }
        if matches!(s.kind.as_str(), "secret" | "qr") {
            self.entries[i].transient.insert(key.into(), value);
        } else {
            let mut next = self.registry.clone();
            let r = &mut next.packages[i];
            if r.values.get(key) == Some(&value) {
                return Ok(());
            }
            r.values.insert(key.into(), value);
            self.save(next)?;
        }
        if user
            || self.entries[i]
                .host
                .as_ref()
                .is_some_and(|h| h.api.skin.is_some())
        {
            let settings = self.entries[i].settings(&self.registry.packages[i]);
            if let Some(h) = &mut self.entries[i].host {
                h.skin_settings(&settings);
                if user {
                    h.post(json!({"event":"settings","offline":!h.online,"settings":settings}));
                }
            }
        }
        Ok(())
    }
    pub(super) fn action(&mut self, name: &str, index: usize, state: &State) -> Result<()> {
        if let Some(payload) = name.strip_prefix("plugins-ui:") {
            let (token, event): (String, Value) = serde_json::from_str(payload)?;
            if event["event"] == "skin_setting" {
                if let Some(i) = self.entries.iter().position(|e| {
                    e.host
                        .as_ref()
                        .is_some_and(|h| h.token.to_string() == token)
                }) && let Some(key) = event["key"].as_str()
                {
                    self.setting(i, key, event["value"].clone(), None)?;
                }
                return Ok(());
            }
            if let Some(h) = self
                .entries
                .iter_mut()
                .filter_map(|e| e.host.as_mut())
                .find(|h| h.token.to_string() == token)
            {
                if event["window"] == "@skin" {
                    h.api.skin_open = event["event"] != "window_hidden";
                }
                if h.api.permissions.review
                    && event["event"] == "window_control"
                    && event["id"] == "apply"
                {
                    h.api.apply = Some(std::time::Instant::now());
                }
                h.post(event)
            }
            return Ok(());
        }
        if name == "plugins" {
            return Ok(());
        }
        if name == "plugins-install" {
            if let Some(bytes) = unsafe { owned(desktop_plugin_choose()) } {
                self.install(Path::new(std::str::from_utf8(&bytes)?), profile::confirm)?;
            }
            return Ok(());
        }
        let Some((op, id)) = name.split_once(':') else {
            return Ok(());
        };
        if id == "default" && op == "plugins-toggle" {
            let mut next = self.registry.clone();
            next.disable_default_converter ^= true;
            self.save(next)?;
            self.converter();
            return Ok(());
        }
        let Some(i) = self.registry.packages.iter().position(|r| r.folder == id) else {
            return Ok(());
        };
        let r = &self.registry.packages[i];
        if op == "plugins-remove" {
            if profile::confirm(format!(
                "Remove {} and its settings from this profile?",
                r.name
            )) {
                self.remove(i)?
            }
            return Ok(());
        }
        let e = &mut self.entries[i];
        let Some(p) = &e.package else { return Ok(()) };
        if !p.reason.is_empty() {
            return Ok(());
        }
        match op {
            "plugins-show" => {
                if let Some(h) = &mut e.host
                    && h.api.window
                {
                    h.show_skin();
                    h.ui(&json!({"cmd":"show"}))
                }
            }
            "plugins-toggle" => {
                let mut next = self.registry.clone();
                next.packages[i].enabled ^= true;
                if p.kind == "dsp" && next.packages[i].enabled {
                    for (j, other) in self.entries.iter().enumerate() {
                        if i != j && other.package.as_ref().is_some_and(|p| p.kind == "dsp") {
                            next.packages[j].enabled = false
                        }
                    }
                }
                self.save(next)?;
                for (item, record) in self.entries.iter_mut().zip(&self.registry.packages) {
                    if !record.enabled {
                        item.host = None;
                    }
                }
                let e = &mut self.entries[i];
                e.host = None;
                e.status.clear();
                e.retried = false;
                e.transient.clear();
                e.start(&self.registry.packages[i], false, state);
                self.converter();
            }
            "plugins-network" if r.enabled && p.general.as_ref().is_some_and(|g| g.network) => {
                let online = !e.host.as_ref().is_some_and(|h| h.online);
                if !online
                    || profile::confirm(format!(
                        "Allow {} to make and accept network connections for this run? It can share playback details and files it can read.{}",
                        p.title,
                        if p.general
                            .as_ref()
                            .is_some_and(|g| g.requires.iter().any(|c| c == "radio.record"))
                        {
                            " This includes radio station addresses and paths for recording. Do not use private station links."
                        } else {
                            ""
                        }
                    ))
                {
                    e.start(r, online, state)
                }
            }
            "plugins-edit" => {
                let Some(s) = p.general.as_ref().and_then(|g| g.settings.get(index)) else {
                    return Ok(());
                };
                if s.kind == "button" {
                    let Some(host) = &mut e.host else {
                        return Err("Enable the plug-in first.".into());
                    };
                    if s.confirm
                        .as_ref()
                        .is_none_or(|msg| profile::confirm(msg.clone()))
                    {
                        host.post(json!({"event":"button","key":s.key}));
                    }
                } else {
                    let s = s.clone();
                    let key = s.key.clone();
                    if s.kind == "secret" {
                        e.restore_secrets(r)?
                    }
                    let data =
                        CString::new(json!({"field":s,"value":e.settings(r)[&key],"remember":r.remembered.contains(&key),"sessionOnly":r.id=="com.yarixamp.plugin.remote"}).to_string())?;
                    if let Some(bytes) = unsafe { owned(desktop_plugin_edit(data.as_ptr())) } {
                        let mut value: Value = serde_json::from_slice(&bytes)?;
                        if s.kind == "secret" {
                            let (text, remember): (String, bool) = serde_json::from_value(value)?;
                            if text.len() > 4096 || text.contains('\0') {
                                return Err("Invalid password".into());
                            }
                            self.remember(i, &key, &text, remember && !text.is_empty())?;
                            value = json!(text);
                        }
                        if !s.accepts(&value) {
                            return Err(
                                "Invalid setting value or number outside the allowed range.".into(),
                            );
                        }
                        self.setting(i, &key, value, None)?;
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }

    pub(super) fn event(
        &mut self,
        token: Uuid,
        event: Event,
        state: &State,
    ) -> Result<Option<Command>> {
        let Some(i) = self
            .entries
            .iter()
            .position(|e| e.host.as_ref().is_some_and(|h| h.token == token))
        else {
            return Ok(None);
        };
        let e = &mut self.entries[i];
        let v = match event {
            Event::Failed(error) => {
                let offline = !e.host.take().unwrap().online;
                if offline && !e.retried {
                    e.retried = true;
                    e.start(&self.registry.packages[i], false, state);
                    e.status = format!("Restarted once. {error}");
                } else {
                    e.status = format!("Disabled after failure. {error}");
                    e.transient.clear();
                    let mut next = self.registry.clone();
                    next.packages[i].enabled = false;
                    self.save(next)?;
                }
                return Ok(None);
            }
            Event::Command(v) => v,
        };
        let h = e.host.as_mut().unwrap();
        let kind = &e.package.as_ref().unwrap().kind;
        let cmd = match yarixamp_core::plugins::protocol::validate(
            &v,
            kind,
            &h.api.ext.windows,
            state.playlist.len(),
        ) {
            Ok(cmd) => cmd,
            Err(code) => {
                h.reject(&v, code);
                return Ok(None);
            }
        };
        if cmd == "gain" {
            self.accept_gain(token, &v);
            return Ok(None);
        }
        Ok(match cmd {
            "play" if v.get("index").is_some() => v["index"]
                .as_u64()
                .and_then(|n| usize::try_from(n).ok())
                .filter(|i| *i > 0 && *i <= state.playlist.len())
                .map(|i| Command::Select(i - 1, None)),
            "balance" => v["value"]
                .as_f64()
                .filter(|x| (-100.0..=100.).contains(x))
                .map(|x| Command::Balance(x as f32 / 100.)),
            "status" => {
                if let Some(s) = v["text"].as_str() {
                    e.status = s.chars().take(200).collect()
                }
                None
            }
            "setting" => {
                self.setting(
                    i,
                    v["key"].as_str().unwrap_or_default(),
                    v["value"].clone(),
                    Some(&v),
                )?;
                None
            }
            "stop_after_current" => {
                if let Some(on) = v["on"].as_bool() {
                    h.stop_after = on
                }
                None
            }
            "get" if h.api.permissions.playlist && v["offset"].is_u64() => {
                h.playlist(
                    state.playlist.clone(),
                    v["offset"].as_u64().unwrap() as usize,
                    false,
                );
                None
            }
            "get" => {
                h.api.ext.reset_selection();
                publish(h, None, state);
                None
            }
            "play" if v.get("index").is_none() => Some(Command::RemotePlay),
            "pause" => Some(Command::RemotePause),
            "stop" => Some(Command::Stop),
            "fadeout" => Some(Command::PluginFade),
            "next" | "previous" => Some(Command::Step(cmd == "previous")),
            "volume" => v["value"]
                .as_f64()
                .filter(|x| (0.0..=100.).contains(x))
                .map(|x| Command::Volume(x as f32 / 100.)),
            "seek" => v["seconds"]
                .as_f64()
                .filter(|x| (0.0..=state.duration).contains(x))
                .map(Command::Seek),
            _ => {
                h.receive(cmd, &v, state)?;
                None
            }
        })
    }
    pub(super) fn stop_after(&self) -> bool {
        self.entries
            .iter()
            .any(|e| e.host.as_ref().is_some_and(|h| h.stop_after))
    }
}
