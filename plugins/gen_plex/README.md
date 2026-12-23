# YarixAmp Plex 1.0

A General Purpose plug-in for YarixAmp 0.19 and newer. See [Plex setup and use](../../guide/plugins/plex.md).

## Build and check

Run `./plugins/gen_plex/build.sh` on macOS with Rust and Apple Command Line
Tools. It runs fixture and loopback tests, signs the native package and
checks [check.jsonl](check.jsonl). Set `YARIXAMP_PLUGIN_UNIVERSAL=1` with
both Mac Rust targets installed for a universal build. To check credential
storage use `cargo test --locked -p yarixamp-plugins --bin gen_plex credentials -- --ignored`.
The test creates and deletes a unique Keychain item. A new signature can
cause macOS to ask for access again.

## How it works

- [client.rs](client.rs) signs in through plex.tv's page, finds the server's address that answers from here, and turns `browse` and `search` into requests. Pages of the Library are pages of the server, so nothing is cached.
- [relay.rs](../media/relay.rs) gives YarixAmp a stream address on `127.0.0.1` for each play and reads bounded byte ranges from the server. The token goes only in a header to the server, never in an address that a log could show. Servers ignoring ranges require buffering and are limited to 64 MiB per file.
- Playlist entries are `plugin://com.yarixamp.plugin.plex/<server>/<track>`: a hash of the server's id and the track's number.
- Both tokens, the server's name and its addresses are one Keychain item. Only HTTPS is used, redirects aren't followed, and only numeric ids from folders and entries reach the server's paths.
