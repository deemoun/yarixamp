use super::*;
use std::ffi::c_char;
unsafe extern "C" {
    fn desktop_view(input: *const c_char) -> *mut c_char;
    fn desktop_browse(input: *const c_char) -> *mut c_char;
}

impl App {
    pub(super) fn edit_view(&mut self, mut view: SavedView) {
        loop {
            let json = serde_json::to_string(&view).unwrap();
            let result: Result<Option<(String, String, bool)>> = macos::prompt(&json, desktop_view);
            match result {
                Ok(Some((name, query, browser))) => {
                    view.name = name;
                    view.query = query;
                    view.artist_album_browser = browser;
                    if let Err(e) = validate_view(&view, &self.library.data) {
                        profile::warn(e);
                        continue;
                    }
                    self.library_job(Job::Save(view));
                    return;
                }
                Ok(None) => return,
                Err(e) => return profile::warn(e),
            }
        }
    }

    pub(super) fn browse_view(&self) {
        let b = &self.library;
        let (data, mut filter, g, proxy) = (
            b.data.clone(),
            b.filter.clone(),
            b.generation,
            self.proxy.clone(),
        );
        std::thread::spawn(move || {
            let artist = filter.artist.take();
            let album = filter.album.take();
            let input = filter.results(&data).map(|hits| {
                let mut pairs = std::collections::BTreeMap::<&str, BTreeSet<&str>>::new();
                for n in hits {
                    let item = &data.items[n];
                    pairs.entry(&item.artist).or_default().insert(&item.album);
                }
                serde_json::json!([pairs, artist, album]).to_string()
            });
            let _ = proxy.send_event(Message::Library(Update::Browse(g, input)));
        });
    }
    pub(super) fn choose_album(&mut self, result: std::result::Result<String, String>) {
        let json = match result {
            Ok(json) => json,
            Err(e) => return profile::warn(e),
        };
        match macos::prompt::<(Option<String>, Option<String>)>(&json, desktop_browse) {
            Ok(Some((artist, album))) => {
                self.library.filter.artist = artist;
                self.library.filter.album = album;
                self.search();
            }
            Ok(None) => (),
            Err(e) => profile::warn(e),
        }
    }
}
