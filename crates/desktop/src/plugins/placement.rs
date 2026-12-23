use super::*;
use crate::layout::{self, Frames, Rect};

#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
pub(super) struct Saved {
    pub visible: bool,
    frame: [i32; 4],
    anchor: Option<(usize, Side, i32)>,
}
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
enum Side {
    Left,
    Right,
    Top,
    Bottom,
}
impl Saved {
    fn valid(&self) -> bool {
        let [x, y, w, h] = self.frame;
        x.unsigned_abs() < 1_000_000
            && y.unsigned_abs() < 1_000_000
            && (1..=16384).contains(&w)
            && (1..=16384).contains(&h)
            && self
                .anchor
                .as_ref()
                .is_none_or(|(i, _, d)| *i < 3 && d.unsigned_abs() < 32768)
    }
    fn dock(&mut self, frames: Frames, threshold: i32) {
        self.anchor = None;
        if threshold == 0 {
            return;
        }
        let [x, y, w, h] = self.frame;
        let mut best = 2 * threshold + 1;
        for (i, parent) in frames.into_iter().enumerate() {
            let Some(p) = parent else { continue };
            let r = layout::drag(
                [Some(p), Some(Rect { x, y, w, h }), None],
                1,
                (0, 0),
                threshold,
                None,
            )[1]
            .unwrap();
            let score = (r.x - x).abs() + (r.y - y).abs();
            if score >= best {
                continue;
            }
            let (side, d) =
                if r.y < p.y + p.h && p.y < r.y + h && (r.x + w == p.x || r.x == p.x + p.w) {
                    (if r.x < p.x { Side::Left } else { Side::Right }, r.y - p.y)
                } else if r.x < p.x + p.w && p.x < r.x + w && (r.y + h == p.y || r.y == p.y + p.h) {
                    (if r.y < p.y { Side::Top } else { Side::Bottom }, r.x - p.x)
                } else {
                    continue;
                };
            self.anchor = Some((i, side, d));
            best = score;
        }
    }
    fn position(&self, frames: Frames) -> [i32; 4] {
        let [x, y, w, h] = self.frame;
        let Some((i, side, d)) = &self.anchor else {
            return self.frame;
        };
        let Some(p) = frames.get(*i).copied().flatten() else {
            return [x, y, w, h];
        };
        let (x, y) = match side {
            Side::Left => (p.x - w, p.y + d),
            Side::Right => (p.x + p.w, p.y + d),
            Side::Top => (p.x + d, p.y - h),
            Side::Bottom => (p.x + d, p.y + p.h),
        };
        [x, y, w, h]
    }
    fn place(&self, h: &Host, key: &str, frames: Frames, pinned: bool, restore: bool) {
        if !self.valid() || !self.visible {
            return;
        }
        let v = json!({"cmd":"place","window":key,"frame":self.position(frames),"restore":restore,"pinned":pinned});
        let data = CString::new(json!([h.token.to_string(), v]).to_string()).unwrap();
        unsafe { protocol::desktop_plugin_event(data.as_ptr()) }
    }
}
impl Manager {
    pub(crate) fn follow(&self, frames: Frames, pinned: bool) {
        for e in &self.entries {
            if let Some(h) = &e.host {
                for (key, s) in &h.api.saved {
                    if s.anchor
                        .as_ref()
                        .is_some_and(|(i, _, _)| frames.get(*i).is_some_and(Option::is_some))
                    {
                        s.place(h, key, frames, pinned, false)
                    }
                }
            }
        }
    }
    pub(super) fn placement(
        &mut self,
        token: Uuid,
        v: &Value,
        frames: Frames,
        threshold: i32,
        pinned: bool,
    ) -> Result<()> {
        let Some(i) = self
            .entries
            .iter()
            .position(|e| e.host.as_ref().is_some_and(|h| h.token == token))
        else {
            return Ok(());
        };
        let h = self.entries[i].host.as_mut().unwrap();
        let Some(key) = v["window"]
            .as_str()
            .filter(|k| h.api.ext.windows.contains_key(*k))
        else {
            return Ok(());
        };
        let frame = serde_json::from_value(v["frame"].clone())?;
        let mut s = Saved {
            visible: v["reason"] != "window_hidden",
            frame,
            anchor: None,
        };
        if !s.valid() {
            return Ok(());
        }
        let restore = v["reason"] == "window_shown";
        if let Some(old) = h.api.saved.get(key) {
            if restore {
                s = old.clone();
                s.visible = true;
                if key == "@skin" {
                    s.frame[2..].copy_from_slice(&frame[2..])
                }
            } else if v["reason"] != "move" {
                s.anchor = old.anchor.clone()
            }
        }
        if v["reason"] == "move" {
            s.dock(frames, threshold)
        }
        if !s.valid() {
            return Ok(());
        }
        s.frame = s.position(frames);
        s.place(h, key, frames, pinned, restore);
        if h.api.saved.get(key) == Some(&s) {
            return Ok(());
        }
        let mut next = self.registry.clone();
        next.packages[i].windows.insert(key.into(), s.clone());
        self.save(next)?;
        self.entries[i]
            .host
            .as_mut()
            .unwrap()
            .api
            .saved
            .insert(key.into(), s);
        Ok(())
    }
}
#[test]
fn snap_restore_detach() {
    let mut s = Saved {
        visible: true,
        frame: [271, 4, 100, 100],
        anchor: None,
    };
    let frames = [
        Some(Rect {
            x: 0,
            y: 0,
            w: 275,
            h: 116,
        }),
        None,
        None,
    ];
    s.dock(frames, 10);
    assert_eq!(s.position(frames), [275, 0, 100, 100]);
    let mut saved: Saved = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
    assert_eq!(
        saved.position([
            Some(Rect {
                x: -700,
                y: 50,
                w: 550,
                h: 232
            }),
            None,
            None
        ]),
        [-150, 50, 100, 100]
    );
    saved.frame[0] = 350;
    saved.dock(frames, 10);
    assert!(saved.anchor.is_none());
    saved.frame[0] = i32::MIN;
    assert!(!saved.valid());
}
