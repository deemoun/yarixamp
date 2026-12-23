//! Session-compatible bookmarks. The host supplies UUIDs and formatted local track names.
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
pub struct Bookmark {
    pub id: String,
    pub title: String,
    pub url: String,
}

#[derive(Deserialize)]
pub struct Candidate {
    #[serde(flatten)]
    pub bookmark: Bookmark,
    pub display: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Edit {
    Add(Vec<Candidate>),
    Update(Bookmark),
    Remove(HashSet<String>),
}

impl Edit {
    pub fn apply(self, items: &mut Vec<Bookmark>) {
        match self {
            Self::Add(tracks) => {
                let mut seen: HashSet<_> = items.iter().map(|b| b.url.clone()).collect();
                for Candidate {
                    mut bookmark,
                    display,
                } in tracks
                {
                    if seen.insert(bookmark.url.clone()) {
                        if bookmark
                            .url
                            .get(..5)
                            .is_some_and(|s| s.eq_ignore_ascii_case("file:"))
                        {
                            bookmark.title = display;
                        }
                        items.push(bookmark);
                    }
                }
            }
            Self::Update(bookmark) => {
                if let Some(row) = items.iter_mut().find(|item| item.id == bookmark.id) {
                    *row = bookmark;
                }
            }
            Self::Remove(ids) => items.retain(|item| !ids.contains(&item.id)),
        }
    }
}
