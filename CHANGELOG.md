# YarixAmp changelog

## 1.0.7 — Unreleased

- Restore Android library and queue navigation after interruptions. Keep
  a separate working queue backup, recover invalid settings and fall back
  to Afterglow if a skin fails at startup. Add a local recovery log.
- Repair missing Android playlist files from a selected file or folder.
  Preview replacements before applying them across playlists. Keep track
  order, duplicates, CUE positions and favorites. Release the playing file
  when Android ejects its volume and wait for Play after reconnecting.
- Refresh the Android player with skin-aware controls, a compact layout,
  optional playlist covers and playback actions on long-press.
- Fix unexpected Android playback stops when a previous media notification
  disappears after a quick Stop and Play.
- Reduce background playback updates on Android and release the audio
  output after five seconds on pause for local tracks. Save the current
  position about every five seconds so Play resumes closer to where
  Android interrupted playback.
- Browse Android albums in a grid or list, control playback from the library
  and open albums beside their tracks on wide screens. Add or play all
  matching tracks across pages. Cancel a scan without losing the last index.
- Check the current Android audio output, review playback errors and restart
  the audio engine from the playlist, Now Playing or Settings. A device
  change during an interruption cancels automatic playback on focus return.
- On Android, press Play to resume a local track on a fresh audio output after
  unplugging headphones. In System and Match track rate modes, the player
  pauses and prompts you to retry if the track stalls for five seconds.
- Stop Android audio callbacks before closing the stream to avoid a crash
  when switching tracks on Android 11.
- Browse desktop albums by cover, play or enqueue albums and switch back to the track list.
- Redesign the desktop Media Library with spaced controls, clearer sorting and more room for long filenames.
- Press Repeat twice on desktop or Android to loop one track. A **1** marks the mode.
  Click again to turn repeat off.
- Stop Android music and radio when you swipe YarixAmp away in Recents
  or tap the player’s close button in classic or Winamp Modern skins.
  Pressing Home still lets you listen in the background.
- Show bitrate in Android player skins for local tracks and radio streams.
  Now Playing also shows the stream bitrate when available.

## 1.0.6 — Unreleased

- Include a signed Android APK for ARM64 and x86-64 alongside desktop
  downloads and list its checksum in `SHA256SUMS`.
- Follow the project's desktop update policy to recommend a specific stable
  release or skip a withdrawn version. Confirmation opens the selected tag.
- Open the Android visualizer from Now Playing for a spectrum analyzer with
  falling peaks, an oscilloscope or stereo VU meters. Choose a palette and
  frame rate, hide the controls or show the visualization behind artwork.
- Keep the Android resume position after output loss or a failed reopen.
  Optionally skip unreadable tracks on automatic advance or resume after a
  Bluetooth device reconnects on Android 13 and later.
- Search and reorder the Android queue, swipe to remove tracks and undo
  the last removal. Select tracks or albums to play next or add to a saved
  playlist. Cycle through repeat modes in Now Playing.
- Tap the cover or record icon on Android to open Now Playing. See larger
  artwork and track details, swipe to change tracks and open the play queue.
- Browse albums with local cover art, artists, genres and folders in the
  Android library. Star favorites, revisit recently played tracks and
  search or reverse the order within each view.
- Keep the playback position and pending audio intact when Android briefly
  runs out of decoded FLAC audio, including tracks from CUE sheets.
- Detect previous Windows installations even when their uninstall entry
  has no version. Silent setup stops until Windows confirms removal.
- Use ClassicPro 1.x and 2.x player, equalizer and playlist artwork on Android
  for compatible local and Museum WAL skins.
- Display supported fixed WAL player layouts on Android, including WMP Aero,
  WinVista WMP11, Aqua x1 and Xbox Amp. Match the playlist, track selection,
  equalizer controls and bottom buttons to the active skin.
- Switch between Player and Text in Android Settings. Settings and Audio
  effects use side-by-side sections on wide screens and skin-colored controls.
- Use the original Winamp Modern player and equalizer layout on Android
  when the WAL contains its matching artwork.
- Browse the Android Skin Museum with classic thumbnails, searchable
  modern skins and previews that return to the current page on Cancel.
- Import local WSZ and WAL files on Android. Preview the player before
  applying a skin and switch between installed skins offline.

- Refresh desktop Settings with rounded controls, outlined fields and circular
  slider handles in the active skin colors.
- Recognize more static WAL backgrounds, shuffle, repeat, EQ and playlist
  buttons and slider artwork on desktop and Android.

- Browse EQ presets in a larger popup, see control hints and navigate
  Settings with a skin-matched sidebar and visible keyboard shortcuts.
- Keep docked panels together when a disconnected display's layout fits
  the remaining screen. Respect the Windows taskbar while snapping.
- Install Winamp Modern on demand from the Skin Museum. Use its dedicated
  desktop layout, CONFIG drawer, color themes and resizable playlist.
- Skip back 15 seconds or ahead 30 seconds in desktop podcasts and buffered radio.
  Remember pitch-compensated playback speed per feed across streams and downloads.
- Import and export OPML subscriptions offline in Settings → Podcasts.
- Set a 15, 30, 45 or 60 minute sleep timer under Options → Sleep timer.

- Open player and playlist menus in separate, skin-matched popups with larger
  rows that follow interface scaling and display DPI independently of player zoom.
- Recover desktop radio, HLS and podcast playback from temporary connection
  failures and refill the buffer before resuming after a stall.
- Resume the same episode online or offline, mark episodes played or unplayed,
  queue downloads and remove individual offline copies.
- Subscribe to RSS podcasts on desktop, refresh episodes manually and keep
  downloads available offline after unsubscribing.
- Play direct podcast URLs in a separate desktop stream playlist. Seek and
  resume episodes, adjust playback speed, view bitrate and rewind live radio.
- Fix a Linux D-Bus issue that could interrupt media controls and tray
  communication. Update the file chooser to remove the affected dependency.
- Install on Windows with a per-user MSI or download the standalone EXE.
  The migration wizard remembers file types before you confirm removal of
  the old Inno Setup installation in Windows Settings. Settings and playlists
  stay in the existing profile. Later MSI upgrades read the current file associations.
- Show update notifications only for a matching desktop build. Manual checks
  explain when no download is available for this OS and architecture.

## 1.0.5

### Playback

- Mix 5.1 and 7.1 audio down to stereo with peak protection. Adjust the LFE channel during playback. The default mix is 50%.
- Follow the track sample rate or request bit-perfect stereo with compatible hardware. Windows supports WASAPI Exclusive and installed ASIO drivers. macOS uses Core Audio and Linux requires an available ALSA hardware device for direct playback.
- Prepare the next eligible local track in bit-perfect mode and look for a quiet frame during manual rate changes to reduce clicks. Rate changes can still take time while a DAC locks to the new rate.
- Reduce track-switch delays on Linux by deferring Wayland selection redraws and requesting shorter audio periods.

### Library and desktop

- Show radio connection and paging controls only when available. Clear the imported list URL after a successful custom directory refresh on Windows and Linux.
- Disable unavailable MP3 and Ogg exports in Disk Writer and CD ripping on macOS before reading the source.

- Select several tracks in the playlist or library and press **F2** to edit or clear checked fields together. The Windows and Linux File Info editor now exposes 16 fields. Writes require confirmation and audio verification.
- Resize the playlist beyond the previous 775 × 696 limit. Choose the font and size separately for the playlist, library and scrolling title. Older profiles retain custom title sizes when switching from the legacy bitmap default.
- Group the equalizer and playlist with the main Windows taskbar entry. Paint panels before showing them and refresh after shade changes.
- Add Linux AppImage icons, a per-user launcher and optional file associations for audio, video and playlists.

### Plug-ins

- Read JSON manifests in `.yarixplugin` packages and retain support for compatible `.macampplugin` bundles.
- Install trusted local packages from the plug-in manager. Windows and Linux run supported tools offline. On macOS, network access requires a separate grant.
- Add a standalone Rust SDK and two cross-platform examples. The optional catalog stays hidden unless the player starts with `--plugin-catalog`.
- Keep experimental WebAssembly EQ modules disabled in standard builds.

### Android development

The separate [Android project](android/README.md) adds a touch interface, background playback, a local library, playlists, CUE and Monkey’s Audio. Android builds use temporary signatures for testing. No Android APK is included in the desktop release.

## 1.0.3 — YarixAmp 1.0 launch

- Minimize the player group to the Windows or Linux system tray. Use the
  icon menu for playback, files, settings, the library and quitting.
  Without a tray, the player minimizes normally.

- Control playback from Windows SMTC and Linux MPRIS using media keys,
  headsets and system playback panels. Seek in local tracks and adjust
  volume and playback speed from supported Linux clients.

- Play internet radio and HLS on all desktops. Search saved stations
  offline and confirm each connection. AAC uses an installed system decoder.
- Play local H.264, HEVC and AAC when supported by the system. No automatic
  codec downloads. MPEG-4 Part 2, Dolby and DTS audio remain disabled.
- Add skinned video, seeking, fullscreen, track selection, subtitles and
  optional WebM, MKV and AVI associations. Use MJPEG, FFV1 or VP8 video.
- Require the open codec build of the offline macOS FFmpeg plug-in.
- Increase Finder label size and contrast in the macOS installer image.

- Rename the app and release downloads to YarixAmp and retain existing profiles.
- Play local MJPEG movies on Windows and Linux. Choose MP4, M4V or MOV
  associations individually in Windows Setup or Settings.
- Improve panel docking near monitor edges and track the pointer directly
  on Windows and X11 across display scale changes. Native Wayland keeps
  the player, equalizer and playlist together in one window.
- Open files and playlists in the running Linux player for the same profile.

- Play the same local audio formats on Windows and Linux as on macOS.
  Choose individual Windows file associations for audio, MIDI and playlists.
  Integrated AppImages advertise supported file types to the desktop.

### Player and customization

- Play local music offline with the shared Rust desktop and CLI. The macOS
  player uses its own profile and leaves MacAmp data alone.
- Start with Afterglow, switch to a local WSZ, MSZ or WAL, or explicitly install
  a skin from the Skin Museum. The player remembers the selection offline.
- Remove downloaded skins from Installed with confirmation.
- Keep plug-in tables and text fields visible on resize, theme bundled
  plug-in titles and reserve space for play counts in Listening Stats.
- Start new profiles at 1.5×, adjust the interface scale separately and
  match macOS panel checkboxes and dropdowns to the current skin.
- Choose an installed skin and browse the Museum in General settings.
  Opt into scheduled GitHub release checks or keep them off.
- Use skin-colored checkboxes and dropdowns throughout Settings, including
  audio devices, visualization, radio sources and library behavior.
- Choose from four original Finder icons and six new AVS presets. The macOS
  release check verifies the artwork and exercises AVS, MilkDrop and GOOM.
- Browse the library, edit playlists, save EQ presets and configure gapless
  playback and crossfade. Use the [manual](MANUAL.md) for platform details.
- Find project credits and the GitHub link in About. Desktop and CLI archives
  include the original and fork copyright notices.
- Build macOS, Linux and Windows packages through manual
  GitHub Actions runs. Each successful run for a new version creates a draft
  with a Mac DMG and ZIP, x86-64 and ARM64 AppImages, the Windows x64 installer,
  standalone EXE and checksums.
  Intel macOS archives are optional.
- Change Windows Open with formats in Settings without reinstalling.

For engineering details, see the [migration history](MIGRATION.md) and
[release roadmap](ROADMAP.md). The upstream versions below predate YarixAmp.

## MacAmp history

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
