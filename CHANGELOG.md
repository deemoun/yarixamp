# YarixAmp changelog

## 1.0.0 — macOS release candidate (unreleased)

- Redraw covered player windows once after a skin change. This prevents
  the macOS startup check from waiting indefinitely for the new skin.
- Add the optional Afterglow skin (9) and keep Classic (0) as the default.
  Introduce matching macOS app, menu bar, audio file and playlist icons.
- Return to the last Settings page during a session. Switch pages with
  Ctrl+Tab and Ctrl+Shift+Tab. Use Shift+Tab, Home and End to move between
  controls. Show Player brings back hidden companion windows.
- Keep playback running if a player window fails to draw. Verify the
  extracted app's own helpers for ripping, export and movie playback.

- Build the desktop ZIP in a fresh folder. Include a SHA-256 sidecar,
  a Rust dependency inventory and available package notices. Verify
  signed helper permissions and profile recovery after extraction.

- Retire the Swift application, Xcode project and standalone Swift test runner.
  Keep the existing desktop bundle ID, profile, skin and plug-in protocol.
- Move Discord, Finder Tags, Radio Recorder, SHOUTcast Source, Signal
  Processing Studio, Listening Stats, Auto-Tag, Plex, Jellyfin and the
  standalone plug-in template to Rust. Auto-Tag now asks the desktop to
  review and verify each batch. Recording a public station requires
  the radio.record capability and an explicit session network grant.

- Add keyboard focus to the macOS player and equalizer and expose controls
  in five windows to accessibility tools. Use Option-Command-4 for AVS.
- Choose an audio output from Playback. Keep the local playback position
  when a pinned output disappears. Update Now Playing and login item status.


- Add named smart views with editable rules and artist and album browsing
  to the macOS library. Refresh matches after tag changes.
- Edit ID3v1 separately from ID3v2, copy fields in either direction and
  inspect MPEG details. Verify legacy text and decoded audio before replacing
  a file. Share genre names and tag handling with the fallback.

- Play local HE-AAC and multichannel Opus on macOS. Add optional silence
  trimming in Audio settings and share the scanner with the Swift fallback.
- Support HLS byte ranges, AAC fragments and AES-128 segments in the Rust
  desktop and CLI. Network playback still requires an explicit action.

- List individual chiptune songs, read module metadata and restore numbered
  songs from playlists, bookmarks and sessions. Make the Swift comparison
  build optional in manual macOS packaging.

- Share API 1 capability definitions across both macOS hosts. Return
  request IDs on command errors and support permission-checked enqueue
  from plug-ins, including standalone track resolvers.

- Add plug-in window docking and restoration, track details, server covers
  and large playlist pages. Port Remote to Rust with session-only access
  and a browser command allowlist.

- Run external renderers, FFmpeg audio decoders and API 1 DSP on macOS.
  Port Enhancer, ReplayGain, Lyrics and Notifications to Rust. Add lyrics
  windows, QR display and playlist, skin, playback and EQ events.

- Add a macOS plug-in manager for the Rust desktop, basic API 1 tools,
  offline FFmpeg selection, per-run network permission and crash recovery.
  Share manifest validation with the Swift client.

- Add the AVS editor, preset hotkeys, live dissolves, favorites, docking,
  GOOM Cube and advanced visualizer controls to the Rust desktop. Replace
  the duplicate Swift editor, cube and settings UI. Add a native FyrewurX
  compatibility effect for two bundled AVS files.

- Add a Rust Studio window on macOS for AVS, MilkDrop and GOOM, with
  stereo input and local presets. Share frame processing with the fallback.
- Reuse the running app on plain macOS launches. Back up malformed settings
  and sessions separately so a failed restore no longer disables saving.

- Add Library, Interface, Bookmarks and Radio filters pages on macOS.
  Support adjustable columns, optional local search history, playlist and
  query playback from a selected track, and multi-select bookmark actions.
  Add Dock, menu bar, login, title font and skin options. Remove the
  corresponding Swift settings pages and automatic radio refresh.

- Add macOS File Types settings, default player selection and restoration,
  Finder Play and Enqueue services, and classic audio and playlist icon choices.
  Replace the Swift association and icon managers and icon generator.

- Browse and play Subsonic and UPnP / DLNA libraries on the Rust Mac desktop.
  Keep accounts and server queues in memory and require an explicit connection
  or discovery request. Remove the Swift server clients.

- Play, enqueue and rip Audio CDs on the Mac desktop. Add optional autoplay,
  manual MusicBrainz lookup, tagging, library import and relative playlists.
  Retire the Swift CD player, ripper and Disk Writer adapter.

- Add Disk Writer to the Mac desktop with seven offline output formats,
  cancellable batches and collision-safe names. Keep MP3 and Ogg Vorbis in
  the offline plug-in host. End CUE ranges on whole audio frames.

- Add Album Art (⌘5) and File Info (⌘I) to the Mac desktop. Edit local tags
  and embedded artwork, verify the audio and refresh the playlist and library.
- Share the Rust MP3 writer and local artwork lookup with the fallback app.

- Play local Ogg Opus (mono and stereo), AU, AAC-LC in ADTS and MIDI on macOS.
  Use the system General MIDI bank and include note release in track lengths.
- Remove migration screens and legacy profile import. Keep existing desktop data.
- Play M4A (AAC-LC and Apple Lossless), MP2 and PCM AIFF in the Rust Mac app.
  Keep AIFF metadata out of the decoded audio.
- Share Cyrillic text repair and ICY song parsing between both Mac clients.
  Ignore station JSON replies in place of track names.

- Play MKV and AVI in the macOS Rust desktop through the offline FFmpeg
  converter. Start from the first fragment and seek on demand, even on
  pause. Skip raw audio scans that delayed large MKV files. Plug-in 1.4
  reads the original directly and preserves H.264 and HEVC B-frame timing.
  The Swift app now forwards local movies to Desktop.

- Choose named movie tracks and subtitles from the Video menu, remember
  their languages separately and display the current skin's video frame.
  Anchor movie playback to the host clock after a seek.

- Play local movies on the macOS Rust desktop with multiple audio tracks,
  embedded subtitles, local SRT, full screen and synchronized audio effects.
- Add Video, Display and Playback preferences, manual playlist advance,
  relative playlist export and compatible Swift preference import.

- Play unencrypted HLS radio in the macOS Rust app. Share HLS audio extraction
  and station parsers with Swift. Download radio lists only on confirmation.
- Group general options, audio and offline radio search in Settings.

- Play direct internet radio on macOS with per-connection consent, ICY
  titles and radio bookmarks. Keep local sessions offline.
- Keep the pointer anchor and window masks stable across Mac display
  changes and recover unreachable panels when dragging ends.
- Add a classic two-column menu and local bookmarks.
- Add macOS menus, Finder document opening, grouped player minimization,
  optional global shortcuts and system media controls to the Rust desktop.

- Launch the Rust desktop by default on macOS. Use `./run.sh --swift` for
  the fallback app and its existing profile.
- Share built-in equalizer presets and EQF import and export through Rust.
  Open the Presets menu with **F** in the equalizer.
- Save and delete named presets, import a JSON preset library and enable
  **AUTO** for genre matching in the desktop equalizer. The Swift fallback
  now uses the same Rust storage and matching logic with its own profile.

## 1.0.0

- Start the independent YarixAmp release series with separate settings and local data.
- Share a Rust playback core, playlist engine, skin reader and media library across clients.
- Include a cross-platform CLI and a native Rust desktop preview for macOS.
  The Swift app remains the default macOS client.
- Disable background network requests by default.

## MacAmp history

The entries below describe upstream releases before the fork.

## 0.20

- **Media Library:** drag songs from the Library into the playlist, from any section (files, radio, Subsonic, UPnP, CD or a plug-in's), to the place you drop them, with title and length. A plug-in's top folders show under its name in the tree, as Subsonic's playlists do, and the column header scrolls sideways with the rows when the bottom scrollbar moves.
- **File info:** a Subsonic, UPnP, radio or plug-in track shows what MacAmp knows about it (title, artist, length, cover), read-only, instead of made-up file details (#29, #30, thanks @juanra).
- **Plug-ins:** Jellyfin 1.0 by David Degner, new and off by default, puts your Jellyfin music and playlists in the Library tree, with playlist editing, favorites and Instant Mix from the playlist's menu (#26, thanks @ddegner). Plex 1.0 by Juanra Núñez, new and off by default, puts the music libraries, playlists and search of your Plex Media Server in the Library tree, and File info shows the server's tags and cover (#28, thanks @juanra). Finder Tags 1.0, new and off by default, puts Finder's colour tags and your own on playlist files from the playlist's right-click menu.
- **Plug-in Developer Kit:** `menu.items` adds a plug-in's items to the playlist's right-click menu and `playlist.selection` tells it what is selected; `track.info` lets a plug-in fill File info for its own tracks with tags, format, path and cover (#30).
- **Fixes:** a plug-in that crashed no longer gets its window back from output it sent just before.

## 0.19

- **Output:** Core Audio output ▸ Configure is laid out as Winamp 2.95's DirectSound output 2.2.6: Device, Fading (on start, first start, end of song, pause/stop and seek, each with its own length, and crossfade between tracks), Other with the removal of silence at the beginning and end of tracks, and Status.
- **Files:** Play from Finder replaces the playlist and plays, as in Winamp; a folder opens from the Dock icon and Open With too.
- **Mouse wheel:** an option in Preferences ▸ Display ▸ MacAmp makes the wheel follow the macOS scroll direction (#23, thanks @ZoeB); without it, the wheel goes Winamp's way in the Library and plug-in windows as well.
- **Plug-ins:** Auto-Tag 1.0, new and off by default, fixes the playlist files' artist, title, album, year and track number from MusicBrainz, and shows what it found before anything is written. Signal Processing Studio 1.0, new, brings back Winamp's SPS: vocal remover, echo, stereo width, tremolo, overdrive, lo-fi and stutter presets, and Winamp's own `.sps` files, in a window that shows only the sliders and keys a preset uses. Listening Stats 1.0, new and off by default, counts what you play, on this Mac only, and shows your Top 10 songs, artists or stations of 3 days, a week or a month with a chart of listening time, covers and a key to play each again. Lyrics 1.1 reads at most 2 MB from LRCLIB. Sleep Timer 1.3 has a window as high as Radio Recorder's, so plug-in windows line up with the playlist when docked.
- **Plug-in Developer Kit:** `track.resolve` gives a plug-in's playlist entry its stream right before it plays, so it goes through the equalizer, visualizer and DSP (#17, thanks @tyten); `library.source` gives a plug-in its own section in the Media Library, its folders, playlists and search drawn as a media server's, so a music service or server (Plex, Jellyfin...) can come as a plug-in (#16); `tags.reread` reads a file's tags again after a plug-in writes them; a `button` setting puts a push button in Configure, with a warning first when it deletes something (`settings.button`); a skinned window can move, hide, turn off, fill and give tooltips to its controls in one line (`skin_set`), and have level bars, pictures and keys of the plug-in's own (`skin_click`).
- **Security:** answers from Subsonic, radio directories, Last.fm, UPnP media servers, MusicBrainz, HLS radio and the update check are read up to a size limit, so a broken or hostile server can't fill memory; saved passwords are not stored at all if macOS doesn't give this Mac's hardware ID, instead of under a key such Macs would share.
- **Fixes:** on macOS 14 FLAC and Ogg tags are read and Ogg plays through the FFmpeg plug-in; the playlist no longer stays blank after Clear All.

## 0.18

- **Playback:** gapless: the next file, or the next track of a CUE album, is queued ahead and follows without a pause, so live albums and DJ mixes play as one; with Crossfade at 0, the default.
- **Media Library:** playlists saved on your Subsonic server (Navidrome, Gonic, Airsonic) show under Subsonic in the Library tree, to play or enqueue from there. A folder on a NAS fills in while it is scanned, with a "Scanning... N files" line, and Rescan reads only new or changed files (#20). The Library can use the Playlist's font size, and its first row no longer hides under the column header (#22).
- **Windows:** only the main window shows in Mission Control, App Exposé and ⌘`, as Winamp had one taskbar button; MacAmp's windows have names in window switchers and for VoiceOver.
- **Plug-ins:** SHOUTcast Source 1.0, new and off by default, makes your own internet radio station, as Winamp's DSP did: what MacAmp plays goes as MP3 to a SHOUTcast or Icecast server, with the track titles. Discord Now Playing 1.0, new and off by default, shows "Listening to MacAmp" with the track on your Discord profile.
- **Plug-in Developer Kit:** buttons, text fields, checks and labels in bars above and below a plug-in's list window, drawn in the skin's GENEX colours as Winamp 2.9's `wa_dlg.h` did (`window.controls`, #18, thanks @tyten), and a `secret` setting for a plug-in's password, kept encrypted for this Mac and shown as dots in Configure.
- **Fixes:** Stop cancels a track still loading from the network; a file listed twice gets its length on the copy that plays; animated cursors keep every frame; no see-through line between skin tiles at 150%; playlist downloads stop at 1 MB, and a media server's reply is checked before it plays.

## 0.17

- **Plug-in windows:** Enhancer 1.1, Sleep Timer 1.2 and Radio Recorder 1.2 dim their title bar while another window is in front, as the player's do (Preferences ▸ Display ▸ Dim titlebars when inactive), stay sharp at Double Size, and share the MacAmp Graphite skin's title bar.
- **Security:** playlists, radio streams, media and Subsonic servers, radio lists, skins and AVS presets from elsewhere are checked more strictly, so a crafted one can neither write a file outside MacAmp's cache nor crash or freeze the player. A page in the Minibrowser hands music to the player only after you click or type. Remote 1.2 answers only to the Mac's addresses and local names, so a website can't reach it, and installing a plug-in says plainly that it runs with MacAmp's access. Thanks to @rmerck for the report.
- **Plug-in Developer Kit:** skinned windows can have an unlit title bar (`titleInactive`) and a `skin@4x.png` sheet.
- **Fixes:** the equalizer curve takes its colours from the skin (EQMAIN), as in Winamp.

## 0.16

- **Media Library:** UPnP / DLNA media servers on your network, such as a NAS, as a Library section, turned on in Preferences ▸ Library ▸ Media Servers (#13). Their tracks, and Subsonic's, play over the network in pieces with seeking, nothing copied to disk; covers show in Album Art, and a server that changed its address is found again.
- **Plug-ins:** DSP/Effect plug-ins, as in Winamp. Enhancer 1.0, new and off by default, makes the music fuller from a window of its own: Fidelity, Ambience, 3D Surround, Dynamic Boost, Hyperbass, Speakers or Headphones. Sleep Timer 1.1 and Radio Recorder 1.1 get compact windows too, opened from the main menu while the plug-in is on: the timer keys and the minutes left; the song being recorded, REC and SPLIT SONGS.
- **File types:** Preferences ▸ Setup lists the formats of installed plug-ins (FFmpeg, Modules, Chiptune) too, as Winamp listed every input plug-in's; removing a plug-in gives its files back to the program that had them.
- **Internet Radio:** Icecast stations follow your preferred languages too, by a language named in the station's name or genre, or the language its name is written in.
- **Plug-in Developer Kit:** DSP/Effect plug-ins (`audio.process`), skinned plug-in windows (`window.skin`) with text the plug-in fills (`skin_text`), and a FigCraft kit to draw them.
- **Size:** the app is a third smaller, 22 MB instead of 35: debugging symbols are no longer shipped.

## 0.15

- **Internet Radio:** stations from Radio Browser (with backup mirrors), SomaFM, the Icecast directory and your own M3U/PLS link, chosen in Preferences ▸ Library ▸ Internet Radio, with preferred languages. Search and the Bandwidth and Genre filters work instantly on the local copy, offline too; right-click a station to add it to Favorites.
- **Media Library:** the library and the station lists live in one SQLite database; `library.json` is imported once and left in place, so going back to 0.14 is safe. A save is all or nothing.
- **Plug-ins:** Radio Recorder, new and off by default, saves the station you listen to, a file for each song. FFmpeg 1.2 plays DSF and DFF (DSD). Remote 1.1 takes the skin's colours. A new version of an enabled plug-in stays enabled and restarts by itself.
- **Plug-in Developer Kit:** `skin.colors`, the skin's palette for plug-in pages.
- **Skins:** animated cursors play, and 24-bit cursors keep their transparent pixels.
- **Fixes:** a double-click on the song title opens File Info; the playlist track's right-click menu is back, with Edit playlist entry (⌃E); text fields no longer draw past their border; Preferences pages don't bounce; File Info opens without a white flash; a station's song title shows when the song starts, not up to 17 s before it, and no longer gives way to its server's reply (101.ru), and station names in Cyrillic and other alphabets read right; at 150% the playlist shows no see-through line.

## 0.14

- **Plug-ins:** three new General Purpose plug-ins, off by default. Remote: a page on your Wi-Fi, opened from a QR code, shows what MacAmp plays and controls it (transport, volume, balance, the equalizer and the whole playlist), and with Tailscale works away from home too. ReplayGain: every track at the same loudness, from ReplayGain tags or an EBU R128 measurement, by track or by album; files are never changed. Notifications: the new track, and a radio station's new song, in Notification Center.
- **Plug-in Developer Kit:** plug-ins can read the whole playlist, set the playing track's gain, change repeat, shuffle and the equalizer, and show a QR code in their settings.
- **Guide:** a page for each plug-in and for the visualizers, with screenshots, in `guide/`.
- **Fixes:** plug-in windows at 150% scale no longer leave stripes after scrolling; volume and balance follow one path, so keys, the mouse wheel, the sliders and plug-ins always agree; exports and installs never leave a half-written file; Track Info rereads the tags after saving and fits its window; ⌘ shortcuts work with a Cyrillic keyboard layout.

## 0.13

- **Updates:** a new version downloads in one click, is checked against its signature and installs on Restart now, or by itself when you quit MacAmp.
- **General Purpose plug-ins** can open their own skinned windows. Two new ones, off by default: Lyrics shows the playing track's lyrics from LRCLIB in a docked window, synced lines highlighted, a click on a line seeks to it; Sleep Timer stops, fades out or pauses after the chosen minutes or at the end of the current track.
- **Plug-in Developer Kit:** the plug-in contract, a validator, a template and the two plug-ins above as examples, in `plugins/`; the plug-ins themselves now live in one permanent `plugins` release.
- **Headphones:** taking AirPods out while MacAmp is paused no longer starts playback; the system Pause command only pauses, as in other players.
- **Visualizer:** keeps moving with the volume all the way down; in the AVS Editor, SuperScope's Colors list keeps its own entries instead of showing Color Map's.

## 0.12.2

- **Playback:** the next track starts when the previous one ends while the display is off, and the player no longer stops responding or crashes afterwards; if the audio output stays unavailable, MacAmp pauses and plays on once the Mac or the display wakes.

## 0.12.1

- **Playback:** keeps playing across display sleep, wake and audio output device changes, and recovers if Core Audio drops a segment callback while the screen is off.
- **Cache:** one shared limit (256 MB – 4 GB, 1 GB by default) and a Clear cache button in Preferences ▸ Setup for converted plug-in files and cached Subsonic tracks.
- **Preferences:** all Win32 dialogs keep their light palette in macOS Dark Mode; Options ▸ Display fits without scrolling (with `Song title font` offering only sizes that visibly fit the 12 px display); Bookmarks matches Winamp 2.95 with full-height list and bottom buttons; plug-in Configure window titles no longer truncate.
- **Playlist:** opens at startup whenever the `PL` button is lit even if the Equalizer is closed; `REM ▸ REM MISC ▸ Physically remove selected file(s)…` moves selected local files to the Trash.

## 0.12

- **Subsonic:** your own music server (Navidrome, Gonic, Airsonic) as a Media Library section: artists, albums and
  server search; tracks download as they play, so seeking, the equalizer and the visualizer work as with local files.
- **Plug-ins:** Album Art shows the playing track's cover in a docked window; the Last.fm Scrobbler sends what you
  play to your profile, with an offline queue; both are General Purpose plug-ins, off by default. The Module
  plug-in plays MOD/XM/S3M/IT tracker music, and plug-in formats show their length and tags as soon as they're added.
- **CD ripping and Disk Writer** to Ogg Vorbis and MP3, tags included, with the FFmpeg plug-in 1.1.
- **HD skins:** `.msz` skins drawn at four times the pixels, with `<Base Skin HD>` built in next to `<Base Skin>`.
- **Internet radio:** HLS stations play through the player with the equalizer and visualizer.
- **Title marquee** loops with `***` and scrolls while paused or stopped, as in Winamp 2.95.
- **Chiptune plug-in:** game console music (NSF, SPC, GBS, VGM and more); a soundtrack file lists each song as its
  own playlist entry, with its real length.
- **Plug-in pages as in Winamp 2.95:** full-height lists with Configure and About; settings open in their own window,
  and Preferences waits for it.
- **Mouse wheel** over the main window sets the volume in Winamp's steps (faster as you spin it); with the middle
  button held it seeks 5 seconds.

## 0.11

- **Visualizer Studio:** Space moves through its four groups: MacAmp's own visualizations (now with a scrolling
  Spectrogram and Waveform), MilkDrop, GOOM and AVS, with the same keys in each. One right-click menu laid out like
  AVS's picks the presets (MilkDrop's by folder, with Find Preset), and the Studio opens again where it was left.
- **MilkDrop presets:** projectM's 9,795 Cream of the Crop presets install as a plug-in (see the release assets).
- **Playlist:** Play, Pause, Stop, Next and Previous bring the playing track back into view, centered.
- **Shortcuts** as in Winamp 2.95: Page Up/Down, ⌃W, ⇧L Open Directory, ⌃L Open location with its history, ⌃⌥A.

## 0.10

- Advanced Visualization Studio 2.81d as a third visualization plug-in, native on Apple Silicon and
  Intel: the AVS window's menu and hotkeys, random preset switching with a dissolve, the Winamp AVS Editor, and 35
  presets. The Visualizer Studio window docks to the player windows like Winamp's AVS window.

## 0.9.3

- The About box banner is animated as in Winamp 2.95 (its lens warp recovered from winamp.exe) and
  rests sharp; the empty Video window shows the Nullsoft Video picture. Pictures keep their contents in scaled
  dialogs; the close cursor shows over the close button of the Library, Video, Minibrowser and Studio frames.

## 0.9.2

- Skins whose bitmaps are smaller than the standard keep their own look instead of borrowing the base
  skin's; time digits come from NUMS_EX.BMP when the skin has it; every skin bitmap is shown in one colour space.
  The visualizer no longer follows the volume, fills its background while playing, freezes on pause, and the
  oscilloscope is drawn as in Winamp. No see-through strokes in window frames at 150%; dialogs stay sharp at 150%
  and 200%; all windows repaint at once when the skin changes.

## 0.9.1

- Windows docked together stop together at the menu bar; the playlist no longer slides under the
  main window.

## 0.9

- **Interface scale:** Preferences ▸ Display ▸ Interface scale makes every window and dialog 100%, 150% or 200%;
  Double Size still works on top of it.
- **Big folders:** a dropped or added folder shows up in the playlist one directory at a time, the way Winamp
  did it, and track lengths fill in afterwards. A music share with thousands of files no longer looks frozen.
  Clearing the playlist stops a folder that is still loading.
- **Playlist:** smooth trackpad scrolling, and the list only redraws the part that changed.
- **Llama:** the first launch plays the Winamp intro, then leaves it in the playlist as an ordinary entry.
- **Big folders, continued:** rows on screen get their lengths first, wherever the list is scrolled.
- **Menu bar menu:** a long track title scrolls while the menu is open, as it does in the main window; the Dock
  menu cuts it to the same width.
- **Tag editor:** a long file path no longer stretches the window; a genre picked from the list replaces what
  was typed; the genre list button sits inside its field.
- **Dialogs:** a button that opens another dialog no longer stays pressed.
- **New versions:** MacAmp checks GitHub once a day at startup and offers to download a newer release
  (Preferences ▸ Setup; "Check now" asks at once). It opens the disk image and never replaces itself.
- **Fixed:** the playlist keeps its height after leaving shade mode; title bar buttons follow the window's
  focus; window title bars stay reachable when the windows don't fit the screen.
