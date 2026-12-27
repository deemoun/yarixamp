//! Explicit offline plug-in sessions. No profile restoration or file associations.
use super::*;
use serde_json::{Value, json};
use uuid::Uuid;
use yarixamp_plugin_host::Session;

pub(crate) struct Running {
    pub token: Uuid,
    pub host: Session,
}

pub(super) fn publish(host: &Session, old: Option<&State>, s: &State) -> std::io::Result<()> {
    if !host.can_read() {
        return Ok(());
    }
    if old.is_none_or(|o| o.current != s.current || o.title != s.title) {
        let (title, artist) = media::playing_labels(s);
        host.post(
            json!({"event":"track","url":format!("yarixamp://track/{}",s.current),
            "title":title.chars().take(512).collect::<String>(),
            "artist":artist.chars().take(512).collect::<String>(),
            "index":s.playing_row.as_ref().map_or(1,|(i,_)|i+1),
            "duration":s.duration,"stream":s.station.is_some(),
            "bitrate":s.bitrate,"sampleRate":s.rate,"channels":s.channels}),
        )?;
    }
    if old.is_none_or(|o| o.status != s.status || o.position as u64 != s.position as u64) {
        let state = match s.status {
            Status::Playing => "playing",
            Status::Paused => "paused",
            Status::Stopped => "stopped",
        };
        host.post(json!({"event":"state","state":state,"position":s.position}))?;
    }
    if old.is_none_or(|o| o.volume != s.volume) {
        host.post(json!({"event":"volume","value":(s.volume*100.).round() as i32}))?;
    }
    Ok(())
}

impl App {
    pub(super) fn start_plugin(&mut self, path: PathBuf) {
        match self.launch_plugin(Some(path)) {
            Ok(run) => self.plugin = Some(run),
            Err(e) => profile::warn(format!("Cannot start offline plug-in. {e}")),
        }
    }

    pub(crate) fn launch_plugin(&self, path: Option<PathBuf>) -> std::io::Result<Running> {
        let token = Uuid::new_v4();
        let proxy = self.proxy.clone();
        let emit = move |event| {
            let _ = proxy.send_event(Message::PortablePlugin(token, event));
        };
        let host = if let Some(path) = path {
            Session::start(&path, emit)?
        } else {
            let m = &self.setup.manager;
            let slot = &m.entries[m.selected];
            slot.item.start(slot.permissions, emit)?
        };
        publish(&host, None, &self.state)?;
        Ok(Running { token, host })
    }

    fn sessions(&self) -> impl Iterator<Item = &Running> {
        self.plugin.iter().chain(
            self.setup
                .manager
                .entries
                .iter()
                .filter_map(|e| e.live.as_ref()),
        )
    }

    pub(super) fn publish_plugins(&mut self, state: &State) {
        let failed: Vec<_> = self
            .sessions()
            .filter_map(|r| {
                publish(&r.host, Some(&self.state), state)
                    .err()
                    .map(|e| (r.token, e))
            })
            .collect();
        for (token, e) in failed {
            self.portable_event(token, Err(e));
        }
    }

    pub(super) fn portable_event(&mut self, token: Uuid, event: std::io::Result<Value>) {
        let Some(run) = self.sessions().find(|r| r.token == token) else {
            return;
        };
        let v = match event {
            Err(error) => {
                if let Some(index) = self
                    .setup
                    .manager
                    .entries
                    .iter()
                    .position(|e| e.live.as_ref().is_some_and(|r| r.token == token))
                {
                    self.setup.manager.stop(index);
                    self.setup.redraw();
                } else {
                    self.plugin = None;
                }
                profile::warn(format!("Offline plug-in stopped. {error}"));
                return;
            }
            Ok(v) => v,
        };
        // The isolated transport has already checked command types and ranges.
        match v["cmd"].as_str() {
            Some("get") => {
                if let Err(e) = publish(&run.host, None, &self.state) {
                    self.portable_event(token, Err(e));
                }
            }
            Some("status") if self.displays[0].is_some() => {
                let text = v["text"].as_str().unwrap_or_default();
                self.win(Panel::Main)
                    .set_title(&format!("YarixAmp — {text}"));
            }
            Some("play") => self.send(Command::RemotePlay),
            Some("pause") => self.send(Command::RemotePause),
            Some("stop") => self.send(Command::Stop),
            Some("next" | "previous") => self.send(Command::Step(v["cmd"] == "previous")),
            Some("volume") => {
                self.send(Command::Volume(v["value"].as_f64().unwrap() as f32 / 100.))
            }
            Some("balance") => {
                self.send(Command::Balance(v["value"].as_f64().unwrap() as f32 / 100.))
            }
            Some("seek")
                if self.state.station.is_none()
                    && v["seconds"].as_f64().unwrap() <= self.state.duration =>
            {
                self.send(Command::Seek(v["seconds"].as_f64().unwrap()))
            }
            _ => {}
        }
    }
}
