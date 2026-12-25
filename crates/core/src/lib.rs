//! Platform-independent player logic shared by the macOS app and command-line player.
#[cfg(feature = "local-playback")]
pub mod playback;
pub mod player;
pub mod playlist;
pub mod plugins;
pub mod queue;
pub mod tags;
mod timeline;
pub use playlist::parse_extinf;
pub mod audio;
pub mod bookmarks;
pub mod directory;

pub mod hls;
#[cfg(feature = "library")]
pub mod library;
pub mod metadata;
pub mod skin;
pub mod studio;
pub mod vorbis;

#[cfg(all(
    feature = "radio",
    any(movie_codecs, target_os = "macos", target_os = "android")
))]
pub mod live;
pub mod scheduler;
pub mod video;

#[cfg(target_os = "macos")]
pub mod tag_edit;
