# Finder icons

The four Afterglow designs are original YarixAmp artwork under the project
[MIT license](../../LICENSE). The [Rust generator](../../crates/core/examples/afterglow/icons.rs)
draws each icon and calls macOS iconutil to assemble its resolutions.

| ID | Default document | Mark |
| --- | --- | --- |
| 201 | Audio | Vinyl Y and waveform |
| 202 | Playlist | Vinyl Y and three list rows |
| 203 | WSZ skin | Three diamonds |
| 204 | HD MSZ skin | Five diamonds |

Run `cargo run --release --locked -p yarixamp-core --example afterglow -- --icons`
on macOS. The bundle retains the Winamp-prefixed resource names expected
by Info.plist. Local builds preserve recognized audio and playlist choices.
Changing a Finder icon never changes the media file.
