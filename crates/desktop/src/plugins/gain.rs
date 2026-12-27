//! Resolve plug-in gain before playback. Preloads never wait for an answer.
use super::*;
use std::sync::{Arc, Weak, mpsc};
use yarixamp_core::playback::external::External;

pub(crate) struct Prepare {
    path: PathBuf,
    audio: Weak<External>,
    ready: Option<mpsc::Sender<()>>,
    answers: BTreeMap<Uuid, Option<f64>>,
}
impl Prepare {
    fn update(&mut self) {
        if let Some(audio) = self.audio.upgrade() {
            audio.gain_db(self.answers.values().flatten().sum());
        }
        if self.answers.values().all(Option::is_some) {
            self.ready = None;
        }
    }
}
pub(crate) fn request(
    path: &Path,
    audio: &Arc<External>,
    cancelled: Option<&std::sync::atomic::AtomicBool>,
) {
    let (tx, rx) = mpsc::channel();
    macos::dispatch(Message::Prepare(Prepare {
        path: path.into(),
        audio: Arc::downgrade(audio),
        ready: Some(tx),
        answers: BTreeMap::new(),
    }));
    if let Some(cancelled) = cancelled {
        use std::time::{Duration, Instant};
        let deadline = Instant::now() + Duration::from_millis(300);
        while !cancelled.load(std::sync::atomic::Ordering::Relaxed) {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero()
                || !matches!(
                    rx.recv_timeout(left.min(Duration::from_millis(2))),
                    Err(mpsc::RecvTimeoutError::Timeout)
                )
            {
                break;
            }
        }
    }
}
impl Manager {
    pub(crate) fn prepare(&mut self, mut request: Prepare) {
        self.pending.retain(|r| r.audio.strong_count() != 0);
        if request.audio.strong_count() == 0 {
            return;
        }
        for h in self
            .entries
            .iter_mut()
            .filter_map(|e| e.host.as_mut())
            .filter(|h| h.api.permissions.gain)
        {
            request.answers.insert(h.token, None);
            h.post(json!({"event":"prepare","url":request.path}));
        }
        if !request.answers.is_empty() {
            self.pending.push(request)
        }
    }
    pub(super) fn accept_gain(&mut self, id: Uuid, v: &Value) {
        let Some(path) = v["url"].as_str() else {
            return;
        };
        let Some(db) = v["db"].as_f64().filter(|db| db.abs() <= 60.) else {
            return;
        };
        for request in &mut self.pending {
            if request.path == Path::new(path)
                && let Some(answer) = request.answers.get_mut(&id)
            {
                *answer = Some(db);
                request.update();
            }
        }
    }
    pub(super) fn sync_gain(&mut self, s: &State) {
        self.pending.retain(|r| r.audio.strong_count() != 0);
        for request in &mut self.pending {
            request.answers.retain(|id, _| {
                self.entries
                    .iter()
                    .any(|e| e.host.as_ref().is_some_and(|h| h.token == *id))
            });
            request.update();
        }
        if let (Some(audio), Some(path)) = (&s.external, protocol::local(s)) {
            let weak = Arc::downgrade(audio);
            if self.entries.iter().any(|e| {
                e.host.as_ref().is_some_and(|h| {
                    h.api.permissions.gain
                        && !self
                            .pending
                            .iter()
                            .any(|r| r.audio.ptr_eq(&weak) && r.answers.contains_key(&h.token))
                })
            }) {
                self.pending.retain(|r| !r.audio.ptr_eq(&weak));
                self.prepare(Prepare {
                    audio: weak,
                    path: path.into(),
                    answers: BTreeMap::new(),
                    ready: None,
                });
            }
        }
    }
}
impl App {
    pub(crate) fn plugin_gain_mode(&mut self) {
        let active = self
            .plugins
            .entries
            .iter()
            .any(|e| e.host.as_ref().is_some_and(|h| h.api.permissions.gain));
        if active != self.plugins.gain_active {
            self.plugins.gain_active = active;
            self.send(Command::PluginGain(active));
        }
    }
}

#[test]
fn gain_requires_requested_path_and_all_answers() {
    let token = Uuid::new_v4();
    let audio = Arc::new(External::new(44100, 2));
    let (tx, rx) = mpsc::channel();
    let mut m = Manager::default();
    m.pending.push(Prepare {
        path: "/track".into(),
        audio: Arc::downgrade(&audio),
        ready: Some(tx),
        answers: BTreeMap::from([(token, None)]),
    });
    for (id, path, db) in [
        (Uuid::new_v4(), "/track", 1.),
        (token, "/other", 2.),
        (token, "/track", 61.),
    ] {
        m.accept_gain(id, &json!({"url":path,"db":db}));
        assert_eq!(m.pending[0].answers[&token], None);
        assert!(matches!(rx.try_recv(), Err(mpsc::TryRecvError::Empty)));
    }
    m.accept_gain(token, &json!({"url":"/track","db":-7.25}));
    assert_eq!(m.pending[0].answers[&token], Some(-7.25));
    assert!(matches!(
        rx.try_recv(),
        Err(mpsc::TryRecvError::Disconnected)
    ));
}
