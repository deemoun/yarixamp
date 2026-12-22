# YarixAmp Plex 1.0

A General Purpose plug-in for YarixAmp 0.19 and newer. See [Plex setup and use](../../guide/plugins/plex.md).

## Build and check

Run `./plugins/gen_plex/build.sh` from the repository root on a Mac with Xcode. It runs the Swift checks against a made-up plex.tv and server (no network, a Keychain item of its own that it removes), builds for Apple silicon and Intel, signs the bundle and runs `plugin-check` with [check.jsonl](check.jsonl). The results are `build/YarixAmp-Plex-1.0.zip` and `build/plugins/YarixAmp Plex.macampplugin`. A new ad hoc signature can make the Keychain ask again.

## How it works

- [Plex.swift](Plex.swift) signs in through plex.tv's page, finds the server's address that answers from here, and turns `browse` and `search` into requests. Pages of the Library are pages of the server, so nothing is cached.
- [Relay.swift](Relay.swift) gives YarixAmp a stream address on `127.0.0.1` for each play and passes its requests on to the server as they are, `Range` included. The token goes only in a header to the server, never in an address that a log could show. It knows nothing of how YarixAmp reads.
- Playlist entries are `plugin://com.yarixamp.plugin.plex/<server>/<track>`: a hash of the server's id and the track's number.
- Both tokens, the server's name and its addresses are one Keychain item. Only HTTPS is used, redirects aren't followed, and only numeric ids from folders and entries reach the server's paths.
