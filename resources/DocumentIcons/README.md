# Document icons

Finder icons for files that open in YarixAmp (YarixAmp → File Types…).

- `Choices/yarix-icon-201.icns` (audio) and `Choices/yarix-icon-202.icns`
  (playlist) are original YarixAmp artwork. Fresh builds install these as
  `WinampAudioFile.icns` and `WinampPlaylist.icns` for Finder compatibility.
  Regenerate them with the app and menu icons on macOS using
  `cargo run --release --locked -p yarixamp-core --example afterglow -- --icons`.
- `Source/winamp-icon-<ID>.png` — the 256-color 32 px frame of each `RT_GROUP_ICON` in the original
  Winamp 2.95 `winamp.exe` (IDs 102, 131, 162–164, 178–182), decoded to RGBA. Not bundled.
- `Choices/winamp-icon-<ID>.icns` — ten audio and playlist choices.
- `WinampAudioFile.icns` (#131), `WinampPlaylist.icns` (#102), `WinampSkin.icns`
  (#164) and `WinampSkinHD.icns` (#162 with HD lettering) are the classic icons. The two skin icons remain the bundle defaults.

On a Mac, run `cargo run --release --locked -p yarixamp-desktop --example document_icons`
to regenerate the ICNS files. The generator enlarges frames without smoothing
and checks the 32 px Retina PNG after packing. The desktop installer changes
only the built app. The source artwork stays unchanged.

Build from the PNGs, not from .ico files: ImageIO returns the frames of a multi-frame .ico in its own order,
and picking "the last 32 px frame" can give the 16-color version.

The classic artwork is Nullsoft's Winamp iconography.
