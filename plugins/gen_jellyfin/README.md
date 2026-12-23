# YarixAmp Jellyfin 1.0

A General Purpose plug-in for YarixAmp 0.20. See [Jellyfin setup and controls](../../guide/plugins/jellyfin.md).

## Build and check

Run `./plugins/gen_jellyfin/build.sh` on macOS with Rust and Apple Command Line
Tools. It runs fixture and loopback tests, signs the native package and
checks [check.jsonl](check.jsonl). Set `YARIXAMP_PLUGIN_UNIVERSAL=1` with
both Mac Rust targets installed for a universal build. To check credential
storage use `cargo test --locked -p yarixamp-plugins --bin gen_jellyfin credentials -- --ignored`.
The test creates and deletes a unique Keychain item. A new signature can
cause macOS to ask for access again.

## How it works

- `library.source` returns All Music, Artists, Favorites, Recently Added and each playlist at the top. YarixAmp draws the tree and handles navigation and search. Playlists use server IDs, even when names match. The last complete catalog is cached per server and user.
- `menu.items` provides actions on the Playlist Editor selection. The playlist window keeps the selected IDs until the user chooses a destination. Edits check permission and playlist contents, then read back the result. `playlist.read` supplies Save Queue.
- `track.resolve` turns a stable account-specific entry into a temporary loopback address. Jellyfin credentials travel only in the upstream authorization header. The relay serves byte ranges in bounded chunks and buffers converted or non-seekable sources up to 64 MiB. Playback reporting waits for the playhead to advance.

## Integration checks

Use a disposable account and playlists for edits.

1. Sign in with Quick Connect or a password. Check the native tree, duplicate playlist names, artist and album navigation, and clearing search. Switch accounts and verify old entries are rejected.
2. Interrupt a catalog refresh and check that the previous cache still opens. Verify playback is refused offline. The desktop uses a temporary cache per helper session.
3. Select several songs, including repeats, and add them to a playlist. Check the order on the server. Try mixed accounts and a read-only destination. Test favorites, Instant Mix, Save Queue, rename, reorder and confirmed removal.
4. Test seeking, ranges larger than 256 KiB, open-ended and suffix reads, MP3 conversion and a server ignoring Range. Check that the queue, logs, responses and cache contain no token. Compare play counts with tracks actually played. Disconnect the disposable user.
