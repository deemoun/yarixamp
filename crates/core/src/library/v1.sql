CREATE TABLE IF NOT EXISTS library_items (
    id TEXT PRIMARY KEY,
    url TEXT NOT NULL,
    title TEXT NOT NULL,
    artist TEXT NOT NULL DEFAULT '',
    album TEXT NOT NULL DEFAULT '',
    length REAL NOT NULL DEFAULT 0,
    track_number INTEGER NOT NULL DEFAULT 0,
    genre TEXT NOT NULL DEFAULT '',
    year TEXT NOT NULL DEFAULT '',
    comment TEXT NOT NULL DEFAULT '',
    is_video INTEGER NOT NULL DEFAULT 0,
    play_count INTEGER NOT NULL DEFAULT 0,
    last_played_at REAL
);
CREATE INDEX IF NOT EXISTS idx_library_items_artist_album ON library_items(artist, album);
CREATE INDEX IF NOT EXISTS idx_library_items_video ON library_items(is_video);

CREATE TABLE IF NOT EXISTS library_folders (
    path TEXT PRIMARY KEY
);

CREATE TABLE IF NOT EXISTS library_views (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    query TEXT NOT NULL,
    artist_album_browser INTEGER NOT NULL DEFAULT 0,
    position INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS library_playlists (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    position INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS library_playlist_tracks (
    playlist_id TEXT NOT NULL REFERENCES library_playlists(id) ON DELETE CASCADE,
    position INTEGER NOT NULL,
    url TEXT NOT NULL,
    title TEXT NOT NULL,
    artist TEXT NOT NULL DEFAULT '',
    duration REAL NOT NULL DEFAULT 0,
    PRIMARY KEY (playlist_id, position)
);

CREATE TABLE IF NOT EXISTS radio_stations (
    provider_id TEXT NOT NULL,
    station_id TEXT NOT NULL,
    name TEXT NOT NULL,
    url_resolved TEXT NOT NULL,
    tags TEXT NOT NULL DEFAULT '',
    genre TEXT NOT NULL DEFAULT '',
    country TEXT NOT NULL DEFAULT '',
    country_code TEXT NOT NULL DEFAULT '',
    language TEXT NOT NULL DEFAULT '',
    codec TEXT NOT NULL DEFAULT '',
    bitrate INTEGER NOT NULL DEFAULT 0,
    votes INTEGER NOT NULL DEFAULT 0,
    click_count INTEGER NOT NULL DEFAULT 0,
    homepage TEXT NOT NULL DEFAULT '',
    fetched_at REAL NOT NULL,
    PRIMARY KEY (provider_id, station_id)
);
CREATE INDEX IF NOT EXISTS idx_radio_provider_clicks ON radio_stations(provider_id, click_count DESC);
CREATE INDEX IF NOT EXISTS idx_radio_country ON radio_stations(country_code);
CREATE INDEX IF NOT EXISTS idx_radio_language ON radio_stations(language);
CREATE INDEX IF NOT EXISTS idx_radio_genre ON radio_stations(genre);

CREATE TABLE IF NOT EXISTS radio_sources_meta (
    provider_id TEXT PRIMARY KEY,
    updated_at REAL NOT NULL,
    station_count INTEGER NOT NULL DEFAULT 0,
    last_error TEXT NOT NULL DEFAULT ''
);

CREATE TABLE IF NOT EXISTS radio_favorites (
    provider_id TEXT NOT NULL,
    station_id TEXT NOT NULL,
    added_at REAL NOT NULL,
    PRIMARY KEY (provider_id, station_id)
);
