# Chiptune (in_gme)

**Game_Music_Emu 0.6.5** (LGPL) · input plug-in · needs YarixAmp 0.12

build: `scripts/build_chiptune_plugin.sh`

Game console music: NSF and NSFE (NES), SPC (SNES), GBS (Game Boy), VGM, VGZ and GYM (Mega Drive and others), HES (PC
Engine), KSS (MSX), AY (ZX Spectrum) and SAP (Atari).

## Desktop installation

Choose **YarixAmp → Plug-ins… → Install…**, select the extracted package
and click **Enable**. Open a file, drop a folder or send a soundtrack from
the library to the playlist. Each song gets its own row. Double-click a row
to play that song. M3U and PLS playlists, bookmarks and restored sessions
keep the song number. Keep Chiptune enabled when reopening these entries.
The renderer runs offline. Folder scans pick up enabled extensions.

## Fallback client

A soundtrack file holds many songs: each one becomes its own playlist entry with its real length. Songs play with the
equalizer and visualizer. No settings.

### Install

Unzip and open `YarixAmp Chiptune.macampplugin`. The formats work right away.

To open them from Finder with a double-click, tick them in **Preferences ▸ Setup ▸ File types** (YarixAmp 0.16 and
newer); they are listed there while the plug-in is installed and go back to their old app when it is removed.
